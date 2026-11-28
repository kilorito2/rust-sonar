import 'package:flutter_test/flutter_test.dart';
import 'package:rust_sonar_remote/core/pairing.dart';

void main() {
  const token = 'aB3-_xyz0123456789abcdefghijklmnopqrstuvwxy'; // 43 caracteres base64url

  test('lee el QR que genera la PC (mismo formato que src/remote/qr.rs)', () {
    final r = parsePairUri('rustsonar://pair?host=192.168.1.9&port=7879&token=$token&name=PC%20de%20Rodri%20%26%20C%C3%ADa&v=1');
    expect(r.isOk, isTrue);
    final link = r.link!;
    expect(link.host, '192.168.1.9');
    expect(link.port, 7879);
    expect(link.token, token);
    expect(link.name, 'PC de Rodri & Cía');
    expect(link.ws.toString(), 'ws://192.168.1.9:7879/api/remote/ws');
    expect(link.http('/api/state').toString(), 'http://192.168.1.9:7879/api/state');
    expect(link.authHeaders, {'Authorization': 'Bearer $token'});
    expect(link.toString(), isNot(contains(token)), reason: 'el token no va a los logs');
  });

  test('rechaza QR que no son de Rust Sonar o de una versión futura', () {
    expect(parsePairUri('https://example.com').error, PairError.notRustSonar);
    expect(parsePairUri('rustsonar://otro?host=192.168.1.9').error, PairError.notRustSonar);
    expect(parsePairUri('rustsonar://pair?host=192.168.1.9&port=7879&token=$token&v=2').error, PairError.unsupportedVersion);
    expect(parsePairUri('rustsonar://pair?host=192.168.1.9&port=7879&token=$token').error, PairError.unsupportedVersion);
    expect(parsePairUri('%%%').error, PairError.notRustSonar);
  });

  test('valida host (solo red local), puerto y token', () {
    expect(parsePairUri('rustsonar://pair?host=8.8.8.8&port=7879&token=$token&v=1').error, PairError.badHost);
    expect(parsePairUri('rustsonar://pair?host=evil.com&port=7879&token=$token&v=1').error, PairError.badHost);
    expect(parsePairUri('rustsonar://pair?host=192.168.1.999&port=7879&token=$token&v=1').error, PairError.badHost);
    expect(parsePairUri('rustsonar://pair?host=192.168.1.9&port=99999&token=$token&v=1').error, PairError.badPort);
    expect(parsePairUri('rustsonar://pair?host=192.168.1.9&port=7879&token=corto&v=1').error, PairError.badToken);
    expect(parsePairUri('rustsonar://pair?host=192.168.1.9&port=7879&token=con+espacios+$token&v=1').error, PairError.badToken);
    for (final h in ['10.0.0.2', '172.16.5.1', '172.31.255.255', '192.168.0.1', 'kilorito.local', 'mi-pc.local.']) {
      expect(isLanHost(h), isTrue, reason: h);
    }
    for (final h in ['172.32.0.1', '11.0.0.1', '169.254.1.1', 'localhost', 'example.com']) {
      expect(isLanHost(h), isFalse, reason: h);
    }
  });

  test('sin nombre usa el host; la entrada manual pasa por la misma validación', () {
    final r = buildLink(host: ' 10.0.0.5 ', port: '7879', token: token);
    expect(r.link!.name, '10.0.0.5');
    expect(r.link!.host, '10.0.0.5');
    expect(buildLink(host: '10.0.0.5', port: 'abc', token: token).error, PairError.badPort);
  });

  test('ida y vuelta por JSON (almacenamiento seguro)', () {
    final link = parsePairUri('rustsonar://pair?host=192.168.1.9&port=7879&token=$token&name=PC&v=1').link!;
    expect(PcLink.fromJson(link.toJson()), link);
    expect(PcLink.fromJson({'host': 1}), isNull);
    expect(PcLink.fromJson('basura'), isNull);
  });
}
