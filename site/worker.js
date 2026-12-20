// Omap site Worker.
// - Serves static assets.
// - Proxies Berry Blast checkout calls to the existing apex-contact Worker.
// - Counts aggregate, cookieless page views and official downloads in D1.
// - Exposes a bearer-protected stats endpoint for the Oasis studio dashboard.
//
// Privacy: no cookies, client scripts, raw IP storage, or full referrer URLs.
// Unique visits use a salted daily hash of IP + UA that is never kept over 48h.

const UPSTREAM = "https://apex-contact.oasishub.workers.dev";
const STATS_PATH = "/api/stats/omap";
const WINDOW_DAYS = { "1d": 1, "7d": 7, "30d": 30, all: null };
const VALID_WINDOWS = ["1d", "7d", "30d", "all"];

const DOWNLOADS = new Map([
  ["/Omap-1.0.0.dmg", { format: "dmg", platform: "macos", arch: "universal" }],
  ["/Omap-1.0.0-universal.zip", { format: "zip", platform: "macos", arch: "universal" }],
  ["/Omap-1.0.0-windows-x64.msi", { format: "msi", platform: "windows", arch: "x64" }],
  ["/Omap-1.0.0-windows-x64.zip", { format: "zip", platform: "windows", arch: "x64" }],
  ["/Omap-1.0.0-windows-arm64.msi", { format: "msi", platform: "windows", arch: "arm64" }],
  ["/Omap-1.0.0-windows-arm64.zip", { format: "zip", platform: "windows", arch: "arm64" }],
]);

const BOT_PATTERN = new RegExp(
  [
    "bot\\b",
    "crawler",
    "spider",
    "crawling",
    "slurp",
    "bingpreview",
    "facebookexternalhit",
    "embedly",
    "quora link preview",
    "pinterest",
    "vkshare",
    "w3c_validator",
    "headlesschrome",
    "phantomjs",
    "playwright",
    "puppeteer",
    "lighthouse",
    "pagespeed",
    "curl\\/",
    "wget\\/",
    "python-requests",
    "python-urllib",
    "httpx",
    "go-http-client",
    "okhttp",
    "node-fetch",
    "undici",
    "axios\\/",
    "libwww",
    "httpclient",
    "ahrefs",
    "semrush",
    "mj12",
    "dotbot",
    "petalbot",
    "bytespider",
    "gptbot",
    "claudebot",
    "ccbot",
    "amazonbot",
    "applebot",
    "yandex",
    "uptime",
    "pingdom",
    "statuscake",
    "betteruptime",
  ].join("|"),
  "i",
);

function json(status, payload, headers = {}) {
  return new Response(JSON.stringify(payload), {
    status,
    headers: {
      "content-type": "application/json; charset=utf-8",
      "cache-control": "no-store",
      ...headers,
    },
  });
}

function utf8(value) {
  return new TextEncoder().encode(String(value));
}

function constantTimeEqual(a, b) {
  if (typeof a !== "string" || typeof b !== "string") return false;
  const left = utf8(a);
  const right = utf8(b);
  let diff = left.length ^ right.length;
  const size = Math.max(left.length, right.length);
  for (let i = 0; i < size; i += 1) {
    diff |= (left[i] || 0) ^ (right[i] || 0);
  }
  return diff === 0;
}

function normalizedRoute(pathname) {
  let p = pathname.replace(/\/+$/, "");
  if (p === "") p = "/";
  if (p === "/index.html") return "/";
  if (p === "/download.html") return "/download";
  if (p === "/blog.html") return "/blog";
  if (p === "/privacy.html") return "/privacy";
  if (p === "/terms.html") return "/terms";
  if (p.startsWith("/blog/")) {
    const slug = p.slice("/blog/".length).replace(/\.html$/i, "");
    return /^[a-z0-9-]+$/i.test(slug) ? `/blog/${slug}` : null;
  }
  if (["/", "/download", "/blog", "/privacy", "/terms"].includes(p)) return p;
  return null;
}

function cleanSource(value) {
  return String(value || "")
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9._-]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 48);
}

function sourceFor(request, url) {
  const utm = cleanSource(url.searchParams.get("utm_source"));
  if (utm) return utm;
  const referer = request.headers.get("referer");
  if (!referer) return "direct";
  try {
    const host = new URL(referer).hostname.toLowerCase().replace(/^www\./, "");
    if (!host) return "direct";
    const home = url.hostname.toLowerCase().replace(/^www\./, "");
    if (host === home) return "internal";
    return cleanSource(host) || "referral";
  } catch {
    return "direct";
  }
}

