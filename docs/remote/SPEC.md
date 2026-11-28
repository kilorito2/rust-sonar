# Rust Sonar Remote — especificación (v1)

Control de Rust Sonar desde el celular, por la WiFi de casa. Dos piezas:

1. **PC (Rust):** «modo remoto» del motor. Expone en la LAN un subconjunto de la API REST con token,
   un WebSocket de estado/vúmetros y anuncio mDNS.
2. **Celular (Flutter):** app `mobile/` (Android primero; iOS a futuro, necesita una Mac).

Estado: implementado en la rama `feature/remote-mobile`. Decisión de arquitectura en
[`docs/adr/0001-remote-mode.md`](../adr/0001-remote-mode.md).

---

## 1. Objetivos y no objetivos

**Objetivos**

- Mover faders, mutear, ChatMix, mic, presets de EQ, modo streamer y canal de cada app desde el celular.
- Vúmetros en vivo (~20 Hz) sin tener que hacer polling.
- Emparejar escaneando un QR; encontrar la PC sola por mDNS.
- **Costo cero con el modo apagado**: ni hilo, ni socket, ni mDNS, ni timers.
- No cambiar nada de la API local `127.0.0.1:7878` (Stream Deck, scripts y la ventana siguen igual).

**No objetivos (v1)**

- TLS / HTTPS (ver §7, riesgo aceptado).
- Acceso desde fuera de la LAN (internet, relay, NAT traversal).
- Editor de EQ completo en el celular (solo presets).
- Cambiar dispositivos, importar configuraciones, cerrar la app o tocar Windows desde el celular.

---

## 2. Configuración (`Settings`, `src/config.rs`)

| Campo            | Tipo             | Default | Notas |
|------------------|------------------|---------|-------|
| `remote_enabled` | `bool`           | `false` | Prende/apaga el listener LAN y el mDNS en caliente. |
| `remote_port`    | `u16`            | `7879`  | Puerto TCP del listener remoto. |
| `remote_token`   | `Option<String>` | `None`  | 32 bytes aleatorios (CSPRNG del SO) en base64url sin relleno (43 caracteres). Se genera la primera vez que se prende el modo. |
| `remote_iface`   | `Option<String>` | `None`  | Nombre del adaptador elegido para el QR y el mDNS (`None` = automático). |

Todos con `#[serde(default)]` (heredado del `#[serde(default)]` de `Settings`): un `config.json`
viejo carga sin errores (hay test).

**El token es del motor.** La ventana manda la configuración entera en cada cambio
(`PUT /api/ui/settings`); ese handler conserva siempre el `remote_token` que ya tiene el motor, para
que una copia vieja de la ventana no pueda pisarlo. Solo cambia con «Regenerar token».

---

## 3. Modelo de seguridad

### 3.1 Dos listeners

| Listener | Dirección | Auth | Cuándo existe |
|----------|-----------|------|---------------|
| Local (existente) | `127.0.0.1:api_port` (7878) | ninguna | siempre (igual que hoy) |
| Remoto (nuevo) | `0.0.0.0:remote_port` (7879) | Bearer token | solo con `remote_enabled == true` |

Los dos corren en **el mismo runtime tokio de un hilo** del hilo `api`. El remoto lo levanta y lo
baja un supervisor (`remote::supervise`), una tarea que con el modo apagado está dormida en un
`Notify` (sin timers, sin sockets).

### 3.2 Autenticación

- `Authorization: Bearer <token>` en todas las rutas salvo `GET /api/remote/info`.
- Solo para `GET /api/remote/ws` se acepta también `?token=<token>` (algunos clientes WS no pueden
  mandar cabeceras).
- Comparación en **tiempo constante** (`subtle::ConstantTimeEq`).
- Sin token, token malo o modo sin token generado → `401` con cuerpo vacío. La respuesta es idéntica
  para todas las rutas (existan o no): un cliente sin token no puede saber qué rutas hay.
- El token **nunca** se imprime en logs ni va en el mDNS. Solo sale por el QR (pantalla de Ajustes)
  y por `GET /api/ui/remote`, que solo existe en el listener local y además exige `Host` de loopback
  (defensa contra *DNS rebinding*).

### 3.3 Allowlist del router remoto

Todo lo que no esté en esta tabla responde `404` (también un método distinto en una ruta que sí
existe), siempre **después** de pasar la autenticación.

