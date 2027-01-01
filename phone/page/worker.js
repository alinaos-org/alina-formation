// Shows alerts, and opens the run they are about. It keeps no copy of any
// page or run.
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));

self.addEventListener("push", (e) => {
  let m = {};
  try {
    m = e.data.json();
  } catch {
    // An alert without words still says that something happened.
  }
  e.waitUntil(
    self.registration.showNotification(m.title || "Formation", {
      body: m.body || "Something changed.",
      tag: m.tag || "formation",
      renotify: true,
      icon: "/icon-180.png",
      data: { open: m.open || "/" },
    }),
  );
});

self.addEventListener("notificationclick", (e) => {
  e.notification.close();
  const to = new URL(e.notification.data?.open || "/", self.location.origin);
  if (to.origin !== self.location.origin) return;
  e.waitUntil(
    (async () => {
      const open = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
      for (const page of open) {
        try {
          await page.focus();
          page.postMessage({ open: to.hash });
          return;
        } catch {
          // Try the next one, or open a new one.
        }
      }
      await self.clients.openWindow(to.href);
    })(),
  );
});
