import 'dart:convert';

import 'package:http/http.dart' as http;

import 'models.dart';
import 'pairing.dart';

class ApiException implements Exception {
  ApiException(this.status, [this.message = '']);
  final int status;
  final String message;
  bool get unauthorized => status == 401;
  @override
  String toString() => 'ApiException($status${message.isEmpty ? '' : ': $message'})';
}

/// Cliente REST del modo remoto (docs/remote/openapi.yaml). Todos los cambios devuelven el
/// `RemoteState` actualizado.
class RemoteApi {
  RemoteApi(this.link, {http.Client? client}) : _client = client ?? http.Client();

  final PcLink link;
  final http.Client _client;
  static const _timeout = Duration(seconds: 4);

  Map<String, String> get _headers => {...link.authHeaders, 'Content-Type': 'application/json'};

  Future<RemoteState> _send(String method, String path, [Map<String, Object?>? body]) async {
    final req = http.Request(method, link.http(path))..headers.addAll(_headers);
    if (body != null) req.body = jsonEncode(body);
    final streamed = await _client.send(req).timeout(_timeout);
    final res = await http.Response.fromStream(streamed);
    if (res.statusCode != 200) throw ApiException(res.statusCode, res.body);
    return RemoteState.fromJson((jsonDecode(res.body) as Map).cast<String, dynamic>());
  }

  /// Quita los null: el servidor solo cambia los campos que vienen.
  Map<String, Object?> _only(Map<String, Object?> m) => {
        for (final e in m.entries)
          if (e.value != null) e.key: e.value,
      };

  Future<RemoteState> state() => _send('GET', '/api/state');

  /// Código HTTP de un GET autenticado (para saber si el token sigue valiendo).
  Future<int> probe() async {
    try {
      final res = await _client.get(link.http('/api/state'), headers: link.authHeaders).timeout(_timeout);
      return res.statusCode;
    } catch (_) {
      return 0;
    }
  }

  Future<RemoteState> master({double? volume, bool? muted}) =>
      _send('PATCH', '/api/master', _only({'volume': volume, 'muted': muted}));

  Future<RemoteState> chatmix({double? value, bool? enabled}) =>
      _send('PUT', '/api/chatmix', _only({'value': value, 'enabled': enabled}));

  Future<RemoteState> channel(String id, {double? volume, bool? muted}) =>
      _send('PATCH', '/api/channels/$id', _only({'volume': volume, 'muted': muted}));

  Future<RemoteState> preset(String target, String name) =>
      _send('POST', '/api/channels/$target/eq/preset/${Uri.encodeComponent(name)}');

  Future<RemoteState> mic({bool? muted, bool? noiseSuppression, double? volume}) =>
      _send('PATCH', '/api/mic', _only({'muted': muted, 'noise_suppression': noiseSuppression, 'volume': volume}));

  Future<RemoteState> streamer({bool? enabled, double? volume, bool? muted}) =>
      _send('PATCH', '/api/streamer', _only({'enabled': enabled, 'volume': volume, 'muted': muted}));

  Future<RemoteState> streamSend(String target, {double? volume, bool? muted}) =>
      _send('PATCH', '/api/streamer/channels/$target', _only({'volume': volume, 'muted': muted}));

  Future<RemoteState> appChannel(String app, String channel) =>
      _send('PUT', '/api/apps/${Uri.encodeComponent(app)}', {'channel': channel});

  void close() => _client.close();
}
