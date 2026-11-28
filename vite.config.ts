import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';

export default defineConfig({
  root: 'src/web',
  // Relative asset paths: the site works under any sub-path, e.g. GitHub Pages /<repo>/.
  base: './',
  plugins: [react()],
  build: { outDir: '../../dist', emptyOutDir: true, chunkSizeWarningLimit: 1000 },
  test: { root: '.', include: ['test/**/*.test.ts'] },
});
