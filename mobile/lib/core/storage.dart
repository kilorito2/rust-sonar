import 'dart:convert';

import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'pairing.dart';

/// PCs emparejadas (con su token) en el almacenamiento seguro del sistema (Keystore / Keychain).
class PcStore {
  PcStore([FlutterSecureStorage? storage]) : _storage = storage ?? const FlutterSecureStorage();

  final FlutterSecureStorage _storage;
  static const _key = 'pcs.v1';
  static const _lastKey = 'pcs.last';

  Future<List<PcLink>> load() async {
    final raw = await _storage.read(key: _key);
    if (raw == null) return [];
    try {
      final list = jsonDecode(raw);
      return list is List ? list.map(PcLink.fromJson).whereType<PcLink>().toList() : [];
    } on FormatException {
      return [];
    }
  }

  Future<void> save(List<PcLink> pcs) =>
      _storage.write(key: _key, value: jsonEncode(pcs.map((p) => p.toJson()).toList()));

  Future<String?> lastId() => _storage.read(key: _lastKey);
  Future<void> setLastId(String? id) =>
      id == null ? _storage.delete(key: _lastKey) : _storage.write(key: _lastKey, value: id);
}

/// Preferencias sin secretos.
class Prefs {
  Prefs(this._p);
  final SharedPreferences _p;

  static Future<Prefs> load() async => Prefs(await SharedPreferences.getInstance());

  /// 'system' | 'es' | 'en'
  String get language => _p.getString('language') ?? 'system';
  Future<void> setLanguage(String v) => _p.setString('language', v);

  bool get keepScreenOn => _p.getBool('keepScreenOn') ?? false;
  Future<void> setKeepScreenOn(bool v) => _p.setBool('keepScreenOn', v);

  bool get haptics => _p.getBool('haptics') ?? true;
  Future<void> setHaptics(bool v) => _p.setBool('haptics', v);
}
