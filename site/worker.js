// Omap landing page Worker: serves static assets and proxies the Berry Blast
// checkout calls to the existing apex-contact Worker on the same Cloudflare
// account (personal profile). Paystack keys stay in Cloudflare secrets on
// apex-contact; nothing secret lives in this repo.

const UPSTREAM = "https://apex-contact.oasishub.workers.dev";

function json(status, payload) {
  return new Response(JSON.stringify(payload), {
    status,
    headers: {
      "content-type": "application/json; charset=utf-8",
      "cache-control": "no-store",
    },
  });
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);

    if (!url.pathname.startsWith("/api/")) {
      return env.ASSETS.fetch(request);
    }
    if (!url.pathname.startsWith("/api/coffee/")) {
      return json(404, { ok: false, error: "Not found." });
    }
    if (request.method === "OPTIONS") {
      return new Response(null, { status: 204, headers: { allow: "GET, POST, OPTIONS" } });
    }

    const init = { method: request.method, headers: {} };
    const contentType = request.headers.get("content-type");
    if (contentType) {
      init.headers["content-type"] = contentType;
    }
    if (request.method !== "GET" && request.method !== "HEAD") {
      init.body = await request.text();
    }

    let upstream;
    try {
      upstream = await fetch(UPSTREAM + url.pathname + url.search, init);
    } catch {
      return json(502, { ok: false, error: "Checkout could not start. Please try again." });
    }

    const headers = new Headers();
    headers.set("content-type", upstream.headers.get("content-type") || "application/json; charset=utf-8");
    headers.set("cache-control", "no-store");
    return new Response(await upstream.text(), { status: upstream.status, headers });
  },
};