function platformForUA(ua) {
  if (/iphone|ipad|ipod/i.test(ua)) return "ios";
  if (/android/i.test(ua)) return "android";
  if (/windows/i.test(ua)) return "windows";
  if (/macintosh|mac os x/i.test(ua)) return "macos";
  if (/linux/i.test(ua)) return "linux";
  return "other";
}

function isAutomated(request) {
  const ua = request.headers.get("user-agent") || "";
  if (!ua || BOT_PATTERN.test(ua)) return true;
  const purpose = [
    request.headers.get("purpose") || "",
    request.headers.get("sec-purpose") || "",
    request.headers.get("x-moz") || "",
  ]
    .join(" ")
    .toLowerCase();
  if (purpose.includes("prefetch") || purpose.includes("prerender")) return true;
  const cf = request.cf;
  if (cf) {
    if (cf.verifiedBot === true) return true;
    const bm = cf.botManagement;
    if (bm && (bm.verifiedBot === true || (typeof bm.score === "number" && bm.score <= 1))) {
      return true;
    }
  }
  return false;
}

async function visitorToken(request, day, env) {
  if (!env.STATS_HASH_SECRET) return null;
  const ip = request.headers.get("cf-connecting-ip");
  if (!ip) return null;
  const key = await crypto.subtle.importKey(
    "raw",
    utf8(env.STATS_HASH_SECRET),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"],
  );
  const ua = request.headers.get("user-agent") || "";
  const signature = await crypto.subtle.sign("HMAC", key, utf8(`${day}\n${ip}\n${ua}`));
  const bytes = new Uint8Array(signature).slice(0, 16);
  let binary = "";
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
}

async function observe(request, url, response, env) {
  if (!env.STATS_DB || request.method !== "GET" || isAutomated(request)) return;
  const day = new Date().toISOString().slice(0, 10);
  const source = sourceFor(request, url);

  const download = DOWNLOADS.get(url.pathname);
  if (download) {
    if (response.status !== 200 && response.status !== 206) return;
    const range = (request.headers.get("range") || "").trim().toLowerCase();
    if (range && !range.startsWith("bytes=0-")) return;
    try {
      await env.STATS_DB.prepare(
        `INSERT INTO daily_downloads (day, file, format, platform, arch, source, count)
         VALUES (?, ?, ?, ?, ?, ?, 1)
         ON CONFLICT(day, file, format, platform, arch, source)
         DO UPDATE SET count = count + 1`,
      )
        .bind(day, url.pathname.slice(1), download.format, download.platform, download.arch, source)
        .run();
    } catch (error) {
      console.error("omap_analytics_download_write_failed", error);
    }
    return;
  }

  const route = normalizedRoute(url.pathname);
  if (!route || (response.status !== 200 && response.status !== 304)) return;
  const platform = platformForUA(request.headers.get("user-agent") || "");
  const statements = [
    env.STATS_DB.prepare(
      `INSERT INTO daily_pageviews (day, route, source, platform, count)
       VALUES (?, ?, ?, ?, 1)
       ON CONFLICT(day, route, source, platform)
       DO UPDATE SET count = count + 1`,
    ).bind(day, route, source, platform),
  ];
  let visitor = null;
  try {
    visitor = await visitorToken(request, day, env);
  } catch (error) {
    console.error("omap_analytics_visitor_hash_failed", error);
  }
  let visitorIndex = -1;
  if (visitor) {
    statements.push(
      env.STATS_DB.prepare("INSERT OR IGNORE INTO daily_uniques (day, visitor) VALUES (?, ?)").bind(
        day,
        visitor,
      ),
    );
    visitorIndex = statements.length - 1;
  }
  // Prune temporary visitor hashes with each page-view write. Deleting whole
  // past days (day <= date 48h ago) guarantees no hash lives longer than 48h.
  // Daily unique counts are kept forever.
  const cutoff = new Date(Date.now() - 2 * 24 * 60 * 60 * 1000).toISOString().slice(0, 10);
  statements.push(env.STATS_DB.prepare("DELETE FROM daily_uniques WHERE day <= ?").bind(cutoff));
  try {
    const results = await env.STATS_DB.batch(statements);
    if (visitorIndex >= 0 && results[visitorIndex]?.meta?.changes === 1) {
      await env.STATS_DB.prepare(
        `INSERT INTO daily_unique_counts (day, uniques) VALUES (?, 1)
         ON CONFLICT(day) DO UPDATE SET uniques = uniques + 1`,
      )
        .bind(day)
        .run();
    }
  } catch (error) {
    console.error("omap_analytics_pageview_write_failed", error);
  }
}

