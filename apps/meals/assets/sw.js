// Service worker: keeps the app's own files on the device, so the app also
// starts without a connection. The data (GitHub API) is not touched here: the
// app keeps its own encrypted copy of each household (crate spaces-web).
//
// Every request for the page gets the stored page at once, and the stored
// page is refreshed in the background: a new version shows on the next start.
// The files of a build carry ?v=<build>, so an old page never meets new files.
// Only the files of the stored page and of the one before are kept.

const scope = new URL(self.registration.scope);
const pageUrl = scope.href;
// All apps share one site and so one cache storage: each keeps its own cache.
const CACHE = `app-files:${scope.pathname}`;

// At once on the first visit: the page and the files of its build.
self.addEventListener('install', (event) => {
  self.skipWaiting();
  event.waitUntil(storeBuild().catch(() => {}));
});
self.addEventListener('activate', (event) => event.waitUntil(self.clients.claim()));

self.addEventListener('fetch', (event) => {
  const request = event.request;
  const url = new URL(request.url);
  if (request.method !== 'GET' || url.origin !== scope.origin || !url.href.startsWith(pageUrl)) {
    return; // GitHub and everything outside the app: straight to the network
  }
  if (request.mode === 'navigate') {
    event.respondWith(page(event));
  } else if (url.searchParams.has('v')) {
    event.respondWith(file(event, request));
  } else {
    event.respondWith(other(event, request));
  }
});

async function storeBuild() {
  const cache = await caches.open(CACHE);
  const response = await fetch(pageUrl, { cache: 'no-cache' });
  if (!response.ok) {
    return;
  }
  const html = await response.clone().text();
  // The page names the stylesheet and boot.js, boot.js the loader, the loader the WebAssembly.
  const files = [];
  const add = async (text, base, pattern) => {
    for (const match of text.matchAll(pattern)) {
      const url = new URL(match[1], base).href;
      const file = await fetch(url);
      if (file.ok) {
        files.push([url, file.clone()]);
        if (!new URL(url).pathname.endsWith('.wasm')) {
          await add(await file.text(), url, /['"](\.?\/?[\w.-]+\?v=\d+)['"]/g);
        }
      }
    }
  };
  await add(html, pageUrl, /(?:href|src)="(\.\/[\w.-]+\?v=\d+)"/g);
  for (const [url, file] of files) {
    await cache.put(url, file);
  }
  await cache.put(pageUrl, response);
}

// The page: the stored one right away, a fresh one fetched in the background.
async function page(event) {
  const cache = await caches.open(CACHE);
  const stored = await cache.match(pageUrl);
  const fresh = fetch(pageUrl, { cache: 'no-cache' }).then(async (response) => {
    if (response.ok) {
      const previous = stored ? buildOf(await stored.clone().text()) : null;
      await cache.put(pageUrl, response.clone());
      await prune(cache, [buildOf(await response.clone().text()), previous]);
    }
    return response;
  });
  if (stored) {
    event.waitUntil(fresh.catch(() => {}));
    return stored;
  }
  return fresh;
}

// Files of a build never change: from the store if there, else from the network (and stored).
async function file(event, request) {
  const cache = await caches.open(CACHE);
  const stored = await cache.match(request);
  if (stored) {
    return stored;
  }
  const response = await fetch(request);
  if (response.ok) {
    event.waitUntil(cache.put(request, response.clone()));
  }
  return response;
}

// Icons, manifest: from the network, the stored copy without a connection.
async function other(event, request) {
  const cache = await caches.open(CACHE);
  try {
    const response = await fetch(request);
    if (response.ok) {
      event.waitUntil(cache.put(request, response.clone()));
    }
    return response;
  } catch (error) {
    const stored = await cache.match(request);
    if (stored) {
      return stored;
    }
    throw error;
  }
}

function buildOf(html) {
  const match = /\?v=(\d+)/.exec(html);
  return match ? match[1] : null;
}

// Removes the files of builds no stored page needs any more.
async function prune(cache, keep) {
  for (const request of await cache.keys()) {
    const build = new URL(request.url).searchParams.get('v');
    if (build && !keep.includes(build)) {
      await cache.delete(request);
    }
  }
}
