# Omap Disk Analyzer site Worker

Cloudflare Worker for `omap.selimabdulsalam.com`, the Omap Disk Analyzer (OmapDisk) site: serves the static site, proxies checkout calls to `apex-contact`, counts aggregate visits/downloads, and exposes the private stats endpoint for the Oasis studio dashboard.

## Analytics

- **D1:** `omap-analytics` (binding `STATS_DB`). Schema: `migrations/0001_analytics.sql`.
- **Secrets:** `STATS_TOKEN` (bearer token for the stats endpoint) and `STATS_HASH_SECRET` (HMAC key for temporary daily visitor hashes). Set with `wrangler secret put ... --profile personal`; never commit them.
- **What is counted:** HTML page views (`/`, `/download`, `/blog`, `/blog/*`, `/privacy`, `/terms`) and official binary downloads (`Omap-1.0.0*.{dmg,zip,msi}`). Static assets, API routes, HEAD requests, known bots/prefetch, and resumed partial downloads are skipped.
- **Unique visits:** daily HMAC of IP + user agent + day, truncated and stored only in `daily_uniques`; `daily_unique_counts` keeps the daily totals. Rotating `STATS_HASH_SECRET` resets the day's dedupe key.
- **Retention:** page view/download rollups are aggregate and kept. Temporary visitor hashes are scoped to the current UTC day; earlier days are deleted whenever a page view is counted (or by the scheduled handler when a cron trigger is configured), so only today's hashes remain after cleanup. No raw IP addresses, cookies, or personal data are stored.
- **Source:** only `utm_source` or the referrer hostname (truncated); same-site navigation is `internal`.

## Stats endpoint

`GET https://omap.selimabdulsalam.com/api/stats/omap?window=7d` with `Authorization: Bearer <STATS_TOKEN>`. `window` accepts `1d`, `7d`, `30d`, or `all`. Unauthorized requests return 401.

The Worker runs before HTML routes, official downloads, and `/api/*` only; CSS, JS, fonts and images stay asset-first to keep Worker request usage low.

The site opens one combined post-download dialog for official downloads: OS-specific install and Gatekeeper/SmartScreen steps plus the existing optional support prompt. `site/public/site.js` handles the dialog; `site/public/index.html` and the generated download/guide pages carry the markup.

Response contains `visits` (pageviews, uniqueVisitors, byDay, topRoutes, topSources, byPlatform), `downloads` (total, byDay, byFile, byFormat, byPlatform, bySource) and `health` (status, lastEventDay, lastReportAt). `uniqueVisitors` is the sum of daily unique visits in the window.

The Oasis studio dashboard (`recluse-sage/studio`) reads it server-side through `/api/admin/omap-metrics?window=...`; its `OMAP_STATS_TOKEN` secret must match `STATS_TOKEN`.

## Search indexing

The static file `public/33ffebd4017a8952b6e8631f61d5119b.txt` is the public IndexNow key for `omap.selimabdulsalam.com`. Keep it live at `https://omap.selimabdulsalam.com/33ffebd4017a8952b6e8631f61d5119b.txt` when notifying Bing and other IndexNow engines about changed URLs.

## Commands

From `site/`:

```sh
wrangler d1 migrations apply omap-analytics --remote --profile personal
wrangler secret put STATS_TOKEN --profile personal
wrangler secret put STATS_HASH_SECRET --profile personal
wrangler deploy --profile personal
```

`wrangler dev` needs macOS 13.5+ for local workerd; on older macOS use the production endpoint or a Linux DevContainer. The Worker is plain JavaScript and needs no build step.
