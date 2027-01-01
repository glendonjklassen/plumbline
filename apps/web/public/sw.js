const CACHE = "plumbline-v1";

self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) =>
  e.waitUntil(
    (async () => {
      for (const key of await caches.keys()) if (key !== CACHE) await caches.delete(key);
      await self.clients.claim();
    })(),
  ),
);

const shellKey = () => new URL("./index.html", location.href).href;

const unredirected = (res) =>
  res && res.redirected
    ? new Response(res.body, { status: res.status, statusText: res.statusText, headers: res.headers })
    : res;

function mayCache(req, url) {
  if (req.cache === "no-store" || req.cache === "no-cache") return false;
  const shellPaths = [new URL("./index.html", location.href).pathname, new URL("./", location.href).pathname];
  if (shellPaths.includes(url.pathname)) return false;
  return true;
}

self.addEventListener("fetch", (event) => {
  const req = event.request;
  if (req.method !== "GET") return;
  const url = new URL(req.url);
  if (url.origin !== location.origin) return;

  if (url.pathname.includes("/pack/") || url.pathname.includes("/__depot/")) return;
  if (url.pathname.endsWith("plumbline_ffi.wasm")) return;
  if (url.pathname.endsWith("plumbline-site.tar.gz")) return;

  const immutable = url.pathname.includes("/assets/") || url.pathname.includes("/fonts/");

  const MATCH = { ignoreVary: true };

  if (immutable) {
    event.respondWith(
      caches.open(CACHE).then(async (cache) => {
        const hit = await cache.match(req, MATCH);
        if (hit) return hit;
        try {
          const res = await fetch(req);
          if (res.ok) {
            const copy = res.clone();
            cache.put(req, copy);
          }
          return res;
        } catch {
          return Response.error();
        }
      }),
    );
  } else {
    event.respondWith(
      (async () => {
        try {
          const res = await Promise.race([
            fetch(req),
            new Promise((_, reject) => setTimeout(() => reject(new Error("sw-timeout")), 3500)),
          ]);
          if (res.ok && mayCache(req, url)) {
            const copy = res.clone();
            caches.open(CACHE).then((cache) => cache.put(req, copy));
          }
          return res;
        } catch {
          const hit = await caches.match(req, MATCH);
          if (hit) return unredirected(hit);
          if (req.mode !== "navigate") return Response.error();
          return (
            unredirected(await caches.match(shellKey(), MATCH)) ??
            unredirected(await caches.match(new URL("./", location.href).href, MATCH)) ??
            Response.error()
          );
        }
      })(),
    );
  }
});
