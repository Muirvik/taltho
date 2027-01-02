// Smidvi's service worker shows phone notifications and opens the right chat.
// It keeps no cache and no messages: everything is read from Smidvi when the app opens.
self.addEventListener('install', (event) => {
  event.waitUntil(self.skipWaiting());
});

self.addEventListener('activate', (event) => {
  event.waitUntil(self.clients.claim());
});

self.addEventListener('push', (event) => {
  let data = {};
  try {
    data = event.data ? event.data.json() : {};
  } catch (e) {
    data = { title: 'Smidvi', body: '' };
  }
  const title = typeof data.title === 'string' && data.title ? data.title : 'Smidvi';
  const options = {
    body: typeof data.body === 'string' ? data.body : '',
    icon: '/icon-192.png',
    badge: '/icon-badge.png',
    data: { url: data.chat ? '/chat/' + encodeURIComponent(data.chat) : '/' },
  };
  if (data.tag) options.tag = String(data.tag);
  if (data.lang) options.lang = String(data.lang);
  event.waitUntil(self.registration.showNotification(title, options));
});

self.addEventListener('notificationclick', (event) => {
  event.notification.close();
  const url = (event.notification.data && event.notification.data.url) || '/';
  event.waitUntil((async () => {
    const all = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
    for (const client of all) {
      try {
        const open = new URL(client.url);
        if (open.origin === self.location.origin) {
          await client.focus();
          if (typeof client.navigate === 'function') {
            try { await client.navigate(url); } catch (e) {}
          }
          return;
        }
      } catch (e) {}
    }
    if (self.clients.openWindow) await self.clients.openWindow(url);
  })());
});
