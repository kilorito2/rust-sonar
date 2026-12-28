# Dirección de arte

**La idea:** la app hecha objeto. Rust Sonar es un mezclador, así que la página es uno: una consola 3D que se toca, se enchufa y se oye. El remate es que no existe: «No es un aparato. Son 5 MB de memoria».

**El recorrido** es una sola toma. La consola nunca se cambia por una imagen; la cámara la rodea y se detiene en lo que cada canal explica.

| Parada | Color | Qué se ve | Qué se puede hacer |
|---|---|---|---|
| Juego | `#34d399` | la consola entera, tapando un poco el titular | bajar el fader verde: la palabra del título se afina con él |
| Chat | `#60a5fa` | el fader del juego baja solo cuando alguien habla | apagar la bajada automática |
| Media | `#fbbf24` | perillas y pantalla del ecualizador | girarlas |
| Micro | `#f472b6` | el ruido como polvo alrededor del micrófono; el scroll lo limpia | el interruptor |
| 5 MB | `#a78bfa` | caen 275 cubos de SteelSeries GG junto a 5 de Rust Sonar | — |
| La app | `#0a0a0a` | fotos de la app en un monitor y la comparación | — |
| Instalar | `#ededed` | la parte de atrás: tres cables, tres drivers | elegir drivers los enchufa y suma la descarga |

**Carga:** los cinco canales a pantalla completa, como medidores de LED. Cada uno sube cuando termina de verdad una parte de la consola (placa de video, luces, modelo, serigrafía, materiales); el que está en curso titila. Con todo arriba, el canal de la sección que hay detrás ocupa la pantalla y se vuelve su fondo.

- Se abre a los 3 s aunque la consola no haya llegado, o antes con un clic, una tecla o la rueda. Si el código no llega nunca, lo abre el CSS a los 5 s.
- No aparece con movimiento reducido, alto contraste, sin JavaScript, sin lugar para la consola ni al cambiar de idioma.
- El texto está detrás desde el primer cuadro, también para lectores de pantalla.

**Arranque:** mientras se abre la carga, los faders suben, los cables se enchufan y la palabra crece con el fader. Dura 1,6 s y no bloquea nada.

**Tipografía:** Archivo variable. El ancho y el peso son el «volumen» de la palabra.

**Movimiento:** todo amortiguado (cámara λ 6, controles λ 18, cables λ 5). El scroll es el del navegador.

**La consola** tiene que pasar por una foto de producto. Carcasa con pintura en polvo, tapa con los huecos cortados de verdad, tornillos Allen, perillas moleteadas con tapa de aluminio torneado, LED detrás de acrílico, micrófono de malla y cables trenzados. La luz es la de un estudio: una caja grande a la izquierda, una tira lateral y un contraluz. El color del fondo rebota en los metales y en los costados. Formas, texturas y acabados viven en `src/parts.js`; el armado, en `src/scene.js`.

**Sonido:** apagado al entrar; los archivos se bajan recién al pulsar «Escuchar». Las voces (ElevenLabs v4, en español y en inglés), los efectos y la música son tomas de `audio/src`; `python audio/mix.py` arma los bucles en `public/audio` y las envolventes que mueven los LED. Todos duran 8 o 16 s, así nada se desfasa. Nivel de salida cerca de 0,008 RMS (`OUT` en `src/main.js`), sin compresor: suena de fondo y entra de a poco.

**Idioma:** el inglés es la página raíz; el español está en `/es/`. No se redirige a nadie por el idioma de su navegador. Al cambiarlo no se recarga nada (`src/lang.js`): la consola sigue viva, lo que está a la vista cambia palabra por palabra en una ola que baja por la pantalla, las fotos se funden y las voces se cruzan en fase con los LED. Cada palabra nueva se enciende y toma la tinta de su texto. Con movimiento reducido cambia de una vez; sin JS, el enlace lleva a la otra página. Las dos versiones salen de `src/template.html` y sus textos tienen que llevar las mismas etiquetas en el mismo orden.

**Fotos de la app:** el mismo estudio con las luces bajas. La interfaz es la de verdad: `cargo test -- --ignored web_shots` la dibuja a 4032×2520 con datos de ejemplo. `npm run shots` la pone en un monitor detrás de la consola, traza la luz rayo a rayo (tarda unos 20 minutos) y revela las tomas en `public/img`. Cada toma vive en `shots/shots.js`: cámara, enfoque y luces; el resplandor de la pared lleva el color del canal. Van a sangre y sus negros son la tinta de la sección, sin marco. Hay que repetirlas si cambia la interfaz.

