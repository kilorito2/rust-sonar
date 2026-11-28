/// Modelos del estado remoto (espejo de `RemoteState` en src/remote/mod.rs) y de los mensajes
/// del WebSocket. Se parsean a mano: son pocos campos y así no hace falta generar código.
library;

import 'dart:convert';
import 'dart:math' as math;

double _d(Object? v, [double fallback = 0]) => v is num ? v.toDouble() : fallback;
bool _b(Object? v) => v == true;
String _s(Object? v, [String fallback = '']) => v is String ? v : fallback;
List<Map<String, dynamic>> _maps(Object? v) =>
    v is List ? v.whereType<Map>().map((m) => m.cast<String, dynamic>()).toList() : const [];

/// Los cuatro canales, en el orden del motor.
const kChannels = ['game', 'chat', 'media', 'aux'];

/// Presets integrados: su clave (en español, la de la API) → etiqueta en inglés.
const kBuiltinPresetsEn = {
  'Plano': 'Flat',
  'Graves+': 'Bass+',
  'Pasos (FPS)': 'Footsteps (FPS)',
  'Voz clara': 'Clear voice',
  'Agudos+': 'Treble+',
  'Nocturno': 'Night',
};

class Level {
  const Level(this.volume, this.muted);
  factory Level.fromJson(Map<String, dynamic> j) => Level(_d(j['volume'], 1), _b(j['muted']));
  final double volume;
  final bool muted;
}

class ChannelView {
  ChannelView.fromJson(Map<String, dynamic> j)
      : id = _s(j['id']),
        volume = _d(j['volume'], 1),
        muted = _b(j['muted']),
        boostDb = _d(j['boost_db']),
        smartVolume = _b(j['smart_volume']),
        spatial = _b(j['spatial']),
        preset = j['preset'] is String ? j['preset'] as String : null,
        presetModified = _b(j['preset_modified']);
  final String id;
  final double volume;
  final bool muted;
  final double boostDb;
  final bool smartVolume;
  final bool spatial;
  final String? preset;
  final bool presetModified;
}

class MicView {
  MicView.fromJson(Map<String, dynamic> j)
      : enabled = _b(j['enabled']),
        muted = _b(j['muted']),
        volume = _d(j['volume'], 1),
        noiseSuppression = _b(j['noise_suppression']),
        suppression = _s(j['suppression'], 'normal'),
        preset = j['preset'] is String ? j['preset'] as String : null,
        presetModified = _b(j['preset_modified']);
  final bool enabled;
  final bool muted;
  final double volume;
  final bool noiseSuppression;
  final String suppression;
  final String? preset;
  final bool presetModified;
}

class SendView {
  SendView.fromJson(Map<String, dynamic> j)
      : id = _s(j['id']),
        volume = _d(j['volume'], 1),
        muted = _b(j['muted']);
  final String id;
  final double volume;
  final bool muted;
}

class StreamerView {
  StreamerView.fromJson(Map<String, dynamic> j)
      : enabled = _b(j['enabled']),
        available = _b(j['available']),
        volume = _d(j['volume'], 1),
        muted = _b(j['muted']),
        channels = _maps(j['channels']).map(SendView.fromJson).toList(),
        mic = Level.fromJson((j['mic'] as Map?)?.cast<String, dynamic>() ?? const {});
  final bool enabled;
  final bool available;
  final double volume;
  final bool muted;
  final List<SendView> channels;
  final Level mic;
}

class RemoteApp {
  RemoteApp.fromJson(Map<String, dynamic> j)
      : name = _s(j['name']),
        channel = _s(j['channel'], 'game'),
        ok = j['ok'] != false;
  final String name;
  final String channel;
  final bool ok;
}

