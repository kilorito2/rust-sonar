import 'package:fake_async/fake_async.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rust_sonar_remote/core/throttle.dart';

void main() {
  test('manda el primero ya y como mucho uno cada 50 ms, siempre el último', () {
    fakeAsync((async) {
      final sent = <double>[];
      final t = Throttler<double>(send: sent.add);
      t.push(0.1); // sale ya
      t.push(0.2);
      t.push(0.3); // pisa a 0.2
      expect(sent, [0.1]);
      async.elapse(const Duration(milliseconds: 49));
      expect(sent, [0.1]);
      async.elapse(const Duration(milliseconds: 1));
      expect(sent, [0.1, 0.3]);
      // Arrastre continuo: un valor cada 5 ms durante 200 ms → como mucho ~1 cada 50 ms.
      for (var i = 0; i < 40; i++) {
        t.push(i / 100);
        async.elapse(const Duration(milliseconds: 5));
      }
      async.elapse(const Duration(milliseconds: 100));
      expect(sent.length, inInclusiveRange(5, 7));
      expect(sent.last, 0.39, reason: 'el último valor siempre llega');
      t.dispose();
    });
  });

  test('al soltar (flush) manda ya el pendiente, y no duplica si no hay nada', () {
    fakeAsync((async) {
      final sent = <double>[];
      final t = Throttler<double>(send: sent.add);
      t.push(0.5);
      t.push(0.8);
      t.flush();
      expect(sent, [0.5, 0.8]);
      async.elapse(const Duration(milliseconds: 200));
      expect(sent, [0.5, 0.8], reason: 'el timer no lo vuelve a mandar');
      t.flush();
      expect(sent, [0.5, 0.8]);
      t.dispose();
    });
  });

  test('dispose cancela lo pendiente', () {
    fakeAsync((async) {
      final sent = <int>[];
      final t = Throttler<int>(send: sent.add);
      t.push(1);
      t.push(2);
      t.dispose();
      async.elapse(const Duration(seconds: 1));
      expect(sent, [1]);
    });
  });
}
