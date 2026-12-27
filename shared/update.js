// Moves the open page to a new version of the app. The service worker (sw.js)
// fetches it; this script, imported by each app's boot.js, decides when to
// reload: at once while nobody has touched the page yet, otherwise a note
// offers it, so nothing being typed gets lost.

const mine = new URL(import.meta.url).searchParams.get('v');
const RELOADED = `updated:${new URL('./', import.meta.url).pathname}`;
// An invitation or access link is in the address only until the app has read it: no reload by itself then.
const openedByLink = location.hash.length > 1;
let touched = false;
let lastCheck = 0;
// A page that stays in front, e.g. on a second screen, asks this often.
const CHECK_EVERY = 30 * 60_000;

/** For boot.js, once the service worker is registered. */
export function watchForUpdates() {
  if (!mine) {
    return; // not built with version numbers
  }
  for (const type of ['pointerdown', 'keydown']) {
    addEventListener(type, () => (touched = true), { capture: true, once: true });
  }
  const worker = navigator.serviceWorker;
  worker.addEventListener('message', ({ data, ports }) => {
    if (data?.type === 'who') {
      ports[0]?.postMessage('current'); // this page looks after itself
    } else if (data?.type === 'version' && data.build && data.build !== mine) {
      update();
    }
  });
  worker.startMessages();
  check();
  // An app on the home screen stays open for days: look again when it comes back.
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible' && Date.now() - lastCheck > 60_000) {
      check();
    }
  });
  setInterval(() => {
    if (document.visibilityState === 'visible') {
      check();
    }
  }, CHECK_EVERY);
}

async function check() {
  lastCheck = Date.now();
  const registration = await navigator.serviceWorker.ready;
  registration.active?.postMessage({ type: 'check' });
}

function update() {
  // Not twice in a row, should the server still answer with different versions for a moment.
  const justReloaded = Date.now() - Number(sessionStorage.getItem(RELOADED)) < 60_000;
  if (!touched && !openedByLink && !hasUnsavedWork() && !justReloaded) {
    sessionStorage.setItem(RELOADED, String(Date.now()));
    location.reload();
  } else {
    offer();
  }
}

/** Asks the app the way the browser does before leaving a page. */
function hasUnsavedWork() {
  return !dispatchEvent(new Event('beforeunload', { cancelable: true }));
}

// The app sets the language of the page (spaces_web::language).
const say = (german, english) => (document.documentElement.lang === 'en' ? english : german);

function offer() {
  if (document.querySelector('.update-note')) {
    return;
  }
  const note = document.createElement('div');
  note.className = 'update-note';
  note.setAttribute('role', 'status');
  const text = document.createElement('span');
  text.textContent = say('Neue Version verfügbar', 'New version available');
  const button = document.createElement('button');
  button.type = 'button';
  button.textContent = say('Neu laden', 'Reload');
  button.addEventListener('click', () => {
    if (hasUnsavedWork()) {
      text.textContent = say('Noch nicht alles gespeichert. Versuche es gleich nochmals.', 'Not everything is saved yet. Try again in a moment.');
    } else {
      location.reload();
    }
  });
  note.append(text, button);
  document.body.append(note);
}
