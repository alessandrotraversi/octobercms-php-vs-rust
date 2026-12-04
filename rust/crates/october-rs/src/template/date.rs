//! Twig's `|date` filter: PHP `date()` format characters over UTC timestamps (no time zones in the
//! PoC). Unsupported format characters are printed as they are.

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// Twig's default format for `|date` without arguments.
pub const DEFAULT_FORMAT: &str = "F j, Y H:i";

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// Parses `2026-01-01`, `2026-01-01 09:00:00`, `2026-01-01T09:00:00Z`, `…+00:00`, or Unix seconds.
pub fn parse(text: &str) -> Option<i64> {
    let text = text.trim();
    if let Ok(seconds) = text.parse::<i64>() {
        return Some(seconds);
    }
    let number = |range: std::ops::Range<usize>| text.get(range)?.parse::<i64>().ok();
    let year = number(0..4)?;
    if text.get(4..5)? != "-" || text.get(7..8)? != "-" {
        return None;
    }
    let (month, day) = (number(5..7)?, number(8..10)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (mut hour, mut minute, mut second) = (0, 0, 0);
    if text.len() > 10 {
        if !matches!(text.get(10..11)?, " " | "T") || text.get(13..14)? != ":" {
            return None;
        }
        hour = number(11..13)?;
        minute = number(14..16)?;
        if text.get(16..17) == Some(":") {
            second = number(17..19)?;
        }
        let rest = text
            .get(16..)?
            .trim_start_matches(|c: char| c == ':' || c.is_ascii_digit() || c == '.');
        if !matches!(rest, "" | "Z" | "+00:00" | "+0000") {
            return None;
        }
    }
    Some(days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second)
}

/// `2026-01-01 09:00:00` (what a Laravel model prints for a timestamp).
pub fn to_sql(seconds: i64) -> String {
    format(seconds, "Y-m-d H:i:s")
}

/// Formats Unix seconds (UTC) with PHP `date()` characters.
pub fn format(seconds: i64, pattern: &str) -> String {
    let days = seconds.div_euclid(86_400);
    let secs = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let (hour, minute, second) = (secs / 3_600, secs % 3_600 / 60, secs % 60);
    let weekday = (days + 3).rem_euclid(7); // 0 = Monday
    let day_of_year = days - days_from_civil(year, 1, 1);
    let month_days = [
        31,
        if is_leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let hour12 = if hour % 12 == 0 { 12 } else { hour % 12 };
    let mut out = String::with_capacity(pattern.len() * 2);
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        match c {
            'd' => out.push_str(&format!("{day:02}")),
            'D' => out.push_str(&DAYS[weekday as usize][..3]),
            'j' => out.push_str(&day.to_string()),
            'l' => out.push_str(DAYS[weekday as usize]),
            'N' => out.push_str(&(weekday + 1).to_string()),
            'S' => out.push_str(match day {
                1 | 21 | 31 => "st",
                2 | 22 => "nd",
                3 | 23 => "rd",
                _ => "th",
            }),
            'w' => out.push_str(&((weekday + 1) % 7).to_string()),
            'z' => out.push_str(&day_of_year.to_string()),
            'F' => out.push_str(MONTHS[month as usize - 1]),
            'M' => out.push_str(&MONTHS[month as usize - 1][..3]),
            'm' => out.push_str(&format!("{month:02}")),
            'n' => out.push_str(&month.to_string()),
            't' => out.push_str(&month_days[month as usize - 1].to_string()),
            'L' => out.push(if is_leap(year) { '1' } else { '0' }),
            'Y' => out.push_str(&year.to_string()),
            'y' => out.push_str(&format!("{:02}", year.rem_euclid(100))),
            'a' => out.push_str(if hour < 12 { "am" } else { "pm" }),
            'A' => out.push_str(if hour < 12 { "AM" } else { "PM" }),
            'g' => out.push_str(&hour12.to_string()),
            'G' => out.push_str(&hour.to_string()),
            'h' => out.push_str(&format!("{hour12:02}")),
            'H' => out.push_str(&format!("{hour:02}")),
            'i' => out.push_str(&format!("{minute:02}")),
            's' => out.push_str(&format!("{second:02}")),
            'e' => out.push_str("UTC"),
            'T' => out.push_str("UTC"),
            'P' => out.push_str("+00:00"),
            'O' => out.push_str("+0000"),
            'Z' => out.push('0'),
            'U' => out.push_str(&seconds.to_string()),
            'c' => out.push_str(&format(seconds, "Y-m-d\\TH:i:sP")),
            'r' => out.push_str(&format(seconds, "D, d M Y H:i:s O")),
            '\\' => {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_forms() {
        let base = parse("2026-01-01T09:00:00Z").unwrap_or_default();
        assert_eq!(base, 1_767_258_000);
        assert_eq!(parse("2026-01-01 09:00:00"), Some(base));
        assert_eq!(parse("2026-01-01 09:00"), Some(base));
        assert_eq!(parse("2026-01-01T09:00:00+00:00"), Some(base));
        assert_eq!(parse("1767258000"), Some(base));
        assert_eq!(parse("2026-01-01"), Some(base - 9 * 3600));
        assert_eq!(parse("yesterday"), None);
        assert_eq!(parse("2026-13-01"), None);
        assert_eq!(parse("2026-01-01T09:00:00+02:00"), None);
    }

    #[test]
    fn formats_like_php() {
        let t = parse("2026-01-25 09:05:07").unwrap_or_default();
        assert_eq!(format(t, "F j, Y H:i"), "January 25, 2026 09:05");
        assert_eq!(format(t, "M j, Y"), "Jan 25, 2026");
        assert_eq!(format(t, "D, d M Y"), "Sun, 25 Jan 2026");
        assert_eq!(format(t, "l jS \\o\\f F"), "Sunday 25th of January");
        assert_eq!(
            format(t, "g:i a | G | N w z t L y"),
            "9:05 am | 9 | 7 0 24 31 0 26"
        );
        assert_eq!(format(t, "c"), "2026-01-25T09:05:07+00:00");
        assert_eq!(to_sql(t), "2026-01-25 09:05:07");
        let leap = parse("2024-02-29 23:59:59").unwrap_or_default();
        assert_eq!(
            format(leap, "Y-m-d H:i:s t L D"),
            "2024-02-29 23:59:59 29 1 Thu"
        );
        assert_eq!(format(0, "Y-m-d l"), "1970-01-01 Thursday");
    }
}
