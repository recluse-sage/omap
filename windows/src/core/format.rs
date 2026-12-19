/// Format allocated bytes using decimal units, mirroring the macOS app:
/// 0 bytes; values below 1000 stay in bytes; otherwise 2 decimals below 10,
/// 1 decimal below 100, and no decimals at 100 or above.
pub fn format_size(bytes: u64) -> String {
    if bytes == 0 {
        return "0 bytes".to_string();
    }
    let value = bytes as f64;
    let (scaled, unit) = if value >= 1e9 {
        (value / 1e9, "GB")
    } else if value >= 1e6 {
        (value / 1e6, "MB")
    } else if value >= 1e3 {
        (value / 1e3, "KB")
    } else {
        return format!("{bytes} bytes");
    };
    if scaled >= 100.0 {
        format!("{scaled:.0} {unit}")
    } else if scaled >= 10.0 {
        format!("{scaled:.1} {unit}")
    } else {
        format!("{scaled:.2} {unit}")
    }
}

/// Format an item count with comma thousands separators (1234567 -> "1,234,567").
pub fn format_count(count: u64) -> String {
    let raw = count.to_string();
    let len = raw.len();
    let mut out = String::with_capacity(len + len / 3);
    for (index, ch) in raw.chars().enumerate() {
        if index > 0 && (len - index) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Format a 0..100 percentage with one decimal place (49.8 -> "49.8%").
pub fn format_percent(percent: f64) -> String {
    let value = if percent.is_finite() { percent } else { 0.0 };
    // Normalize -0.0 so it does not render as "-0.0%".
    let value = if value == 0.0 { 0.0 } else { value };
    format!("{value:.1}%")
}

/// Format elapsed milliseconds as a compact duration ("0.1 s", "12.3 s", "1m 05s").
pub fn format_duration_ms(ms: u64) -> String {
    if ms < 60_000 {
        format!("{:.1} s", ms as f64 / 1000.0)
    } else {
        let total_seconds = ms / 1000;
        let minutes = total_seconds / 60;
        let seconds = total_seconds % 60;
        format!("{minutes}m {seconds:02}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_matches_macos_examples() {
        assert_eq!(format_size(0), "0 bytes");
        assert_eq!(format_size(1), "1 bytes");
        assert_eq!(format_size(999), "999 bytes");
        assert_eq!(format_size(1000), "1.00 KB");
        assert_eq!(format_size(1500), "1.50 KB");
        assert_eq!(format_size(9999), "10.00 KB");
        assert_eq!(format_size(10_000), "10.0 KB");
        assert_eq!(format_size(99_949), "99.9 KB");
        assert_eq!(format_size(100_000), "100 KB");
        assert_eq!(format_size(999_999), "1000 KB");
        assert_eq!(format_size(1_000_000), "1.00 MB");
        assert_eq!(format_size(1_500_000), "1.50 MB");
        assert_eq!(format_size(10_000_000), "10.0 MB");
        assert_eq!(format_size(100_000_000), "100 MB");
        assert_eq!(format_size(999_999_999), "1000 MB");
        assert_eq!(format_size(1_000_000_000), "1.00 GB");
        assert_eq!(format_size(1_500_000_000), "1.50 GB");
        assert_eq!(format_size(10_000_000_000), "10.0 GB");
        assert_eq!(format_size(100_000_000_000), "100 GB");
        // The macOS app caps at GB, so larger values keep growing in GB.
        assert_eq!(format_size(1_000_000_000_000), "1000 GB");
    }

    #[test]
    fn size_small_values_stay_in_bytes() {
        assert_eq!(format_size(2), "2 bytes");
        assert_eq!(format_size(512), "512 bytes");
    }

    #[test]
    fn count_groups_thousands() {
        assert_eq!(format_count(0), "0");
        assert_eq!(format_count(7), "7");
        assert_eq!(format_count(999), "999");
        assert_eq!(format_count(1_000), "1,000");
        assert_eq!(format_count(12_345), "12,345");
        assert_eq!(format_count(123_456), "123,456");
        assert_eq!(format_count(1_234_567), "1,234,567");
        assert_eq!(format_count(1_000_000_000), "1,000,000,000");
        assert_eq!(format_count(u64::MAX), "18,446,744,073,709,551,615");
    }

    #[test]
    fn percent_formats_one_decimal() {
        assert_eq!(format_percent(0.0), "0.0%");
        assert_eq!(format_percent(49.8), "49.8%");
        assert_eq!(format_percent(100.0), "100.0%");
        assert_eq!(format_percent(12.34), "12.3%");
    }

    #[test]
    fn percent_handles_non_finite_and_negative_zero() {
        assert_eq!(format_percent(f64::NAN), "0.0%");
        assert_eq!(format_percent(f64::INFINITY), "0.0%");
        assert_eq!(format_percent(f64::NEG_INFINITY), "0.0%");
        assert_eq!(format_percent(-0.0), "0.0%");
    }

    #[test]
    fn duration_below_one_minute_uses_seconds() {
        assert_eq!(format_duration_ms(0), "0.0 s");
        assert_eq!(format_duration_ms(100), "0.1 s");
        assert_eq!(format_duration_ms(1000), "1.0 s");
        assert_eq!(format_duration_ms(12_345), "12.3 s");
        assert_eq!(format_duration_ms(35_999), "36.0 s");
        assert_eq!(format_duration_ms(59_999), "60.0 s");
    }

    #[test]
    fn duration_at_or_above_one_minute_uses_minutes_and_seconds() {
        assert_eq!(format_duration_ms(60_000), "1m 00s");
        assert_eq!(format_duration_ms(65_000), "1m 05s");
        assert_eq!(format_duration_ms(65_999), "1m 05s");
        assert_eq!(format_duration_ms(600_000), "10m 00s");
        assert_eq!(format_duration_ms(3_600_000), "60m 00s");
    }
}
