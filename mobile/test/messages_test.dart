import 'package:flutter_test/flutter_test.dart';
import 'package:rust_sonar_remote/core/models.dart';

/// Mensajes tal cual los manda src/remote/ws.rs.
const stateMsg = '{"type":"state","state":{"name":"kilorito","paused":false,'
    '"master":{"volume":0.8,"muted":false},"chatmix":{"enabled":true,"value":-0.25},'
    '"channels":[{"id":"game","volume":1.0,"muted":false,"boost_db":0.0,"smart_volume":false,"spatial":true,"preset":"Graves+","preset_modified":false},'
    '{"id":"chat","volume":0.5,"muted":true,"boost_db":0.0,"smart_volume":false,"spatial":false,"preset":null,"preset_modified":false},'
    '{"id":"media","volume":0.37,"muted":false,"boost_db":12.0,"smart_volume":false,"spatial":false,"preset":"Mi preset","preset_modified":true},'
    '{"id":"aux","volume":1.0,"muted":false,"boost_db":0.0,"smart_volume":false,"spatial":false,"preset":null,"preset_modified":false}],'
    '"mic":{"enabled":true,"muted":false,"volume":1.0,"noise_suppression":true,"suppression":"normal","preset":null,"preset_modified":false},'
    '"streamer":{"enabled":false,"available":true,"volume":1.0,"muted":false,"channels":[{"id":"game","volume":1.0,"muted":false}],"mic":{"volume":0.5,"muted":true}},'
    '"apps":[{"name":"discord","channel":"chat","ok":true}],'
    '"presets":{"game":["Plano","Graves+"],"mic":["Voz clara"]}}}';

void main() {
  test('state', () {
    final m = ServerMessage.parse(stateMsg);
    expect(m, isA<StateMessage>());
    final s = (m as StateMessage).state;
    expect(s.name, 'kilorito');
    expect(s.master.volume, 0.8);
    expect(s.chatmix, -0.25);
    expect(s.channels.map((c) => c.id), kChannels);
    expect(s.channel('chat')!.muted, isTrue);
    expect(s.channel('game')!.preset, 'Graves+');
    expect(s.channel('media')!.presetModified, isTrue);
    expect(s.channel('nada'), isNull);
    expect(s.mic.noiseSuppression, isTrue);
    expect(s.streamer.available, isTrue);
    expect(s.streamer.mic.muted, isTrue);
    expect(s.apps.single.channel, 'chat');
    expect(s.presets['mic'], ['Voz clara']);
  });

  test('meters y pong', () {
    final m = ServerMessage.parse('{"type":"meters","game":0.5,"chat":0.0,"media":0.1,"aux":0,"master":1.0,"mic_in":0.004,"mic_out":0.0006,"stream":0.0}');
    expect(m, isA<MetersMessage>());
    final meters = (m as MetersMessage).meters;
    expect(meters.game, 0.5);
    expect(meters.aux, 0.0);
    expect(meters.of('mic'), 0.0006);
    expect(ServerMessage.parse('{"type":"pong"}'), isA<PongMessage>());
  });

  test('lo raro se ignora sin romper', () {
    for (final bad in ['no json', '[]', '{"type":"otro"}', '{"type":"state","state":3}', '{}', null, 42]) {
      expect(ServerMessage.parse(bad), isNull, reason: '$bad');
    }
    // Campos que faltan → valores por defecto.
    final s = (ServerMessage.parse('{"type":"state","state":{}}') as StateMessage).state;
    expect(s.channels, isEmpty);
    expect(s.master.volume, 1);
  });

  test('cambio optimista sobre una copia', () {
    final s = (ServerMessage.parse(stateMsg) as StateMessage).state;
    final t = s.edit((j) => j['master']['muted'] = true);
    expect(t.master.muted, isTrue);
    expect(s.master.muted, isFalse, reason: 'el original no cambia');
  });

  test('mensajes del cliente', () {
    expect(subscribeMessage(micMeters: true), '{"type":"subscribe","mic_meters":true}');
    expect(pingMessage, '{"type":"ping"}');
  });

  test('escala de vúmetros (-60…0 dB)', () {
    expect(meterFraction(0), 0);
    expect(meterFraction(1), 1);
    expect(meterFraction(0.001), 0);
    expect(meterFraction(0.031622776), closeTo(0.5, 0.001)); // -30 dB
  });
}