function dayRange(days) {
  const today = new Date();
  today.setUTCHours(0, 0, 0, 0);
  const dates = [];
  for (let i = days - 1; i >= 0; i -= 1) {
    const d = new Date(today);
    d.setUTCDate(today.getUTCDate() - i);
    dates.push(d.toISOString().slice(0, 10));
  }
  return dates;
}

function num(value) {
  const n = Number(value);
  return Number.isFinite(n) ? n : 0;
}

async function handleStats(request, env) {
  if (request.method !== "GET") {
    return json(405, { ok: false, error: "Method not allowed." }, { allow: "GET" });
  }
  const token = env.STATS_TOKEN;
  if (!token) {
    return json(503, { ok: false, error: "Stats endpoint is not configured." });
  }
  const authorization = request.headers.get("authorization") || "";
  if (!constantTimeEqual(authorization, `Bearer ${token}`)) {
    return json(401, { ok: false, error: "Unauthorized." });
  }
  if (!env.STATS_DB) {
    return json(503, { ok: false, error: "Stats database is not configured." });
  }

  const url = new URL(request.url);
  const windowKey = url.searchParams.get("window") || "7d";
  if (!VALID_WINDOWS.includes(windowKey)) {
    return json(400, { ok: false, error: "window must be 1d, 7d, 30d, or all." });
  }
  const allTime = windowKey === "all";
  const days = allTime ? null : WINDOW_DAYS[windowKey];
  const today = new Date().toISOString().slice(0, 10);
  let dates = allTime ? [] : dayRange(days);
  const fixedStart = allTime ? null : dates[0];
  const where = allTime ? "1=1" : "day >= ?";
  const q = (sql) => {
    const statement = env.STATS_DB.prepare(sql);
    return allTime ? statement : statement.bind(fixedStart);
  };
  let results;
  try {
    results = await env.STATS_DB.batch([
      q(`SELECT COALESCE(SUM(count), 0) AS n FROM daily_pageviews WHERE ${where}`),
      q(`SELECT day, uniques AS n FROM daily_unique_counts WHERE ${where} ORDER BY day`),
      q(`SELECT day, SUM(count) AS n FROM daily_pageviews WHERE ${where} GROUP BY day ORDER BY day`),
      q(
        `SELECT route, SUM(count) AS n FROM daily_pageviews WHERE ${where}
         GROUP BY route ORDER BY n DESC, route LIMIT 10`,
      ),
      q(
        `SELECT source, SUM(count) AS n FROM daily_pageviews WHERE ${where}
         GROUP BY source ORDER BY n DESC, source LIMIT 10`,
      ),
      q(
        `SELECT platform, SUM(count) AS n FROM daily_pageviews WHERE ${where}
         GROUP BY platform ORDER BY n DESC, platform`,
      ),
      q(`SELECT COALESCE(SUM(count), 0) AS n FROM daily_downloads WHERE ${where}`),
      q(`SELECT day, SUM(count) AS n FROM daily_downloads WHERE ${where} GROUP BY day ORDER BY day`),
      q(
        `SELECT file, format, platform, arch, SUM(count) AS n FROM daily_downloads
         WHERE ${where} GROUP BY file, format, platform, arch ORDER BY n DESC, file`,
      ),
      q(
        `SELECT format, SUM(count) AS n FROM daily_downloads
         WHERE ${where} GROUP BY format ORDER BY n DESC, format`,
      ),
      q(
        `SELECT platform, SUM(count) AS n FROM daily_downloads
         WHERE ${where} GROUP BY platform ORDER BY n DESC, platform`,
      ),
      q(
        `SELECT source, SUM(count) AS n FROM daily_downloads
         WHERE ${where} GROUP BY source ORDER BY n DESC, source LIMIT 10`,
      ),
    ]);
  } catch (error) {
    console.error("omap_analytics_stats_query_failed", error);
    return json(503, { ok: false, error: "Stats are temporarily unavailable." });
  }

  const rows = (index) => (Array.isArray(results[index]?.results) ? results[index].results : []);
  if (allTime) {
    const daySet = new Set();
    for (const index of [1, 2, 7]) {
      for (const row of rows(index)) {
        if (typeof row.day === "string" && row.day) daySet.add(row.day);
      }
    }
    dates = Array.from(daySet).sort();
  }
  const rangeFrom = allTime ? dates[0] ?? today : fixedStart;
  const byDay = new Map(
    dates.map((date) => [date, { date, pageviews: 0, uniqueVisitors: 0, downloads: 0 }]),
  );
  for (const row of rows(1)) {
    const bucket = byDay.get(row.day);
    if (bucket) bucket.uniqueVisitors = num(row.n);
  }
  for (const row of rows(2)) {
    const bucket = byDay.get(row.day);
    if (bucket) bucket.pageviews = num(row.n);
  }
  for (const row of rows(7)) {
    const bucket = byDay.get(row.day);
    if (bucket) bucket.downloads = num(row.n);
  }
  const series = dates.map((date) => byDay.get(date));
  const pageviews = num(rows(0)[0]?.n);
  const uniqueVisitors = series.reduce((sum, item) => sum + item.uniqueVisitors, 0);
  const downloads = num(rows(6)[0]?.n);
  let lastEventDay = null;
  for (let i = series.length - 1; i >= 0; i -= 1) {
    const item = series[i];
    if (item.pageviews > 0 || item.uniqueVisitors > 0 || item.downloads > 0) {
      lastEventDay = item.date;
      break;
    }
  }

  return json(200, {
    ok: true,
    property: "omap",
    generatedAt: new Date().toISOString(),
    window: windowKey,
    days: allTime ? null : days,
    range: { from: rangeFrom, to: today },
    visits: {
      pageviews,
      uniqueVisitors,
      uniqueMethod: "daily-salted-hash",
      byDay: series,
      topRoutes: rows(3).map((row) => ({ route: row.route, pageviews: num(row.n) })),
      topSources: rows(4).map((row) => ({ source: row.source, pageviews: num(row.n) })),
      byPlatform: rows(5).map((row) => ({ platform: row.platform, pageviews: num(row.n) })),
    },
    downloads: {
      total: downloads,
      byDay: series.map((item) => ({ date: item.date, downloads: item.downloads })),
      byFile: rows(8).map((row) => ({
        file: row.file,
        format: row.format,
        platform: row.platform,
        arch: row.arch,
        downloads: num(row.n),
      })),
      byFormat: rows(9).map((row) => ({ format: row.format, downloads: num(row.n) })),
      byPlatform: rows(10).map((row) => ({ platform: row.platform, downloads: num(row.n) })),
      bySource: rows(11).map((row) => ({ source: row.source, downloads: num(row.n) })),
    },
    health: {
      status: "up",
      lastEventDay,
      lastReportAt: new Date().toISOString(),
    },
  });
}

