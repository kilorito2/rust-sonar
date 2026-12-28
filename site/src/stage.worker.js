import { stage } from './stage.js';

let tell = null;
onmessage = async ({ data }) => {
  if (tell) { tell(data); return; }
  try {
    tell = await stage(data, (view) => postMessage({ view }), () => postMessage({ step: true }));
    postMessage({ ready: true });
  } catch (e) {
    postMessage({ error: e.message });
  }
};