**Descarga:** al pulsar el botón, la descarga empieza y un panel con la carcasa de la consola muestra las dos ventanas de SmartScreen, con el botón que hay que pulsar encendido. El certificado es propio, así que Windows dice «editor desconocido»: el texto lo explica y lo firma kilorito. Fuera de Windows no se ofrece un .exe: el botón manda el enlace al PC (menú de compartir o copiar).

**Entre paradas** la consola viaja sola: el texto se apaga al soltarse y se enciende al llegar. En celular, bajar la página manda sobre la consola: un fader solo se toma si se tira de él hacia abajo (o hacia arriba cuando está bajo), las perillas giran de costado y las teclas responden al soltar.

**Encuadres** (los cortes están en `style.css`, en `--frame`; `main.js` los lee y `scene.js` acomoda la cámara):

- `wide`: texto a un lado, consola al otro.
- `tall`: texto arriba. La consola mide el hueco que queda debajo y se ajusta a él, sea cual sea el idioma o el celular. No hay medidas por modelo.
- `low` (hasta 540 px de alto): celular acostado o PC con zoom al 200 %. Texto en una columna de 42vw.
- `flat` (bajo y angosto, zoom al 400 %): sin consola, todo en columna.

Si el texto no entra en su parada, se desliza hasta mostrar el final y ahí se fija. Nada queda fuera de alcance.

**Texto y consola:** a lo ancho, cada bloque termina antes del borde de la consola o de sus cables (los topes, en `vw`, están juntos en `style.css`). Solo el titular de la portada pasa por detrás. Los títulos de dos frases llevan un `<span>` por frase, en los dos idiomas, y cortan ahí. Una cifra no se separa de su unidad: el espacio duro lo pone `build.mjs`.

**Lo que dibuja el navegador** también es de la página: selección, barra de desplazamiento, más y menos de las preguntas, y en el celular la barra del navegador toma el color de la sección.

**Rendimiento:** la consola se arma y se dibuja en otro hilo (`stage.worker.js`), así que nunca frena el texto ni el scroll. Reglas para que siga así:

- `main.js` solo manda datos, y solo cuando en la consola se va a notar. Quieta, se dibuja al ritmo de los LED (25 por segundo); con las fotos o los pasos delante, no se dibuja.
- `scene.js` no puede usar `document` ni nada de la página. Qué control hay bajo el dedo lo calcula `desk.js` con la cámara del último cuadro.
- Donde el navegador no puede dibujar en otro hilo, el mismo código corre en la página.
- Primero se pinta el texto y después se abre la placa de video.
- Lo que cambia con el scroll no se escribe en propiedades que hereda toda la página (`--sky` no se hereda).

**Tamaños:** 5 MB es la memoria, 23 MB el instalador y 102,9 MB todo con cables. Decir siempre cuál es cuál.

**Pausa:** el botón junto a Sonido detiene lo que se mueve solo (LED, motas, onda, «Hablando»). La cámara y los controles siguen, porque los mueve la persona, y el sonido va aparte. Con movimiento reducido la página empieza en pausa. En la portada del celular la barra no tiene lugar y el botón va junto al principal.

**Avisos:** una sola zona (`.sent`, `say()` en `main.js`) para enlace copiado, sin sonido y sin internet. Dice qué pasó y qué hacer. La confirmación se va sola; un error se queda hasta que la persona sigue con lo suyo.

**Si algo falla:** sin internet, Descargar avisa en vez de decir que está bajando. Si la placa de video se reinicia, la consola vuelve igual; si en cinco segundos a la vista no vuelve, quedan las columnas. En alto contraste de Windows cada estado se dibuja con los colores del sistema (`forced-colors`, al final de `style.css`).

**Al compartir el enlace** sale `public/img/card-<idioma>.jpg` (`npm run card`, desde la propia página). La dirección pública está en `site`, en `build.mjs`: si la página se publica en otro lado, hay que cambiarla ahí.

**Respaldos:** sin WebGL o sin JS, columnas de color con el mismo texto. Con movimiento reducido, la cámara salta entre paradas y solo se dibuja cuando algo cambia. Cada control de la consola tiene un `range` que aparece al llegar con Tab.

**Descartado:** cursor propio, scroll suave, pantalla de carga, modelos descargados (todo es geometría de `src/scene.js`).

## Publicar

Lo que llega a `site/` en `main` se publica solo en https://kilorito2.github.io/rust-sonar/ (`.github/workflows/pages.yml`). Un release nuevo también la vuelve a publicar, con el botón apuntando a ese instalador. El peso del instalador (`installer_mb` y los «23 MB» de `strings.mjs`) se cambia a mano.

## Comandos

`npm run dev` · `npm run build` (sale en `dist/`) · `npm run card` (imagen para compartir) · `npm run preview` → http://127.0.0.1:8138
