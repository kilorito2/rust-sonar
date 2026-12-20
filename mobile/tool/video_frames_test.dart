// Renders the real app, frame by frame, from a recording of the remote WebSocket, for the promo
// video (docs/media/video). Not part of the test suite: run it on purpose with
//
//   flutter test tool/video_frames_test.dart --dart-define=REC=<recording.json> --dart-define=OUT=<dir>
//
// The recording comes from docs/media/video/capture/remote_demo.mjs: the state and meters the PC
// sent, plus the touches (fader drags, mute taps, tab changes) that drove it. Here the screens get
// that state through a fake RemoteController, and the touches are replayed as real gestures, so the
// fader, ripples and tab changes are the app's own.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'package:rust_sonar_remote/core/api_client.dart';
import 'package:rust_sonar_remote/core/connection.dart';
import 'package:rust_sonar_remote/core/models.dart';
import 'package:rust_sonar_remote/core/pairing.dart';
import 'package:rust_sonar_remote/core/storage.dart';
import 'package:rust_sonar_remote/main.dart';
import 'package:rust_sonar_remote/state/providers.dart';
import 'package:rust_sonar_remote/ui/widgets/common.dart';
import 'package:rust_sonar_remote/ui/widgets/fader.dart';

const fps = 30;
const size = Size(412, 915); // Pixel-sized phone, logical px
const dpr = 2.5;
const statusBar = 32.0; // drawn by the video's phone frame
const navInset = 12.0;

class FakeRemote extends RemoteController {
  FakeRemote(this.initial);
  final RemoteState initial;

  @override
  RemoteView build() => RemoteView(status: ConnStatus.connected, state: initial);

  void push(RemoteState s) => state = state.copyWith(state: s);
  bool get micMuted => state.state?.mic.muted ?? false;

  @override
  Future<void> act(Future<RemoteState> Function(RemoteApi api) call, {void Function(Map<String, dynamic> json)? optimistic}) async {}
  @override
  void fire(Future<RemoteState> Function(RemoteApi api) call) {}
  @override
  void setMicMeters(bool on) {}
  @override
  void pause() {}
  @override
  void resume() {}
}

class FakePcs extends PcsNotifier {
  FakePcs(this.link);
  final PcLink link;
  @override
  PcsState build() => PcsState(pcs: [link], activeId: link.id, loaded: true);
}

Future<void> loadFont(String family, List<String> files) async {
  final loader = FontLoader(family);
  for (final f in files) {
    loader.addFont(Future.value(ByteData.sublistView(File(f).readAsBytesSync())));
  }
  await loader.load();
}

double ease(double x) => x < 0.5 ? 4 * x * x * x : 1 - ((-2 * x + 2) * (-2 * x + 2) * (-2 * x + 2)) / 2;

