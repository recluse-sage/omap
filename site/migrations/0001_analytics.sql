-- Omap aggregate, cookieless analytics. No raw IPs or personal data are stored.
-- Daily rollups stay indefinitely; temporary daily visitor hashes are purged.

CREATE TABLE IF NOT EXISTS daily_pageviews (
  day TEXT NOT NULL,
  route TEXT NOT NULL,
  source TEXT NOT NULL,
  platform TEXT NOT NULL,
  count INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (day, route, source, platform)
);

CREATE TABLE IF NOT EXISTS daily_downloads (
  day TEXT NOT NULL,
  file TEXT NOT NULL,
  format TEXT NOT NULL,
  platform TEXT NOT NULL,
  arch TEXT NOT NULL,
  source TEXT NOT NULL,
  count INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (day, file, format, platform, arch, source)
);

CREATE TABLE IF NOT EXISTS daily_uniques (
  day TEXT NOT NULL,
  visitor TEXT NOT NULL,
  PRIMARY KEY (day, visitor)
);

CREATE TABLE IF NOT EXISTS daily_unique_counts (
  day TEXT PRIMARY KEY,
  uniques INTEGER NOT NULL DEFAULT 0
);
