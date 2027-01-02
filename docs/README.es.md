<div align="center">

<img src="../assets/readme/banner.svg" alt="Rust Sonar" width="100%">

**Mezclador de audio por canales para Windows, escrito en Rust.**<br>
[English](../README.md) · Español

<img src="../assets/readme/mix-es.png" alt="Pestaña Mezcla en español" width="90%">

</div>

Rust Sonar está inspirado en la *idea* de SteelSeries Sonar: canales Juego/Chat/Media/Aux, ChatMix,
ecualizador paramétrico y micrófono con limpieza de voz por IA. Es una implementación propia desde
cero, que no contiene ni traduce código de SteelSeries. Toda la interfaz está en **español e
inglés**: sigue el idioma de Windows y se puede cambiar en *Ajustes → General → Idioma*. Tiene tres temas
(**Cristal, Oscuro y Claro**), que se eligen en el instalador o en *Ajustes → Apariencia*.

## <a id="funciones" href="#funciones"><img src="../assets/readme/icons/sparkle.svg" width="26" height="26" align="top" alt=""></a> Funciones

| Función | Cómo está hecha |
|---|---|
| Salidas virtuales por canal | Usa dispositivos de audio virtuales firmados (VB-CABLE, Hi-Fi Cable, Voicemeeter). El motor captura cada uno en loopback con sus canales nativos y los mezcla. |
| Configuración en un clic | «Configurar automáticamente» reparte los dispositivos virtuales, elige auriculares y micro reales y activa el micro virtual. |
| Enrutado real por app | Al mover una app de canal, Windows cambia su salida (`IAudioPolicyConfigFactory`, la misma API que *Volumen de aplicaciones y preferencias de dispositivos*). Al cerrar se deshace. |
| Volumen integrado con Windows | El volumen de un canal es el de su dispositivo en Windows: las teclas de volumen y el mezclador de Windows mueven el fader, y al revés. |
| Modo streamer | Una segunda mezcla para tu público: cada canal y el micro tienen dos faders, *personal* (tus auriculares) y *retransmisión*, y la mezcla de retransmisión sale por su propio dispositivo para que la capture OBS. Silenciar un canal para ti no lo quita del directo, y al revés. API: `PATCH /api/streamer` y `PATCH /api/streamer/channels/{canal\|mic}`. |
| Prioridad de dispositivos | Pon en orden tus salidas y tus micros (*Ajustes → Prioridad de dispositivos*): se usa el primero conectado; si se desenchufa salta al siguiente y, al volver, regresa. Sin configurar nada hace lo mismo con cualquier dispositivo real conectado, y unos auriculares o un micro que no estén en la lista se usan en cuanto los enchufas (los mandos, monitores y webcams no cuentan). Cada canal puede tener además su propia lista (la música por los altavoces y el juego en los auriculares): se elige en las tiras del mezclador, unidas (cambias una y cambian todas) o separadas. API: `GET /api/priority` y `PUT /api/priority/{output\|mic\|canal}`. |
| Audio espacial | El 5.1/7.1 del dispositivo virtual se coloca alrededor de la cabeza con un modelo de cabeza esférica (Brown y Duda). |
| Volumen inteligente y refuerzo | Compresor por canal (sube lo flojo, contiene lo fuerte) y hasta ±12 dB. |
| Micrófono con IA | RNNoise (`nnnoiseless`), puerta por voz, puerta de ruido, EQ, compresor de voz, limitador con anticipación (un grito nunca pasa del nivel que elijas) y escucha propia. Solo se procesa mientras alguna app graba. |
| Sin eco en Discord | Al compartir la pantalla entera, a tus amigos no les vuelven sus voces ni oyen tu micro dos veces; el juego sí les llega. Mientras compartes, Rust Sonar silencia a Discord en el mezclador de Windows, solo en tus salidas reales y en el cable del micro. Se apaga en *Ajustes → General*. |
| Copiar diagnóstico | Si el micro suena mal, *Ajustes → General → Copiar diagnóstico* deja en el portapapeles la versión de Windows, las frecuencias de los dispositivos, los ajustes del micro y los cortes detectados, para pegarlo en un issue. No se envía nada solo. API: `GET /api/diagnostics`. |
| Modo sin drivers | Los canales sin dispositivo virtual capturan cada app por separado (WASAPI *process loopback*). |
| Ecualizador paramétrico | Hasta 16 bandas por canal, presets y favoritos, curva de respuesta interactiva. |
| Configuraciones de Sonar | Importa y exporta los enlaces de compartir de SteelSeries Sonar. |
| Escritorio | Bandeja del sistema, inicio con Windows, instancia única, instalador propio. |
| Atajos de teclado | Globales (`RegisterHotKey`) para silenciar el micro, todas las salidas o cada canal, y para subir o bajar el volumen personal y el de retransmisión; por defecto Ctrl+Alt+M y Ctrl+Alt+S, se cambian en Ajustes. Funcionan en juegos y con la ventana cerrada. |
| Aviso en pantalla | Al silenciar o activar algo aparece una tarjeta encima de todo (juegos en ventana o sin bordes), transparente al ratón; esquina y duración configurables. |
| API REST | `axum` en `127.0.0.1:7878` (Stream Deck, scripts, web). |
| Control desde el celular | Opcional y apagado por defecto: app Android ([`mobile/`](../mobile/README.md)) para manejar faders, vúmetros, ChatMix, mic, presets y modo streamer por la WiFi de casa. Se empareja con un QR. |
| Idiomas | Español e inglés (`src/i18n.rs`, macros `tr!` y `trf!`). |

