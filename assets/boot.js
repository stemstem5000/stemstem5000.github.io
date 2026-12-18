// Starts the WebAssembly app. A separate file instead of an inline script,
// so the Content-Security-Policy can forbid inline scripts.
import init from './mahlzeiten-web.js';

init();

// Like an app: no pinch zoom (Safari ignores user-scalable=no in the viewport).
for (const type of ['gesturestart', 'gesturechange', 'gestureend']) {
  document.addEventListener(type, (event) => event.preventDefault(), { passive: false });
}
