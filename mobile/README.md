# Rust Sonar Remote (app del celular)

Controla [Rust Sonar](../README.md) desde el celular por la WiFi de casa: faders con vúmetros en
vivo, ChatMix, mute del micro, presets de EQ, modo streamer y a qué canal va cada app.

Android primero. iOS compila desde el mismo código, pero **necesita una Mac con Xcode** (o un CI
como Codemagic / GitHub Actions con runner macOS).

## Cómo se usa

1. En la PC: Rust Sonar → **Ajustes → Control remoto** → «Permitir control desde el celular».
2. «Mostrar QR para emparejar».
3. En el celular: **Escanear QR** (o elegir la PC que aparece en «En esta red» y pegar el token).

Se empareja **una sola vez**: la app guarda las PCs (el token va al almacenamiento seguro del
sistema) y al abrirla se conecta sola, aunque la PC haya cambiado de IP.

## Compilar el APK desde Windows (PowerShell)

Requisitos: [Flutter](https://docs.flutter.dev/get-started/install/windows) ≥ 3.47 (compilado
y probado con Flutter 3.50.1 / Dart 3.14) con el Android SDK (Android Studio o `sdkmanager`) y
un JDK 17+. Material viene del paquete `material_ui` (en Flutter 3.47 salió del SDK).

```powershell
cd mobile
powershell -ExecutionPolicy Bypass -File tool\bootstrap.ps1   # genera android/ios que faltan, pub get, gen-l10n
flutter analyze
flutter test
flutter build apk --release
# El APK queda en: mobile\build\app\outputs\flutter-apk\app-release.apk
```

Si no querés instalar nada: el workflow `.github/workflows/mobile-apk.yml` compila el APK en
GitHub con cada cambio en `mobile/` (*Actions → App del celular (APK) → Artifacts*).

Instalarlo en el teléfono:

- **USB** (con *Depuración USB* activada): `flutter install --release`
- **Sin cable:** copiar el APK al celular, abrirlo y permitir *Instalar apps desconocidas*.

Instrucciones completas, paso a paso: [README principal → Installing the app on your phone](../README.md#installing-the-app-on-your-phone-android)
o [en español](../docs/README.es.md#instalar-la-app-en-el-celular-android).

> El `release` sale firmado con la clave de depuración (la que genera Flutter). Para publicarlo en
> Google Play hace falta una clave propia: ver https://docs.flutter.dev/deployment/android#sign-the-app.

## Cómo está hecho

| Carpeta | Qué hay |
|---------|---------|
| `lib/core/` | Sin UI: `pairing` (QR y validación), `models` (estado y mensajes WS), `api_client` (REST), `connection` (WebSocket con reconexión, backoff y watchdog), `throttle`, `discovery` (mDNS) y `storage`. |
| `lib/state/` | Riverpod: PCs guardadas, ajustes y `RemoteController` (estado + acciones con UI optimista). |
| `lib/ui/` | Tema (paleta de `src/ui/theme.rs`, Inter), widgets (`Fader`, `MeterBar`, ChatMix) y pantallas. |
| `test/` | QR, throttle, mensajes WS y reconexión (con `fake_async`). |

- **Estado:** Riverpod (`Notifier`): un solo controlador de conexión compartido por todas las
  pantallas, testeable sin `BuildContext`.
- **Faders:** muestran el valor del dedo mientras se arrastra (no los pisa el estado del servidor),
  mandan como mucho un `PATCH` cada 50 ms y siempre el último al soltar.
- **Vúmetros:** llegan a 20 Hz por WebSocket a un `ValueNotifier` aparte; cada barra es un
  `CustomPainter` dentro de un `RepaintBoundary` que se interpola a la tasa de la pantalla.
- **Micro:** solo la pantalla Mic pide `subscribe mic_meters:true`; al salir (o al pasar la app a
  segundo plano) el micro de la PC vuelve a su modo «a demanda».
- **Reconexión:** backoff exponencial 0,5 s → 15 s; si no llega nada en 4 s (WiFi cortada sin
  aviso) se cierra y reconecta; si el token ya no vale (401) deja de reintentar y pide emparejar.
- **La PC cambió de IP** (el router le dio otra al reiniciar): tras el 2.º fallo seguido la app la
  busca por mDNS con el nombre del QR, guarda la IP/puerto nuevos y reconecta con el mismo token,
  sin volver a emparejar. Si no aparece, sigue reintentando y vuelve a buscarla cada ~1,5 min.
  (Solo funciona con PCs emparejadas por QR o elegidas en «En esta red»: las cargadas a mano sin
  nombre no se pueden reconocer.)

## Red y seguridad

- La PC habla **HTTP plano** dentro de la LAN (riesgo aceptado en v1, ver `docs/remote/SPEC.md` §7).
- La app solo acepta hosts de red local: IPv4 privadas (10/8, 172.16/12, 192.168/16) o `*.local`.
- Android: `network_security_config.xml` **no** habilita HTTP en claro en general. Android no
  admite rangos de IP en ese archivo; las conexiones a la PC las hace Dart (`dart:io`), que no usa
  esa política (Flutter solo la aplica si el manifest declara `io.flutter.network-policy`).
- iOS: `NSAllowsLocalNetworking`, `NSLocalNetworkUsageDescription`, `NSBonjourServices`
  (`_rustsonar._tcp`) y `NSCameraUsageDescription` (los agrega `tool/bootstrap.ps1`).