## <a id="consumo" href="#consumo"><img src="../assets/readme/icons/chart-bar.svg" width="26" height="26" align="top" alt=""></a> Consumo

Motor y ventana van en procesos separados, los hilos duermen hasta que Windows avisa de algo y el
audio (canales, salida y micro) solo se procesa cuando hace falta. Detalles en el
[README en inglés](../README.md#-benchmark-vs-steelseries-gg).

<img src="../assets/readme/benchmark.gif" alt="Comparativa de consumo" width="90%">

| Escenario | Rust Sonar | SteelSeries GG 123 |
|---|---|---|
| Ventana abierta, sin audio | **0,15 %** · 98 MB · 2 procesos | 0,28 % · 881 MB · 13 procesos |
| En la bandeja, sin audio | **0,01 %** · **4,8 MB** · 1 proceso | 0,06 % · 275 MB · 5 procesos |
| En la bandeja, con audio | **0,26 %** · **5,2 MB** | 0,90 % · 273 MB |
| Espacio en disco | **24 MB** | 1.338 MB |

Medido en un Ryzen 5 4600G (12 hilos), 45 s por escenario. CPU = proceso + `audiodg`, en % del equipo.

## <a id="dispositivos-virtuales" href="#dispositivos-virtuales"><img src="../assets/readme/icons/plugs.svg" width="26" height="26" align="top" alt=""></a> Dispositivos virtuales

Rust Sonar no instala un driver propio: un driver de kernel sin firma de Microsoft solo funciona
con Windows en modo de prueba, que bloquea anti-cheats como Vanguard. Usa dispositivos virtuales
ya firmados y gratuitos de [vb-audio.com](https://vb-audio.com/Cable/):

- **VB-CABLE** (micrófono virtual), **Hi-Fi Cable** y **Voicemeeter Potato** (salidas de canal).
  Se instalan como administrador y hay que reiniciar. Después, «Configurar automáticamente» y,
  si quieres, «Ordenar dispositivos de Windows», que los renombra («Rust Sonar - Juego»,
  «- Chat»…) y oculta los sobrantes. «Mostrar los ocultos» lo deshace.
- **Solo micrófono**: con VB-CABLE nada más, el cable va al micro, los canales se ocultan y no se
  toca el sonido de las apps. *Ajustes → Mostrar los canales de audio* los recupera.
- Los dispositivos de **SteelSeries GG** solo existen con GG abierto, y entonces Rust Sonar se
  pone en pausa para no duplicar el audio.
- **Sin ningún dispositivo virtual**: elige una «salida silenciosa» (una salida real que no
  escuches). Las apps suenan ahí y Rust Sonar las captura una a una y las mezcla en tus auriculares.

## <a id="uso" href="#uso"><img src="../assets/readme/icons/rocket.svg" width="26" height="26" align="top" alt=""></a> Uso

```powershell
cargo run --release
cargo test
cargo test --release -- --ignored --nocapture   # sondas contra el hardware real
```

1. Cierra SteelSeries GG si lo tienes abierto.
2. *Ajustes → Dispositivos virtuales → Configurar automáticamente*.
3. En Discord deja el micrófono en «Default» o elige «Rust Sonar - Micrófono».

## <a id="instalador" href="#instalador"><img src="../assets/readme/icons/package.svg" width="26" height="26" align="top" alt=""></a> Instalador

`powershell -ExecutionPolicy Bypass -File installer\build.ps1` genera un instalador propio (Rust +
egui por fuera, Inno Setup por dentro) que puede instalar también los drivers de VB-Audio.

> **Solo para uso personal.** La licencia de VB-Audio no permite integrar sus paquetes en el
> instalador de otro programa sin permiso del autor. Los drivers no están en el repositorio
> (`instaladores/` está en `.gitignore`). Para distribuir Rust Sonar hay que quitar las tareas
> `cable`, `hifi` y `voicemeeter` de `installer/RustSonar.iss` o pedir permiso a VB-Audio.

## <a id="control-remoto" href="#control-remoto"><img src="../assets/readme/icons/plugs.svg" width="26" height="26" align="top" alt=""></a> Control desde el celular

La app de [`mobile/`](../mobile/README.md) (Flutter; primero Android, iOS necesita una Mac para compilar) controla Rust Sonar desde el celular en la misma WiFi.

1. **Ajustes → Control remoto → Permitir control desde el celular.** Viene apagado: así no escucha nada en la red, no hay mDNS ni hilos de más.
2. **Mostrar QR para emparejar** y escanearlo desde la app (*Emparejar → Escanear QR*). La app también encuentra la PC sola por mDNS (`_rustsonar._tcp`), pero el token sale del QR.
3. **Regenerar token** desconecta a todos los celulares emparejados.

**Se empareja una sola vez.** El token y el interruptor quedan guardados en la PC y el celular guarda la PC en su almacenamiento seguro: al reiniciar la PC o volver a abrir Rust Sonar, la app se reconecta sola. Si el router le da otra IP a la PC, la app la vuelve a encontrar por mDNS con su nombre y reconecta con el mismo token. Solo hay que emparejar de nuevo tras *Regenerar token*, cambiar el puerto o desinstalar.

### Instalar la app en el celular (Android)

Todavía no está en la Play Store: se compila el APK y se instala a mano.

**Opción A: compilarlo en tu PC (Windows, PowerShell)**

```powershell
# 1. Android Studio (trae el Android SDK). Abrilo una vez y terminá su asistente.
winget install --id Google.AndroidStudio -e
# 2. Flutter (no está en winget): clonar el canal estable y sumarlo al PATH.
git clone https://github.com/flutter/flutter.git -b stable C:\src\flutter
[Environment]::SetEnvironmentVariable('Path', $env:Path + ';C:\src\flutter\bin', 'User')
# Abrí una ventana NUEVA de PowerShell y:
flutter doctor --android-licenses      # aceptar las licencias
flutter doctor                         # «Android toolchain» tiene que salir ✓
# 3. Compilar el APK
cd mobile
powershell -ExecutionPolicy Bypass -File tool\bootstrap.ps1
flutter build apk --release            # → mobile\build\app\outputs\flutter-apk\app-release.apk
```

**Opción B: que lo compile GitHub.** El workflow [`.github/workflows/mobile-apk.yml`](../.github/workflows/mobile-apk.yml) compila el APK con cada cambio en `mobile/`. Se descarga en *Actions → App del celular (APK) → la última ejecución → Artifacts → rust-sonar-remote-apk* (un .zip con el APK).

**Pasarlo al celular**, de cualquiera de las dos formas:

- **Por USB:** activá *Opciones de desarrollador → Depuración USB* en el celular, conectalo y corré `flutter install --release` desde `mobile\`.
- **Sin cable:** copiá `app-release.apk` al celular (Drive, WhatsApp a vos mismo, transferencia de archivos por USB…), abrilo y permití *Instalar apps desconocidas* para la app con la que lo abriste. Play Protect puede avisar que es de un desarrollador desconocido: *Más detalles → Instalar de todas formas*.

Después: PC y celular en la misma WiFi, prendé *Control remoto* en Ajustes, abrí la app y escaneá el QR. La primera vez pide permiso de cámara (para el QR) y Android puede preguntar por dispositivos cercanos / red local.

> Los APK compilados en máquinas distintas se firman con claves de depuración distintas: para actualizar la app desde otra compilación, desinstalá la vieja primero (vas a tener que emparejar de nuevo).

**Firewall.** El instalador agrega reglas de entrada para TCP 7879 y UDP 5353 (mDNS) de `rust_sonar.exe`, **solo en redes privadas**, y las quita al desinstalar. La red de Windows tiene que estar como *Privada*. Si cambiás el puerto o usás una compilación sin instalar, Ajustes muestra el comando `netsh` equivalente.

**Seguridad.** El celular habla HTTP plano dentro de tu red con un token de 256 bits (comparado en tiempo constante). Usalo solo en redes de confianza: quien pueda espiar tu WiFi podría ver el token. Desde el celular **no** se puede cerrar Rust Sonar, configurar, tocar dispositivos, importar ni editar el EQ completo: el listener remoto tiene su propia lista de rutas permitidas y responde `404` al resto. Detalles: [`docs/remote/SPEC.md`](remote/SPEC.md) · decisión: [`docs/adr/0001-remote-mode.md`](adr/0001-remote-mode.md) · contrato: [`docs/remote/openapi.yaml`](remote/openapi.yaml).

| RAM (build release, bytes privados) | |
|---|---|
| Modo remoto apagado | 5,1 MB |
| Prendido, sin celulares | 5,9 MB |
| Un celular en la pantalla del micro (despierta el micro) | 6,9 MB |

## <a id="limitaciones-conocidas" href="#limitaciones-conocidas"><img src="../assets/readme/icons/warning.svg" width="26" height="26" align="top" alt=""></a> Limitaciones conocidas

- Depende de dispositivos virtuales de terceros.
- `IAudioPolicyConfigFactory` e `IPolicyConfig` no están documentadas: si Windows las cambia, el
  enrutado por app falla con un error visible y se puede seguir con la captura por aplicación.
- El audio espacial usa un modelo de cabeza esférica, no HRTF medidas (sin elevación).
- El motor despierta unos 0,5 s después de que un canal empiece a sonar.
- Si el proceso se mata a la fuerza, los predeterminados de Windows se quedan en los dispositivos
  virtuales hasta volver a abrir y cerrar Rust Sonar.

---

Licencia [MIT](../LICENSE). Proyecto universitario independiente, sin relación con SteelSeries. «SteelSeries», «GG» y «Sonar»
son marcas de sus propietarios y solo se mencionan para describir la compatibilidad y comparar.
