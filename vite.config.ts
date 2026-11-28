import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';

const API_PORT = Number(process.env.API_PORT ?? 3001);

export default defineConfig({
  root: 'src/web',
  plugins: [react()],
  build: { outDir: '../../dist', emptyOutDir: true, chunkSizeWarningLimit: 1000 },
  server: { proxy: { '/api/': `http://localhost:${API_PORT}` } },
  test: { root: '.', include: ['test/**/*.test.ts'] },
});
