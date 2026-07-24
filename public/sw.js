const CACHE_NAME = 'spectrum-v1';
const ASSETS = ['/', '/index.html', '/spectrum-analyzer.js', '/spectrum-analyzer_bg.wasm', '/manifest.json'];

self.addEventListener('install', (e) => {
  e.waitUntil(caches.open(CACHE_NAME).then((cache) => cache.addAll(ASSETS)));
});

self.addEventListener('fetch', (e) => {
  e.respondWith(caches.match(e.request).then((res) => res || fetch(e.request)));
});
