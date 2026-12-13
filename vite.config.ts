import { defineConfig, type Plugin } from 'vitest/config';
import react from '@vitejs/plugin-react';

/**
 * Content-Security-Policy for the published site. `connect-src 'none'` and
 * `form-action 'none'` make it technically impossible for the page (or any
 * bundled dependency) to send data anywhere. Only added to production builds,
 * because the dev server needs inline scripts and a websocket for hot reload.
 */
export const CONTENT_SECURITY_POLICY = [
  "default-src 'self'",
  "script-src 'self'",
  "style-src 'self' 'unsafe-inline'", // React sets inline styles
  "img-src 'self' data: blob:",
  "font-src 'self'",
  "manifest-src 'self'",
  "connect-src 'none'",
  "form-action 'none'",
  "object-src 'none'",
  "worker-src 'none'",
  "base-uri 'none'",
].join('; ');

const contentSecurityPolicy = (): Plugin => ({
  name: 'content-security-policy',
  apply: 'build',
  transformIndexHtml: () => [
    { tag: 'meta', attrs: { 'http-equiv': 'Content-Security-Policy', content: CONTENT_SECURITY_POLICY }, injectTo: 'head-prepend' },
    { tag: 'meta', attrs: { name: 'referrer', content: 'no-referrer' }, injectTo: 'head-prepend' },
  ],
});

export default defineConfig({
  root: 'src/web',
  // Relative asset paths: the site works under any sub-path, e.g. GitHub Pages /<repo>/.
  base: './',
  plugins: [react(), contentSecurityPolicy()],
  build: { outDir: '../../dist', emptyOutDir: true, chunkSizeWarningLimit: 1000 },
  test: { root: '.', include: ['test/**/*.test.ts'] },
});