class RemoteState {
  RemoteState._(this.raw)
      : name = _s(raw['name']),
        paused = _b(raw['paused']),
        master = Level.fromJson((raw['master'] as Map?)?.cast<String, dynamic>() ?? const {}),
        chatmixEnabled = _b((raw['chatmix'] as Map?)?['enabled']),
        chatmix = _d((raw['chatmix'] as Map?)?['value']),
        channels = _maps(raw['channels']).map(ChannelView.fromJson).toList(),
        mic = MicView.fromJson((raw['mic'] as Map?)?.cast<String, dynamic>() ?? const {}),
        streamer = StreamerView.fromJson((raw['streamer'] as Map?)?.cast<String, dynamic>() ?? const {}),
        apps = _maps(raw['apps']).map(RemoteApp.fromJson).toList(),
        presets = {
          for (final e in ((raw['presets'] as Map?) ?? const {}).entries)
            '${e.key}': (e.value is List) ? (e.value as List).whereType<String>().toList() : const <String>[],
        };

  factory RemoteState.fromJson(Map<String, dynamic> json) => RemoteState._(json);

  /// JSON tal cual llegó: sirve para los cambios optimistas (se edita una copia y se vuelve a leer).
  final Map<String, dynamic> raw;
  final String name;
  final bool paused;
  final Level master;
  final bool chatmixEnabled;
  final double chatmix;
  final List<ChannelView> channels;
  final MicView mic;
  final StreamerView streamer;
  final List<RemoteApp> apps;
  final Map<String, List<String>> presets;

  ChannelView? channel(String id) {
    for (final c in channels) {
      if (c.id == id) return c;
    }
    return null;
  }

  /// Copia con un cambio aplicado al JSON (para la UI optimista).
  RemoteState edit(void Function(Map<String, dynamic> json) change) {
    final copy = (jsonDecode(jsonEncode(raw)) as Map).cast<String, dynamic>();
    change(copy);
    return RemoteState._(copy);
  }
}

/// Vúmetros: picos lineales 0…1.
class Meters {
  const Meters({
    this.game = 0,
    this.chat = 0,
    this.media = 0,
    this.aux = 0,
    this.master = 0,
    this.micIn = 0,
    this.micOut = 0,
    this.stream = 0,
  });

  factory Meters.fromJson(Map<String, dynamic> j) => Meters(
        game: _d(j['game']),
        chat: _d(j['chat']),
        media: _d(j['media']),
        aux: _d(j['aux']),
        master: _d(j['master']),
        micIn: _d(j['mic_in']),
        micOut: _d(j['mic_out']),
        stream: _d(j['stream']),
      );

  static const zero = Meters();

  final double game, chat, media, aux, master, micIn, micOut, stream;

  double of(String id) => switch (id) {
        'game' => game,
        'chat' => chat,
        'media' => media,
        'aux' => aux,
        'master' => master,
        'mic' => micOut,
        'stream' => stream,
        _ => 0,
      };
}

/// Pico lineal → 0…1 en una escala de -60…0 dB (como los vúmetros de escritorio).
double meterFraction(double peak) {
  if (peak <= 0.001) return 0; // -60 dB
  final db = 20 * math.log(peak) / math.ln10;
  return ((db + 60) / 60).clamp(0.0, 1.0);
}

/// Mensajes del servidor.
sealed class ServerMessage {
  const ServerMessage();

  /// null si no es JSON, no tiene `type` o es un tipo desconocido (se ignoran).
  static ServerMessage? parse(Object? data) {
    if (data is! String) return null;
    final Object? j;
    try {
      j = jsonDecode(data);
    } on FormatException {
      return null;
    }
    if (j is! Map) return null;
    final m = j.cast<String, dynamic>();
    switch (m['type']) {
      case 'state':
        final s = m['state'];
        return s is Map ? StateMessage(RemoteState.fromJson(s.cast<String, dynamic>())) : null;
      case 'meters':
        return MetersMessage(Meters.fromJson(m));
      case 'pong':
        return const PongMessage();
      default:
        return null;
    }
  }
}

class StateMessage extends ServerMessage {
  const StateMessage(this.state);
  final RemoteState state;
}

class MetersMessage extends ServerMessage {
  const MetersMessage(this.meters);
  final Meters meters;
}

class PongMessage extends ServerMessage {
  const PongMessage();
}

/// Mensajes del cliente.
String subscribeMessage({required bool micMeters}) => jsonEncode({'type': 'subscribe', 'mic_meters': micMeters});
const String pingMessage = '{"type":"ping"}';
