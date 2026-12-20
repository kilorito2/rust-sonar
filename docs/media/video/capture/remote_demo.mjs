// Plays the part of the phone: drives Rust Sonar through the remote listener (port 7879, the same
// REST calls and token the Android app uses) and records the WebSocket stream (state + meters) the
// phone receives. The recording feeds the Flutter frame renderer (mobile/tool/video_frames_test.dart).
//
//   node remote_demo.mjs <token> <out.json> [--idle]
import fs from 'node:fs';

const [token, out, mode] = process.argv.slice(2);
const BASE = 'http://127.0.0.1:7879';
const H = {Authorization: `Bearer ${token}`, 'Content-Type': 'application/json'};
const patch = (path, body) => fetch(BASE + path, {method: 'PATCH', headers: H, body: JSON.stringify(body)}).catch(() => {});

const log = [];
const events = [];
const t0 = Date.now();
const now = () => Date.now() - t0;
const ws = new WebSocket(`ws://127.0.0.1:7879/api/remote/ws?token=${token}`);
ws.onmessage = (e) => log.push({t: now(), m: JSON.parse(e.data)});
await new Promise((r) => (ws.onopen = r));

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const ease = (x) => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);
async function fade(ch, from, to, ms) {
  events.push({t: now(), type: 'drag', ch, from, to, ms});
  const steps = Math.round(ms / 50); // the app sends at most one value every 50 ms
  for (let i = 1; i <= steps; i++) {
    const v = from + (to - from) * ease(i / steps);
    patch(`/api/channels/${ch}`, {volume: Math.round(v * 1000) / 1000});
    await sleep(50);
  }
}
async function at(ms) { const w = ms - now(); if (w > 0) await sleep(w); }
const tap = (type, extra) => events.push({t: now(), type, ...extra});

if (mode !== '--idle') {
  await at(1000); await fade('chat', 1, 0.2, 2000);
  await at(3600); tap('tap', {what: 'mute', ch: 'media'}); patch('/api/channels/media', {muted: true});
  await at(4600); await fade('chat', 0.2, 1, 1600);
  await at(6800); tap('tap', {what: 'mute', ch: 'media'}); patch('/api/channels/media', {muted: false});
  await at(7600); tap('tap', {what: 'tab', tab: 'mic'}); ws.send(JSON.stringify({type: 'subscribe', mic_meters: true}));
  await at(8400); tap('tap', {what: 'micmute'}); patch('/api/mic', {muted: true});
  await at(9900); tap('tap', {what: 'micmute'}); patch('/api/mic', {muted: false});
  await at(10800);
} else {
  await at(5000);
}
ws.close();
fs.writeFileSync(out, JSON.stringify({start: t0, events, log}));
console.log(`${log.length} messages, ${events.length} events -> ${out}`);
