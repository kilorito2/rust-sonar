// node shots/card.mjs: la imagen que aparece al compartir el enlace (1200 × 630), una por idioma. Sale de la página ya
// construida: la misma consola y la misma frase, sin menú ni botones.
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';
import { preview } from 'vite';

const root = fileURLToPath(new URL('..', import.meta.url));
const server = await preview({ root, logLevel: 'error', preview: { port: 8141, host: '127.0.0.1' } });
const browser = await chromium.launch({ channel: 'chrome', headless: true, args: ['--ignore-gpu-blocklist', '--use-angle=d3d11'] });
const LINE = { en: 'Free audio mixer for Windows', es: 'Mezclador de audio gratis para Windows' };
try {
  for (const lang of ['en', 'es']) {
    const page = await browser.newPage({ viewport: { width: 1200, height: 630 }, deviceScaleFactor: 1.75, reducedMotion: 'reduce' });
    await page.goto(`http://127.0.0.1:8141/${lang === 'en' ? '' : 'es/'}`);
    await page.addStyleTag({ content: `
      .top, .front, .sent, main > :not(#game) { visibility: hidden !important; }
      html { overflow: hidden; }
      #game .behind { position: fixed; inset: 0; z-index: 2; padding: 54px 60px; height: auto; }
      h1 { font-size: 90px !important; margin: 0 !important; }
      h1 b { display: block; }
      .card { position: fixed; z-index: 3; left: 60px; bottom: 50px; max-width: 400px; font: 650 26px/1.25 Archivo; }
      .card b { display: flex; align-items: center; gap: 14px; font-size: 40px; letter-spacing: -.02em; margin-bottom: 4px; }` });
    await page.evaluate((line) => {
      const card = document.createElement('p'), name = document.createElement('b');
      card.className = 'card';
      name.append(document.querySelector('.brand svg').cloneNode(true), 'Rust Sonar');
      card.append(name, line);
      document.body.append(card);
    }, LINE[lang]);
    await page.waitForFunction(() => document.documentElement.classList.contains('lit'));
    await page.waitForTimeout(1500);
    // Se toma más grande y se achica: los bordes de la consola quedan limpios.
    const shot = (await page.screenshot()).toString('base64');
    const jpg = await page.evaluate(async (data) => {
      const img = await createImageBitmap(await (await fetch(`data:image/png;base64,${data}`)).blob(), { resizeWidth: 1200, resizeHeight: 630, resizeQuality: 'high' });
      const c = Object.assign(document.createElement('canvas'), { width: 1200, height: 630 });
      c.getContext('2d').drawImage(img, 0, 0);
      return c.toDataURL('image/jpeg', 0.9).split(',')[1];
    }, shot);
    writeFileSync(`${root}/public/img/card-${lang}.jpg`, Buffer.from(jpg, 'base64'));
    await page.close();
  }
} finally {
  await browser.close();
  await new Promise((r) => server.httpServer.close(r));
}
