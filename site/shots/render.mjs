// node shots/render.mjs [toma,toma] [es,en] [ancho] [muestras] ['{"ajuste":…}']
import { writeFileSync, mkdirSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';
import { createServer } from 'vite';

const root = fileURLToPath(new URL('..', import.meta.url));
const [shots = 'mix,eq,mic', langs = 'es,en', w = 2880, spp = 256, set = '{}'] = process.argv.slice(2);
mkdirSync(`${root}/shots/raw`, { recursive: true });

const server = await createServer({
  root, configFile: false, logLevel: 'error',
  server: { port: 8140, host: '127.0.0.1', hmr: false },
  optimizeDeps: { entries: ['shots/index.html'] },
  plugins: [{
    name: 'estudio',
    enforce: 'pre',
    transform(code, id) {
      if (!id.replaceAll('\\', '/').endsWith('/src/scene.js')) return;
      // La escena entera, y sin las sombras pintadas en la tapa: aquí las hace la luz.
      const swap = (a, b) => { if (!code.includes(a)) throw Error(`cambió scene.js: ${a}`); code = code.replace(a, b); };
      swap('return {\n    resize,', 'return {\n    scene,\n    resize,');
      swap('const shade = (x, z, w, d, r, blur, alpha) => smudge(', 'const shade = () => {}; const unused = (x, z, w, d, r, blur, alpha) => smudge(');
      return code;
    },
    configureServer(s) {
      s.middlewares.use('/ui/', async (req, res) => res.end(await readFile(`${root}/../target${req.url}`)));
      s.middlewares.use('/save', (req, res) => {
        const q = new URL(req.url, 'http://x').searchParams, parts = [];
        req.on('data', (d) => parts.push(d)).on('end', () => {
          writeFileSync(`${root}/shots/raw/${q.get('file')}.${q.get('w')}x${q.get('h')}.f16`, Buffer.concat(parts));
          res.end();
        });
      });
    },
  }],
});
await server.listen();
const browser = await chromium.launch({ channel: 'chrome', headless: true, args: ['--enable-unsafe-webgpu', '--ignore-gpu-blocklist', '--use-angle=d3d11'] });
try {
  for (const lang of langs.split(',')) for (const shot of shots.split(',')) for (const one of [JSON.parse(set)].flat()) {
    const page = await browser.newPage();
    let bad;
    page.on('console', (m) => (m.type() === 'error' || m.type() === 'warning') && console.log(m.type(), m.text().slice(0, 600)));
    page.on('pageerror', (e) => { bad = e; });
    await page.goto(`http://127.0.0.1:8140/shots/index.html?${new URLSearchParams({ shot, lang, w, spp, set: JSON.stringify(one), out: one.out ?? `${lang}-${shot}` })}`);
    const until = Date.now() + 15 * 60e3;
    let r;
    while (!(r = await page.evaluate(() => globalThis.finished)) && !bad && Date.now() < until) await new Promise((k) => setTimeout(k, 500));
    console.log(lang, shot, one.out ?? '', r ? `${r.W}x${r.H} ${r.seconds.toFixed(0)} s` : bad ?? 'se acabó el tiempo');
    await page.close();
  }
} finally {
  await browser.close();
  await server.close();
}