| Método | Ruta | Handler reutilizado de `api.rs` | Respuesta remota |
|--------|------|-------------------------------|------------------|
| GET | `/api/state` | — | `RemoteState` |
| GET | `/api/apps` | — | `[RemoteApp]` |
| PATCH | `/api/master` | `set_master` | `RemoteState` |
| PUT | `/api/chatmix` | `set_chatmix` | `RemoteState` |
| PATCH | `/api/channels/{ch}` | `patch_channel` | `RemoteState` |
| POST | `/api/channels/{ch}/eq/preset/{name}` | `set_eq_preset` | `RemoteState` |
| PATCH | `/api/mic` | `patch_mic` | `RemoteState` |
| PATCH | `/api/streamer` | `patch_streamer` (sin `device`) | `RemoteState` |
| PATCH | `/api/streamer/channels/{ch}` | `patch_stream_send` | `RemoteState` |
| PUT | `/api/apps/{name}` | `set_app_channel` | `RemoteState` |
| GET | `/api/remote/ws` | nuevo | WebSocket (§4) |
| GET | `/api/remote/info` | nuevo, **sin auth** | `{"app","version","name","auth":"bearer","v":1}` |

**Bloqueadas sí o sí** (no están en el router remoto): `/api/quit`, `/api/setup`, `/api/devices`,
`/api/devices/*`, `/api/import`, `/api/channels/{ch}/export`, `/api/ui/*`, `PUT /api/channels/{ch}/eq`.

Los handlers de `api.rs` se reutilizan tal cual (`pub(crate)`): el wrapper remoto llama al handler y
descarta su respuesta (que trae `Settings` entero) para devolver `RemoteState`. Así la lógica de
validación y *clamping* es una sola y la API local no cambia.

Restricciones extra solo en remoto:

- `PATCH /api/streamer`: el campo `device` se ignora (el celular no elige dispositivos).
- `PUT /api/apps/{name}`: `name` de 1 a 64 caracteres, sin caracteres de control (evita llenar
  `app_routes` de basura).
- Cuerpo máximo: **8 KiB** (`DefaultBodyLimit`); mensajes WS de como mucho 1 KiB.

### 3.4 `RemoteState` (lo único que ve el celular)

```jsonc
{
  "name": "MI-PC",                       // nombre de la PC
  "paused": false,                       // en pausa por SteelSeries GG
  "master":  { "volume": 0.8, "muted": false },
  "chatmix": { "enabled": true, "value": 0.0 },          // -1 todo juego … 1 todo chat
  "channels": [                                          // siempre game, chat, media, aux
    { "id": "game", "volume": 1.0, "muted": false, "boost_db": 0.0,
      "smart_volume": false, "spatial": false,
      "preset": "Graves+", "preset_modified": false }
  ],
  "mic": { "enabled": true, "muted": false, "volume": 1.0,
           "noise_suppression": true, "suppression": "normal",
           "preset": null, "preset_modified": false },
  "streamer": { "enabled": false, "available": false, "volume": 1.0, "muted": false,
                "channels": [ { "id": "game", "volume": 1.0, "muted": false } ],
                "mic": { "volume": 1.0, "muted": false } },
  "apps": [ { "name": "discord", "channel": "chat", "ok": true } ],
  "presets": { "game": ["Plano", "Graves+", "…", "Mi preset"], "chat": [], "media": [], "aux": [], "mic": [] }
}
```

Fuera a propósito: IDs WASAPI, rutas de archivos, dispositivos ocultos/renombrados, atajos, puertos,
el token, PIDs y mensajes de error internos. `streamer.available` indica si hay salida de
retransmisión asignada (sin decir cuál).

### 3.5 Límites y DoS

- Como mucho **4 WebSockets** simultáneos; el quinto recibe `503`.
- Cada envío por WS tiene timeout de 2 s: un cliente que no lee pierde la conexión y libera el cupo.
- El tick de vúmetros existe solo por conexión abierta (sin clientes, no hay timers).
- `ui_mic_until` se renueva solo mientras un cliente lo pida explícitamente (§4).

### 3.6 Revocación

«Regenerar token» (Ajustes → Control remoto) genera uno nuevo: todas las peticiones REST con el
viejo pasan a `401` y los WebSockets abiertos se cierran (cada conexión comprueba 4 veces por
segundo que su token sigue vigente y que el modo sigue prendido).

---

## 4. Protocolo WebSocket `GET /api/remote/ws`

- Auth: `Authorization: Bearer <token>` o `?token=<token>`.
- Mensajes de texto JSON con campo `type`.

**Servidor → cliente**

| `type` | Cuándo | Contenido |
|--------|--------|-----------|
| `state` | al conectar y cada vez que cambia (comparando el JSON, revisado a 4 Hz) | `{"type":"state","state":RemoteState}` |
| `meters` | a 20 Hz mientras la conexión esté abierta | `{"type":"meters","game","chat","media","aux","master","mic_in","mic_out","stream"}` — picos lineales 0…1 |
| `pong` | respuesta a `ping` | `{"type":"pong"}` |

**Cliente → servidor**

| Mensaje | Efecto |
|---------|--------|
| `{"type":"subscribe","mic_meters":true}` | Mientras esté en `true`, en cada tick se renueva `ui_mic_until` (+1,5 s) y se despierta el micro, igual que `GET /api/ui/meters?mic=1`. Con `false` (o al cerrarse la conexión) se deja de renovar y el micro vuelve a su modo «a demanda» en 1,5 s. |
| `{"type":"ping"}` | Responde `pong`. |