async function purgeTemporaryVisitorHashes(env) {
  if (!env.STATS_DB) return;
  const cutoff = new Date(Date.now() - 2 * 24 * 60 * 60 * 1000).toISOString().slice(0, 10);
  try {
    await env.STATS_DB.prepare("DELETE FROM daily_uniques WHERE day <= ?").bind(cutoff).run();
  } catch (error) {
    console.error("omap_analytics_purge_failed", error);
  }
}

export default {
  async fetch(request, env, ctx) {
    const url = new URL(request.url);
    const pathname = url.pathname;

    if (pathname === STATS_PATH) {
      return handleStats(request, env);
    }

    if (pathname.startsWith("/api/")) {
      if (!pathname.startsWith("/api/coffee/")) {
        return json(404, { ok: false, error: "Not found." });
      }
      if (request.method === "OPTIONS") {
        return new Response(null, { status: 204, headers: { allow: "GET, POST, OPTIONS" } });
      }

      const init = { method: request.method, headers: {} };
      const contentType = request.headers.get("content-type");
      if (contentType) init.headers["content-type"] = contentType;
      if (request.method !== "GET" && request.method !== "HEAD") {
        init.body = await request.text();
      }

      let upstream;
      try {
        upstream = await fetch(UPSTREAM + pathname + url.search, init);
      } catch {
        return json(502, { ok: false, error: "Checkout could not start. Please try again." });
      }

      const headers = new Headers();
      headers.set("content-type", upstream.headers.get("content-type") || "application/json; charset=utf-8");
      headers.set("cache-control", "no-store");
      return new Response(await upstream.text(), { status: upstream.status, headers });
    }

    const response = await env.ASSETS.fetch(request);
    if (response.status !== 404 && response.status !== 500) {
      ctx.waitUntil(
        observe(request, url, response, env).catch((error) => {
          console.error("omap_analytics_observe_failed", error);
        }),
      );
    }
    return response;
  },

  async scheduled(_event, env, ctx) {
    ctx.waitUntil(purgeTemporaryVisitorHashes(env));
  },
};
