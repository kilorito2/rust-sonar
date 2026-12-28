// Escribe index.html (inglés) y es/index.html (español) con los textos de src/strings.mjs.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { strings } from './src/strings.mjs';

const here = (p) => new URL(p, import.meta.url);
// Al publicar, la versión del último release (SITE_VERSION, en .github/workflows/pages.yml); en local, la de Cargo.toml.
const version = process.env.SITE_VERSION || readFileSync(here('../Cargo.toml'), 'utf8').match(/^version\s*=\s*"([^"]+)"/m)[1];
const repo = 'https://github.com/kilorito2/rust-sonar';
const site = 'https://kilorito2.github.io/rust-sonar/'; // las vistas previas al compartir piden la dirección completa
const shared = {
  version,
  repo,
  site,
  installer_mb: 23.3,
  download: `${repo}/releases/download/v${version}/RustSonar-Instalador-${version}.exe`,
};
const template = readFileSync(here('src/template.html'), 'utf8');
const list = (rows) => rows.map(([a, b]) => `<div><dt>${a}</dt><dd>${b}</dd></div>`).join('');

// Fotos de shots/. En vertical se recortan por alto: hace falta más del doble del ancho de la pantalla.
const photo = (shot, lang, alt) => `<figure class="photo ${shot}"><picture>
    <source type="image/avif" srcset="/img/${shot}-${lang}-1600.avif 1600w, /img/${shot}-${lang}-2560.avif 2560w" sizes="(max-width: 860px) 210vw, 100vw">
    <img loading="lazy" src="/img/${shot}-${lang}.webp" width="1600" height="762" alt="${alt}">
  </picture></figure>`;

mkdirSync(here('es'), { recursive: true });
for (const [lang, s] of Object.entries(strings)) {
  const [head, ...rows] = s.bench;
  const ui = Object.fromEntries(['game', 'chat', 'media', 'aux', 'talking', 'quiet', 'noisy', 'clean', 'copied', 'copy_fail', 'sound_fail', 'offline'].map((k) => [k, s[k]]));
  const values = {
    ...shared,
    ...s,
    lang,
    page: lang === 'en' ? site : `${site}${lang}/`,
    root: '/',
    ui: JSON.stringify(ui),
    media_list: list(s.media_list),
    mic_list: list(s.mic_list),
    more_list: list([...s.game_list, ...s.chat_list, ...s.aux_list]),
    band_ranges: s.eq_names.split('|').map((n) => `<label>${n}<input type="range" data-band min="-12" max="12"></label>`).join(''),
    ...Object.fromEntries(['mix', 'eq', 'mic'].map((shot) => [`photo_${shot}`, photo(shot, lang, s[`${shot}_alt`])])),
    bench: `<thead><tr>${head.map((c) => (c ? `<th scope="col">${c}</th>` : '<td></td>')).join('')}</tr></thead><tbody>${rows.map(([h, ...c]) => `<tr><th scope="row">${h}</th>${c.map((v) => `<td>${v}</td>`).join('')}</tr>`).join('')}</tbody>`,
    steps: s.steps.map(([a, b]) => `<li><div><b>${a}</b>${b}</div></li>`).join(''),
    faq: s.faq.map(([q, a]) => `<details><summary>${q}</summary>${a}</details>`).join(''),
  };
  const fill = (text) => text.replace(/\{\{(\w+)\}\}/g, (_, k) => {
    if (values[k] === undefined) throw new Error(`Falta «${k}» en ${lang}`);
    return fill(String(values[k]));
  });
  // Una cifra nunca se separa de su unidad al cambiar de renglón.
  const page = fill(template).replace(/(\d) (?=(MB|s|%)(?!\w))/g, '$1\u00a0').replace(/Windows 10 (and|y) 11/g, (t) => t.replaceAll(' ', '\u00a0'));
  writeFileSync(here(lang === 'en' ? 'index.html' : 'es/index.html'), page);
}
console.log(`Páginas listas (v${version})`);