void main() {
  testWidgets('render video frames', (tester) async {
    final rec = jsonDecode(File(const String.fromEnvironment('REC')).readAsStringSync()) as Map<String, dynamic>;
    final out = Directory(const String.fromEnvironment('OUT'))..createSync(recursive: true);
    final log = (rec['log'] as List).cast<Map<String, dynamic>>();
    final events = (rec['events'] as List).cast<Map<String, dynamic>>();
    final duration = (log.last['t'] as num).toDouble();

    await tester.runAsync(() async {
      await loadFont('Inter', ['assets/fonts/Inter-Regular.ttf', 'assets/fonts/Inter-Medium.ttf', 'assets/fonts/Inter-SemiBold.ttf']);
      final sdk = Platform.environment['FLUTTER_ROOT'] ?? r'C:\src\flutter';
      await loadFont('MaterialIcons', ['$sdk/bin/cache/artifacts/material_fonts/materialicons-regular.otf']);
    });

    tester.view.physicalSize = size * dpr;
    tester.view.devicePixelRatio = dpr;
    tester.view.padding = const FakeViewPadding(top: statusBar * dpr, bottom: navInset * dpr);
    tester.view.viewPadding = const FakeViewPadding(top: statusBar * dpr, bottom: navInset * dpr);
    addTearDown(tester.view.reset);

    // wakelock_plus (keep screen on) has no platform side in tests.
    tester.binding.defaultBinaryMessenger.setMockMessageHandler(
      'dev.flutter.pigeon.wakelock_plus_platform_interface.WakelockPlusApi.toggle',
      (_) async => const StandardMessageCodec().encodeMessage(<Object?>[null]),
    );
    // It lives in tool/, not test/, so the analyzer doesn't know it's a test.
    // ignore: invalid_use_of_visible_for_testing_member
    SharedPreferences.setMockInitialValues({'language': 'en', 'haptics': false});
    final prefs = await tester.runAsync(Prefs.load);

    RemoteState? stateAt(double t) {
      Map<String, dynamic>? s;
      for (final e in log) {
        if ((e['t'] as num) > t) break;
        if (e['m']['type'] == 'state') s = (e['m']['state'] as Map).cast<String, dynamic>();
      }
      return s == null ? null : RemoteState.fromJson(s);
    }

    Meters metersAt(double t) {
      Map<String, dynamic>? m;
      for (final e in log) {
        if ((e['t'] as num) > t) break;
        if (e['m']['type'] == 'meters') m = (e['m'] as Map).cast<String, dynamic>();
      }
      return m == null ? Meters.zero : Meters.fromJson(m);
    }

    final first = stateAt(duration)!; // any full state: the first one may come a few ms in
    final fake = FakeRemote(stateAt(0) ?? first);
    final link = PcLink(host: '192.168.1.20', port: 7879, token: 'video', name: 'Gaming PC');
    final boundary = GlobalKey();

    await tester.pumpWidget(RepaintBoundary(
      key: boundary,
      child: ProviderScope(
        overrides: [
          prefsProvider.overrideWithValue(prefs!),
          pcsProvider.overrideWith(() => FakePcs(link)),
          remoteProvider.overrideWith(() => fake),
        ],
        child: const SonarRemoteApp(),
      ),
    ));
    await tester.pump();

    final container = ProviderScope.containerOf(tester.element(find.byType(Scaffold).first));
    final meters = container.read(metersProvider);

    // Touches: a list per frame for the video's finger overlay.
    final touches = <Map<String, Object?>>[];
    TestGesture? drag;
    Map<String, dynamic>? dragEv;
    Rect? dragRect;
    final done = <Map<String, dynamic>>{};

    Rect faderRect(String ch) {
      const order = ['game', 'chat', 'media', 'aux', 'master'];
      final faders = find.byWidgetPredicate((w) => w is Fader && w.vertical);
      return tester.getRect(faders.at(order.indexOf(ch)));
    }

    Offset knob(Rect r, double v) => Offset(r.center.dx, r.top + 10 + (r.height - 20) * (1 - v));

    final frames = (duration / 1000 * fps).floor();
    for (var f = 0; f < frames; f++) {
      final t = f * 1000 / fps;
      Offset? touch;

      for (final e in events) {
        if (done.contains(e) || (e['t'] as num) > t) continue;
        done.add(e);
        switch (e['type']) {
          case 'drag':
            dragEv = e;
            dragRect = faderRect(e['ch'] as String);
            drag = await tester.startGesture(knob(dragRect, (e['from'] as num).toDouble()));
          case 'tap':
            final Finder target = switch (e['what']) {
              'mute' => find.byType(MuteButton).at(['game', 'chat', 'media', 'aux', 'master'].indexOf(e['ch'] as String)),
              'tab' => find.byType(NavigationDestination).at(1),
              _ => find.byIcon(fake.micMuted ? Icons.mic_off_rounded : Icons.mic_rounded).first,
            };
            final p = tester.getCenter(target);
            touches.add({'f': f, 'x': p.dx, 'y': p.dy, 'kind': 'tap'});
            await tester.tapAt(p);
        }
      }

      if (drag != null && dragEv != null) {
        final e = dragEv;
        final x = ((t - (e['t'] as num)) / (e['ms'] as num)).clamp(0.0, 1.0);
        final from = (e['from'] as num).toDouble(), to = (e['to'] as num).toDouble();
        final p = knob(dragRect!, from + (to - from) * ease(x));
        await drag.moveTo(p);
        touch = p;
        if (x >= 1) {
          await drag.up();
          drag = null;
          dragEv = null;
        }
      }
      if (touch != null) touches.add({'f': f, 'x': touch.dx, 'y': touch.dy, 'kind': 'drag'});

      final s = stateAt(t);
      if (s != null) fake.push(s);
      meters.value = metersAt(t);
      await tester.pump(const Duration(microseconds: 1000000 ~/ fps));

      await tester.runAsync(() async {
        final ro = boundary.currentContext!.findRenderObject()! as RenderRepaintBoundary;
        final img = await ro.toImage(pixelRatio: dpr);
        final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
        img.dispose();
        File('${out.path}/${f.toString().padLeft(4, '0')}.png').writeAsBytesSync(bytes!.buffer.asUint8List());
      });
    }
    File('${out.path}/touches.json').writeAsStringSync(jsonEncode({'fps': fps, 'size': [size.width, size.height], 'touches': touches}));
  }, timeout: const Timeout(Duration(minutes: 30)));
}
