// Service worker: keeps the app's own files on the device, so the app also
// starts without a connection. The data (GitHub API) is not touched here: the
// app keeps its own encrypted copy of each space (crate spaces-web).
//
// The home screen's worker is at the root of the site, above the other apps: it
// leaves everything in their folders alone (see `isOwn`).
//
// Every request for the page gets the stored page at once, and a new version
// is fetched in the background. Once it is complete, the open page hears about
// it and reloads itself or offers to (update.js).
// The files of a build carry ?v=<build>, so an old page never meets new files.
// Only the files of the stored page and of the one before are kept.

const scope = new URL(self.registration.scope);
const pageUrl = scope.href;
// All apps share one site and so one cache storage: each keeps its own cache.
const CACHE = `app-files:${scope.pathname}`;

// The icons shown in the pages: /budget/icon-192.png, /icons/budget.png.
const ICON = /^\/(?:icons\/[\w-]+|[\w-]+\/icon-\d+)\.png$/;

// Whether an address belongs to this app: directly in its folder. What is in a
// folder below it is another app, or the published logins (/app-data/).
function isOwn(url) {
  return url.origin === scope.origin && /^[^/]*$/.test(url.pathname.slice(scope.pathname.length)) &&
    url.pathname.startsWith(scope.pathname);
}

let installStarted = 0;

// At once on the first visit: the page and the files of its build.
self.addEventListener('install', (event) => {
  installStarted = Date.now();
  self.skipWaiting();
  event.waitUntil(refresh().catch(() => {}));
});
self.addEventListener('activate', (event) => {
  event.waitUntil(self.clients.claim());
  // Not part of waitUntil: the reloaded page has to wait for the activation.
  replaceOldPages().catch(() => {});
});

// The page asks whether there is a new version.
self.addEventListener('message', (event) => {
  if (event.data?.type === 'check') {
    event.waitUntil(
      refresh().then(
        (build) => event.source?.postMessage({ type: 'version', build }),
        () => {}, // no connection
      ),
    );
  }
});

// Pages from before update.js do not ask. The browser installs this worker
// right after such a page was opened, so it is reloaded here, but only within
// the first seconds: later someone may be typing. An address with # may be an
// invitation the app has already read, so that page is left alone.
async function replaceOldPages() {
  for (const client of await self.clients.matchAll({ type: 'window' })) {
    const old = isOwn(new URL(client.url)) && !client.url.includes('#') && !(await looksAfterItself(client));
    if (old && Date.now() - installStarted < 10_000) {
      client.navigate(client.url).catch(() => {});
    }
  }
}

function looksAfterItself(client) {
  return new Promise((resolve) => {
    const { port1, port2 } = new MessageChannel();
    port1.onmessage = () => resolve(true);
    setTimeout(() => resolve(false), 1500);
    client.postMessage({ type: 'who' }, [port2]);
  });
}

self.addEventListener('fetch', (event) => {
  const request = event.request;
  const url = new URL(request.url);
  if (request.method === 'GET' && url.origin === scope.origin && ICON.test(url.pathname)) {
    event.respondWith(icon(event, request)); // also those of the other apps, for the menu
    return;
  }
  if (request.method !== 'GET' || !isOwn(url)) {
    return; // GitHub and everything outside the app: straight to the network
  }
  if (request.mode === 'navigate') {
    // Another address, like /budget without the slash at its end, is not this page.
    if (url.pathname === scope.pathname || url.pathname === `${scope.pathname}index.html`) {
      event.respondWith(page(event));
    }
  } else if (url.searchParams.has('v')) {
    event.respondWith(file(event, request));
  } else {
    event.respondWith(other(event, request));
  }
});

let running = null;

// Fetches the current version, once at a time; resolves to its build number.
function refresh() {
  running ??= storeBuild().finally(() => (running = null));
  return running;
}

// All files first, the page last: a stored page always has its files.
async function storeBuild() {
  const cache = await caches.open(CACHE);
  const response = await fetch(pageUrl, { cache: 'no-cache' });
  if (!response.ok) {
    throw new Error(`page: ${response.status}`);
  }
  const html = await response.clone().text();
  // The page names the stylesheet and boot.js, boot.js the loader, the loader the WebAssembly.
  const add = async (text, base, pattern) => {
    for (const match of text.matchAll(pattern)) {
      const url = new URL(match[1], base).href;
      let file = await cache.match(url);
      if (!file) {
        file = await fetch(url);
        if (!file.ok) {
          throw new Error(`${url}: ${file.status}`);
        }
        await cache.put(url, file.clone());
      }
      if (!new URL(url).pathname.endsWith('.wasm')) {
        await add(await file.text(), url, /['"](\.?\/?[\w.-]+\?v=\d+)['"]/g);
      }
    }
  };
  await add(html, pageUrl, /(?:href|src)="(\.\/[\w.-]+\?v=\d+)"/g);
  await storeIcons(cache, html);
  const stored = await cache.match(pageUrl);
  const previous = stored ? buildOf(await stored.text()) : null;
  await cache.put(pageUrl, response);
  await prune(cache, [buildOf(html), previous]);
  return buildOf(html);
}

// The icons the page names in advance (rel="preload"), as far as they are not stored yet.
// Without them the app still works, so a missing one stops nothing.
async function storeIcons(cache, html) {
  for (const [, path] of html.matchAll(/rel="preload" as="image" href="([^"]+)"/g)) {
    const url = new URL(path, pageUrl).href;
    if (!(await cache.match(url))) {
      await cache.add(url).catch(() => {});
    }
  }
}

// The page: the stored one right away, a new version fetched in the background.
async function page(event) {
  const cache = await caches.open(CACHE);
  const stored = await cache.match(pageUrl);
  event.waitUntil(refresh().catch(() => {}));
  return stored ?? fetch(pageUrl, { cache: 'no-cache' });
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

// Icons: the stored one right away, so they do not appear late; a new one shows the next time.
async function icon(event, request) {
  const cache = await caches.open(CACHE);
  const stored = await cache.match(request);
  const newest = fetch(request).then(async (response) => {
    if (response.ok) {
      await cache.put(request, response.clone());
    }
    return response;
  });
  if (!stored) {
    return newest;
  }
  event.waitUntil(newest.catch(() => {}));
  return stored;
}

// Manifest and the like: from the network, the stored copy without a connection.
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
