import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:nsd/nsd.dart' as nsd;

/// Tipo de servicio que anuncia Rust Sonar (sin `.local.`, como lo pide `nsd`).
const kServiceType = '_rustsonar._tcp';

/// Una PC encontrada por mDNS. No trae token: hay que emparejar con el QR o a mano.
class DiscoveredPc {
  const DiscoveredPc({required this.name, required this.host, required this.port});
  final String name;
  final String host;
  final int port;
  String get id => '$host:$port';
}

/// En Android, mientras se busca se toma un `MulticastLock` (sin él muchos teléfonos descartan
/// los paquetes multicast del mDNS). Lo implementa MainActivity.kt.
class _MulticastLock {
  static const _channel = MethodChannel('rust_sonar_remote/multicast');
  static Future<void> acquire() => _call('acquire');
  static Future<void> release() => _call('release');
  static Future<void> _call(String method) async {
    if (!Platform.isAndroid) return;
    try {
      await _channel.invokeMethod<void>(method);
    } on PlatformException {
      // Sin lock se intenta igual.
    } on MissingPluginException {
      // Tests / otras plataformas.
    }
  }
}

class PcDiscovery {
  nsd.Discovery? _discovery;
  final _found = <String, DiscoveredPc>{};

  Future<void> start(void Function(List<DiscoveredPc> pcs) onChange) async {
    if (_discovery != null) return;
    await _MulticastLock.acquire();
    final d = await nsd.startDiscovery(kServiceType, ipLookupType: nsd.IpLookupType.v4);
    _discovery = d;
    d.addServiceListener((service, status) {
      final key = service.name ?? '';
      if (status == nsd.ServiceStatus.lost) {
        _found.removeWhere((_, pc) => pc.name == key);
      } else {
        final v4 = service.addresses?.where((a) => a.type == InternetAddressType.IPv4).toList() ?? const <InternetAddress>[];
        final ip = v4.isEmpty ? null : v4.first;
        final host = ip?.address ?? service.host;
        final port = service.port;
        if (host == null || port == null) return;
        final txtName = service.txt?['name'];
        final name = txtName != null ? utf8.decode(txtName, allowMalformed: true) : key;
        final pc = DiscoveredPc(name: name.isEmpty ? host : name, host: host, port: port);
        _found[pc.id] = pc;
      }
      onChange(_found.values.toList());
    });
  }

  Future<void> stop() async {
    final d = _discovery;
    _discovery = null;
    _found.clear();
    if (d != null) {
      try {
        await nsd.stopDiscovery(d);
      } catch (_) {}
    }
    await _MulticastLock.release();
  }
}

/// Busca por mDNS una PC con ese nombre (el de su QR) durante [timeout]. Sirve para encontrar
/// una PC ya emparejada cuando el router le dio otra IP. null si no aparece.
Future<DiscoveredPc?> findPcByName(String name, {Duration timeout = const Duration(seconds: 6)}) async {
  final want = name.trim().toLowerCase();
  if (want.isEmpty) return null;
  final discovery = PcDiscovery();
  final found = Completer<DiscoveredPc?>();
  try {
    await discovery.start((pcs) {
      for (final pc in pcs) {
        if (pc.name.trim().toLowerCase() == want && !found.isCompleted) found.complete(pc);
      }
    });
    return await found.future.timeout(timeout, onTimeout: () => null);
  } catch (_) {
    return null; // sin mDNS (permiso, red): se sigue reintentando en la IP guardada
  } finally {
    await discovery.stop();
  }
}
