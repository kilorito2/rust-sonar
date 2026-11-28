/// Datos para hablar con una PC: lo que trae el QR de Ajustes → Control remoto.
///
/// Formato del QR: `rustsonar://pair?host=<ip>&port=<puerto>&token=<token>&name=<pc>&v=1`
/// (ver docs/remote/SPEC.md §5.1).
library;

/// Versión del protocolo de emparejamiento que entiende esta app.
const int kPairVersion = 1;

class PcLink {
  const PcLink({required this.host, required this.port, required this.token, required this.name});

  final String host;
  final int port;
  final String token;
  final String name;

  /// Identifica la PC guardada (no incluye el token: al regenerarlo es la misma PC).
  String get id => '$host:$port';

  Uri http(String path) => Uri(scheme: 'http', host: host, port: port, path: path);

  Uri get ws => Uri(scheme: 'ws', host: host, port: port, path: '/api/remote/ws');

  Map<String, String> get authHeaders => {'Authorization': 'Bearer $token'};

  PcLink copyWith({String? host, int? port, String? token, String? name}) =>
      PcLink(host: host ?? this.host, port: port ?? this.port, token: token ?? this.token, name: name ?? this.name);

  Map<String, dynamic> toJson() => {'host': host, 'port': port, 'token': token, 'name': name};

  static PcLink? fromJson(Object? json) {
    if (json is! Map) return null;
    final host = json['host'], port = json['port'], token = json['token'], name = json['name'];
    if (host is! String || port is! int || token is! String) return null;
    return PcLink(host: host, port: port, token: token, name: name is String ? name : host);
  }

  @override
  bool operator ==(Object other) =>
      other is PcLink && other.host == host && other.port == port && other.token == token && other.name == name;

  @override
  int get hashCode => Object.hash(host, port, token, name);

  @override
  String toString() => 'PcLink($name @ $host:$port)'; // sin el token: no va a logs
}

/// Por qué no se pudo leer un QR / datos manuales.
enum PairError { notRustSonar, unsupportedVersion, badHost, badPort, badToken }

class PairResult {
  const PairResult.ok(PcLink this.link) : error = null;
  const PairResult.fail(PairError this.error) : link = null;
  final PcLink? link;
  final PairError? error;
  bool get isOk => link != null;
}

final _token = RegExp(r'^[A-Za-z0-9_-]{16,128}$');
final _ipv4 = RegExp(r'^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$');
final _hostname = RegExp(r'^[A-Za-z0-9]([A-Za-z0-9-]{0,62})(\.[A-Za-z0-9]([A-Za-z0-9-]{0,62}))*\.?$');

/// Solo hosts de la red local: IPv4 privada (10/8, 172.16/12, 192.168/16) o un nombre mDNS
/// (`*.local`). La conexión va en HTTP plano: nunca hacia internet.
bool isLanHost(String h) {
  final m = _ipv4.firstMatch(h);
  if (m != null) {
    final o = [1, 2, 3, 4].map((i) => int.parse(m.group(i)!)).toList();
    if (o.any((x) => x > 255)) return false;
    return o[0] == 10 || (o[0] == 172 && o[1] >= 16 && o[1] <= 31) || (o[0] == 192 && o[1] == 168);
  }
  final name = h.toLowerCase().replaceFirst(RegExp(r'\.$'), '');
  return _hostname.hasMatch(h) && name.endsWith('.local');
}

bool _validHost(String h) => isLanHost(h);

/// Valida y arma un [PcLink] (sirve para el QR y para la entrada manual).
PairResult buildLink({required String host, required String port, required String token, String? name}) {
  host = host.trim();
  token = token.trim();
  if (!_validHost(host)) return const PairResult.fail(PairError.badHost);
  final p = int.tryParse(port.trim());
  if (p == null || p < 1 || p > 65535) return const PairResult.fail(PairError.badPort);
  if (!_token.hasMatch(token)) return const PairResult.fail(PairError.badToken);
  final n = (name ?? '').trim();
  return PairResult.ok(PcLink(host: host, port: p, token: token, name: n.isEmpty ? host : n));
}

/// Lee el texto de un QR de emparejamiento.
PairResult parsePairUri(String raw) {
  final Uri uri;
  try {
    uri = Uri.parse(raw.trim());
  } on FormatException {
    return const PairResult.fail(PairError.notRustSonar);
  }
  if (uri.scheme != 'rustsonar' || uri.host != 'pair') {
    return const PairResult.fail(PairError.notRustSonar);
  }
  final q = uri.queryParameters; // ya decodifica el percent-encoding
  final v = int.tryParse(q['v'] ?? '');
  if (v == null || v > kPairVersion) return const PairResult.fail(PairError.unsupportedVersion);
  return buildLink(host: q['host'] ?? '', port: q['port'] ?? '', token: q['token'] ?? '', name: q['name']);
}
