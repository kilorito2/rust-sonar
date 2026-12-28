import { defineConfig } from 'vite';

export default defineConfig({
  base: './',
  build: { rollupOptions: { input: ['index.html', 'es/index.html'] }, chunkSizeWarningLimit: 900 },
  worker: { format: 'es' }, // la consola se dibuja en otro hilo
});