Los cambios se hacen por REST; el WS solo empuja estado. Mensajes desconocidos se ignoran; texto de
más de 1 KiB o binario cierra la conexión.

---

## 5. Emparejamiento y descubrimiento

### 5.1 QR

```
rustsonar://pair?host=<ip-lan>&port=<puerto>&token=<token>&name=<nombre-pc>&v=1
```

Valores con *percent-encoding* (RFC 3986, no reservados sin codificar). Lo genera `remote::qr` y se
dibuja en Ajustes como textura de egui (crate `qrcode`, sin la feature `image`).

### 5.2 Elección de la IP

`remote::net` enumera adaptadores con `GetAdaptersAddresses` y se queda con los que:

- están conectados (`IfOperStatusUp`), no son loopback ni túnel;
- tienen **puerta de enlace** IPv4 y una IPv4 privada (10/8, 172.16/12, 192.168/16);
- no parecen virtuales/VPN por su nombre o descripción (VirtualBox, Hyper-V, vEthernet, VMware,
  WSL, TAP, TUN, WireGuard, Tailscale, ZeroTier, OpenVPN, Hamachi, VPN…).

Orden: primero el adaptador de la ruta por defecto (el que usaría el sistema para salir a
internet, obtenido con un `UdpSocket::connect` que no envía nada), después el resto. Si hay más de
uno, Ajustes muestra un selector (`remote_iface`).

### 5.3 mDNS

- Servicio `_rustsonar._tcp.local.`, instancia = nombre de la PC, puerto = `remote_port`,
  TXT `v=1`, `name=<pc>`. Solo con la IP elegida.
- Solo mientras el modo esté prendido; al apagarlo se des-registra y se apaga el demonio.
- El token **nunca** va en el TXT.
- Crate `mdns-sd` (sin features por defecto).

---

## 6. Firewall de Windows

- El instalador (`installer/RustSonar.iss`) agrega dos reglas de entrada, **solo perfil Privado**,
  para `{app}\rust_sonar.exe`: TCP 7879 y UDP 5353 (mDNS). Las borra al desinstalar.
- Si el usuario cambia el puerto o corre una build sin instalar, Ajustes muestra un aviso con el
  comando `netsh` equivalente y recuerda que la red tiene que estar como **Privada**.

---

## 7. Riesgos aceptados y mejoras futuras

- **HTTP plano en la LAN.** Cualquiera en la misma red que pueda espiar el tráfico (WiFi abierta,
  ARP spoofing) puede ver el token y controlar el mezclador. El daño posible está acotado por la
  allowlist (volúmenes, mutes, presets, canal de apps): no hay acceso a archivos, dispositivos, ni
  a cerrar la app. Mitigación: usarlo solo en redes de confianza; regenerar el token si se sospecha.
  **Futuro:** TLS con certificado autofirmado y *pinning* del fingerprint en el QR.
- El token se guarda en claro en `%APPDATA%\RustSonar\config.json` (igual que el resto de la
  configuración; cualquier proceso del usuario ya podía controlar la API local sin token).
- La API local sin auth es vulnerable a *DNS rebinding* desde un navegador (riesgo previo a este
  cambio). Para no cambiar su comportamiento solo se protege la ruta nueva `GET /api/ui/remote`
  (exige `Host` de loopback). **Futuro:** validar `Host` en toda la API local.

---

## 8. Criterios de aceptación

Verificado en la rama (Windows 11, build release, 2026-11-28):

- [x] Modo apagado: sin socket en 7879, sin mDNS, sin hilo nuevo (`Get-NetTCPConnection`, `netstat`, número de hilos).
- [x] Sin token / token malo → `401`; token bueno → `200` (tests + `curl.exe` contra la IP LAN + Postman/newman).
- [x] `/api/quit`, `/api/setup`, `/api/devices/*`, `/api/import`, `/api/ui/*`, `PUT …/eq` remotos → `404` (y la app sigue viva).
- [x] Config vieja sin campos `remote_*` carga (test).
- [x] Payload del QR bien formado (test) y el QR de la pantalla decodifica exactamente al payload (OpenCV sobre una captura).
- [x] Prender/apagar levanta/baja el listener y el mDNS sin reiniciar (por `PUT /api/ui/settings`, el mismo camino que la ventana).
- [x] mDNS visible desde otro cliente mDNS (`browse_live`) con TXT `v=1`, `name=…` y sin token.
- [x] WebSocket: `state` al conectar, vúmetros a 20 Hz, `pong`, `subscribe mic_meters` despierta el micro y al irse vuelve a «a demanda».
- [x] Regenerar token corta los WebSockets abiertos y el token viejo pasa a `401`.
- [ ] Prueba real con un Android por WiFi (pendiente: la app Flutter no se pudo compilar en esta máquina).
