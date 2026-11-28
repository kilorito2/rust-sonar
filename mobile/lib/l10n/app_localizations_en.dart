// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for English (`en`).
class LEn extends L {
  LEn([String locale = 'en']) : super(locale);

  @override
  String get navMixer => 'Mixer';

  @override
  String get navMic => 'Mic';

  @override
  String get navEq => 'EQ';

  @override
  String get navStreamer => 'Streamer';

  @override
  String get navApps => 'Apps';

  @override
  String get channelGame => 'Game';

  @override
  String get channelChat => 'Chat';

  @override
  String get channelMedia => 'Media';

  @override
  String get channelAux => 'Aux';

  @override
  String get channelMic => 'Microphone';

  @override
  String get master => 'Master';

  @override
  String get pcPaused =>
      'Rust Sonar is paused: SteelSeries GG is using the devices.';

  @override
  String get statusConnecting => 'Connecting to the PC…';

  @override
  String get statusReconnecting => 'No connection to the PC. Retrying…';

  @override
  String get statusSearching =>
      'The PC isn\'t answering at its usual IP: looking for it on the network…';

  @override
  String get statusUnauthorized =>
      'The PC no longer accepts this phone (the token was regenerated). Pair again.';

  @override
  String get statusStopped => 'Disconnected.';

  @override
  String get reconnect => 'Reconnect';

  @override
  String get repair => 'Pair';

  @override
  String get mute => 'Mute';

  @override
  String get unmute => 'Unmute';

  @override
  String get actionFailed =>
      'The change couldn\'t be applied. Is the PC still connected?';

  @override
  String get chatmix => 'ChatMix';

  @override
  String get chatmixBalanced => 'Balanced';

  @override
  String get micDisabled =>
      'The microphone is off in Rust Sonar (turn it on on the PC).';

  @override
  String get micMuted => 'Mic muted';

  @override
  String get micLive => 'Mic live';

  @override
  String get micTapToMute => 'Tap the button to mute or unmute';

  @override
  String get micLevel => 'Mic level';

  @override
  String get noiseSuppression => 'Noise suppression (AI)';

  @override
  String get noiseSuppressionHint =>
      'Removes typing, fans and background noise';

  @override
  String get eqHint =>
      'Pick a preset per channel. Your own (saved on the PC) show up at the end.';

  @override
  String presetModified(String name) {
    return '“$name” with changes';
  }

  @override
  String get personal => 'Personal';

  @override
  String get stream => 'Stream';

  @override
  String get streamerEnabled => 'Streamer mode';

  @override
  String get streamerHint =>
      'A second mix for your audience, with its own volume per channel';

  @override
  String get streamerUnavailable =>
      'Pick the stream output on the PC to use it';

  @override
  String get streamMix => 'Stream mix';

  @override
  String get micToStream => 'Microphone';

  @override
  String get appsEmpty => 'No app is playing on the PC right now.';

  @override
  String get appError => 'Windows didn\'t let this app be captured or routed';

  @override
  String get errNotRustSonar => 'That QR isn\'t from Rust Sonar.';

  @override
  String get errVersion =>
      'That QR is from a newer Rust Sonar: update the app.';

  @override
  String get errHost => 'The address isn\'t valid.';

  @override
  String get errPort => 'The port must be a number between 1 and 65535.';

  @override
  String get errToken =>
      'The token isn\'t valid (copy it from Settings → Remote control).';

  @override
  String get pairTitle => 'Pair with your PC';

  @override
  String get pairSubtitle =>
      'On the PC: Rust Sonar → Settings → Remote control → “Allow control from your phone” and “Show pairing QR”. The phone must be on the same WiFi.';

  @override
  String get scanQr => 'Scan QR';

  @override
  String get manualEntry => 'Enter manually';

  @override
  String get savedPcs => 'Saved PCs';

  @override
  String get foundOnNetwork => 'On this network';

  @override
  String get searching => 'Looking for PCs running Rust Sonar…';

  @override
  String get noneFound => 'None found. Use the QR or the IP shown in Settings.';

  @override
  String get needsToken => 'needs the token';

  @override
  String get host => 'PC IP';

  @override
  String get port => 'Port';

  @override
  String get token => 'Token';

  @override
  String get tokenHelp => 'It\'s the key inside the QR';

  @override
  String get connect => 'Connect';

  @override
  String get scanTitle => 'Scan QR';

  @override
  String get scanHint => 'Point at the QR in Settings → Remote control';

  @override
  String get cameraError =>
      'The camera can\'t be used. Check the permission or enter the details manually.';

  @override
  String get settingsTitle => 'Settings';

  @override
  String connectedTo(String address) {
    return 'Connected to $address';
  }

  @override
  String get changePc => 'Switch PC';

  @override
  String get forget => 'Forget this PC';

  @override
  String forgetConfirm(String name) {
    return '“$name” and its token will be removed from this phone.';
  }

  @override
  String get cancel => 'Cancel';

  @override
  String get language => 'Language';

  @override
  String get languageSystem => 'System';

  @override
  String get keepScreenOn => 'Keep the screen on';

  @override
  String get keepScreenOnHint =>
      'Handy with the phone propped next to the keyboard';

  @override
  String get haptics => 'Vibrate on mute';

  @override
  String get hapticsHint => 'A short buzz when you tap a mute';

  @override
  String get securityNote =>
      'The connection is unencrypted inside your WiFi: only use it on networks you trust. From the phone you can\'t quit Rust Sonar or change devices.';
}
