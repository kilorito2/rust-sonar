# ADR 0001 — Modo remoto: listener LAN aparte, con token, en el runtime de la API

- **Estado:** aceptada
- **Fecha:** 2026-11-28
- **Contexto de código:** `src/api.rs`, `src/remote/`, `src/config.rs`, `src/ui/settings.rs`
- **Spec:** [`docs/remote/SPEC.md`](../remote/SPEC.md)

## Contexto

Rust Sonar expone una API REST sin autenticación en `127.0.0.1:7878`. La usan la ventana (que corre
en otro proceso y sincroniza por `/api/ui/*`), Stream Deck y scripts. Queremos controlar el
mezclador desde una app de celular en la misma WiFi.

Restricciones:

1. No romper nada de lo que usa la API local.
2. El motor presume de muy poca memoria en segundo plano: con la función apagada el costo tiene que
   ser cero (sin hilo, socket ni mDNS).
3. La red de casa no es de confianza total (invitados, IoT): no se puede exponer la API tal cual.
4. Sin dependencias pesadas ni un segundo runtime.

## Opciones consideradas

| Opción | A favor | En contra |
|--------|---------|-----------|
| **A. Bindear la API existente a `0.0.0.0` con auth opcional** | Mínimo código | Expone `/api/quit`, `/api/setup`, `/api/ui/*`, dispositivos… Cambia el comportamiento local (o obliga a Stream Deck a mandar token). |
| **B. Listener aparte en `0.0.0.0:7879` con allowlist y token, en el mismo runtime** | La API local queda idéntica. Superficie mínima y explícita. Apagado = no existe. Un solo runtime de un hilo. | Hay que mapear respuestas a un `RemoteState` acotado. |
| C. Proceso o hilo/runtime separado para el remoto | Aislamiento | Más memoria y más hilos; duplicaría estado. |
| D. Relay en la nube | Funciona fuera de casa | Servidor propio, cuentas, privacidad. Fuera de alcance. |

## Decisión

**Opción B.**

- `src/remote/` con un router propio que **reutiliza** los handlers de `api.rs` (`pub(crate)`) a
  través de wrappers finos que devuelven `RemoteState` en lugar de `Settings` entero.
- Autenticación Bearer (32 bytes de `getrandom`, base64url) comparada en tiempo constante (`subtle`).
- Un supervisor (`remote::supervise`) vive en el runtime de la API y duerme en un `tokio::sync::Notify`.
  Se despierta solo cuando la ventana manda configuración o se regenera el token; entonces levanta o
  baja el listener (`axum::serve(...).with_graceful_shutdown`) y el anuncio mDNS (`mdns-sd`).
- WebSocket por conexión con su propio `interval` de 50 ms: si no hay conexiones no hay timers.
- El token es propiedad del motor: `PUT /api/ui/settings` no puede cambiarlo.

## Consecuencias

- **+** La API local, la ventana, Stream Deck y los scripts no notan nada.
- **+** Con el modo apagado: una tarea dormida en el runtime existente (bytes), nada más.
- **+** Superficie remota auditable en un solo archivo (`src/remote/routes.rs`).
- **−** HTTP plano: el token viaja en claro por la LAN. Riesgo aceptado para v1 y acotado por la
  allowlist; TLS con *pinning* queda como mejora (ver SPEC §7).
- **−** `mdns-sd` crea su propio hilo y sockets UDP mientras el modo está prendido (es el costo de
  anunciarse; se libera al apagar).
- **−** Las respuestas remotas son distintas de las locales (`RemoteState` vs estado completo):
  documentado en la spec y en `docs/remote/openapi.yaml`.
