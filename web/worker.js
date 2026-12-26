// The build fills in a content version and the complete launch set.
const prefix = 'wirebond-lab:' + self.registration.scope + ':';
const current = prefix + VERSION;
const root = self.registration.scope;
const assets = FILES.map(name => new URL(name, root).href);

self.addEventListener('install', event => {
  event.waitUntil(caches.open(current).then(cache =>
    cache.addAll(assets.map(url => new Request(url, {cache: 'reload'})))
  ));
});
self.addEventListener('activate', event => {
  event.waitUntil((async () => {
    for (const name of await caches.keys()) {
      if (name.startsWith(prefix) && name !== current) await caches.delete(name);
    }
    await self.clients.claim();
  })());
});
self.addEventListener('fetch', event => {
  if (event.request.method !== 'GET') return;
  const url = new URL(event.request.url);
  url.search = '';
  const key = url.href === root ? root + 'index.html' : url.href;
  if (!assets.includes(key)) return;
  event.respondWith((async () => {
    const cache = await caches.open(current);
    return (await cache.match(key)) || fetch(event.request);
  })());
});
