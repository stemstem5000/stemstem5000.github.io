// Starts the WebAssembly app. A separate file instead of an inline script,
// so the Content-Security-Policy can forbid inline scripts.
import init from './hub-web.js';
import { watchForUpdates } from './update.js';

init();

// Like an app: no pinch zoom (Safari ignores user-scalable=no in the viewport).
for (const type of ['gesturestart', 'gesturechange', 'gestureend']) {
  document.addEventListener(type, (event) => event.preventDefault(), { passive: false });
}

// Keeps the home screen's files on the device, so it also starts without a connection.
// Not with `trunk serve` (localhost), where it would keep serving old builds;
// 127.0.0.1 is for trying it out locally.
const workerHere = location.protocol === 'https:' || location.hostname === '127.0.0.1';
if ('serviceWorker' in navigator && workerHere) {
  navigator.serviceWorker.register('./sw.js').catch(() => {});
  watchForUpdates();
}
