// Starts the WebAssembly app. A separate file instead of an inline script,
// so the Content-Security-Policy can forbid inline scripts.
import init from './mahlzeiten-web.js';

init();
