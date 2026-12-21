//! ISO weeks ("2026-W47"), days ("2026-11-16") and months ("2026-11") for the
//! weekly menu, the log and the trends (ported from Food's `src/lib/week.ts`).
//! Days are plain calendar dates, written as text (as stored and sent to the app).

use jiff::ToSpan;
use jiff::civil::{Date, Weekday};

/// "YYYY-MM-DD"
pub type Day = String;
/// "YYYY-Www"
pub type Week = String;
/// "YYYY-MM"
pub type Month = String;

fn parse_day(d: &str) -> Option<Date> {
    if d.len() != 10 {
        return None;
    }
    d.parse().ok()
}

fn date(d: &str) -> Date {
    parse_day(d).unwrap_or_else(|| panic!("not a day: {d}"))
}

fn text(d: Date) -> Day {
    d.to_string()
}

pub fn is_day(s: &str) -> bool {
    parse_day(s).is_some()
}

fn parse_week(w: &str) -> Option<(i16, i8)> {
    let (y, n) = w.split_once("-W")?;
    if y.len() != 4 || n.len() != 2 || !y.chars().chain(n.chars()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((y.parse().ok()?, n.parse().ok()?))
}

pub fn is_week(s: &str) -> bool {
    parse_week(s).is_some_and(|(y, n)| n >= 1 && n <= weeks_in_year(y))
}

pub fn add_days(d: &str, n: i64) -> Day {
    text(date(d).checked_add(n.days()).expect("day out of range"))
}

/// Whole days from `a` to `b` (negative when b is earlier).
pub fn days_between(a: &str, b: &str) -> i64 {
    (date(b) - date(a)).get_days() as i64
}

pub fn is_month(s: &str) -> bool {
    s.len() == 7 && parse_day(&format!("{s}-01")).is_some()
}

pub fn month_of(d: &str) -> Month {
    d[..7].to_string()
}

/// The month before or after: add_months("2026-01", -1) = "2025-12".
pub fn add_months(m: &str, n: i64) -> Month {
    text(
        date(&format!("{m}-01"))
            .checked_add(n.months())
            .expect("month out of range"),
    )[..7]
        .to_string()
}

/// 1 = Monday … 7 = Sunday
fn iso_weekday(d: Date) -> i64 {
    d.weekday().to_monday_one_offset() as i64
}

/// A month as a calendar: whole weeks Monday–Sunday, so it starts with the end of
/// the month before and ends with the start of the next. 4–6 rows of 7 days.
pub fn month_grid(m: &str) -> Vec<Vec<Day>> {
    let first = date(&format!("{m}-01"));
    let mut d = first.checked_sub((iso_weekday(first) - 1).days()).unwrap();
    let next = date(&format!("{}-01", add_months(m, 1)));
    let mut rows = vec![];
    while d < next {
        let mut row = vec![];
        for _ in 0..7 {
            row.push(text(d));
            d = d.tomorrow().unwrap();
        }
        rows.push(row);
    }
    rows
}

pub fn week_of(d: &str) -> Week {
    let w = date(d).iso_week_date();
    format!("{}-W{:02}", w.year(), w.week())
}

fn weeks_in_year(year: i16) -> i8 {
    if week_of(&format!("{year}-12-28")).ends_with("53") {
        53
    } else {
        52
    }
}

/// Monday of an ISO week.
pub fn monday(w: &str) -> Day {
    let (y, n) = parse_week(w).unwrap_or_else(|| panic!("not a week: {w}"));
    text(
        jiff::civil::ISOWeekDate::new(y, n, Weekday::Monday)
            .expect("week out of range")
            .date(),
    )
}

/// Monday … Sunday
pub fn days_of(w: &str) -> Vec<Day> {
    let first = monday(w);
    (0..7).map(|i| add_days(&first, i)).collect()
}

pub fn shift_week(w: &str, n: i64) -> Week {
    week_of(&add_days(&monday(w), 7 * n))
}

pub fn week_number(w: &str) -> u8 {
    w[6..].parse().unwrap_or(0)
}

/// Today's date where the person is (an IANA time zone, e.g. "Europe/Stockholm").
pub fn today_in(time_zone: &str, now: jiff::Timestamp) -> Day {
    let tz = jiff::tz::TimeZone::get(time_zone).unwrap_or(jiff::tz::TimeZone::UTC);
    text(now.to_zoned(tz).date())
}

/// Today's date in the device's own time zone.
pub fn today() -> Day {
    text(jiff::Zoned::now().date())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_week_of_a_day() {
        assert_eq!(week_of("2026-11-13"), "2026-W46");
        assert_eq!(week_of("2026-11-16"), "2026-W47");
        assert_eq!(week_of("2027-01-01"), "2026-W53"); // 2026 has 53 weeks
        assert_eq!(week_of("2025-12-29"), "2026-W01");
    }

    #[test]
    fn lists_monday_to_sunday() {
        assert_eq!(monday("2026-W47"), "2026-11-16");
        assert_eq!(
            days_of("2026-W01"),
            vec![
                "2025-12-29",
                "2025-12-30",
                "2025-12-31",
                "2026-01-01",
                "2026-01-02",
                "2026-01-03",
                "2026-01-04"
            ]
        );
    }

    #[test]
    fn steps_between_weeks_over_the_year_end() {
        assert_eq!(shift_week("2026-W53", 1), "2027-W01");
        assert_eq!(shift_week("2027-W01", -1), "2026-W53");
        assert_eq!(shift_week("2026-W46", 2), "2026-W48");
    }

    #[test]
    fn validates() {
        assert!(is_week("2026-W53"));
        assert!(!is_week("2027-W53"));
        assert!(!is_week("2026-W00"));
        assert!(!is_week("2026-47"));
        assert!(is_day("2026-11-16"));
        assert!(!is_day("2026-13-01"));
    }

    #[test]
    fn knows_today_in_sweden() {
        assert_eq!(
            today_in("Europe/Stockholm", "2026-11-15T23:30:00Z".parse().unwrap()),
            "2026-11-16"
        );
    }

    #[test]
    fn counts_days_and_months() {
        assert_eq!(days_between("2026-10-30", "2026-11-02"), 3);
        assert_eq!(days_between("2026-11-02", "2026-10-30"), -3);
        assert_eq!(days_between("2026-01-01", "2026-12-31"), 364);
        assert_eq!(add_months("2026-01", -1), "2025-12");
        assert_eq!(add_months("2026-12", 1), "2027-01");
        assert!(is_month("2026-11"));
        assert!(!is_month("2026-13"));
    }

    #[test]
    fn lays_out_a_month_as_whole_weeks() {
        let g = month_grid("2026-10"); // 1 October 2026 is a Thursday
        assert_eq!(g[0][0], "2026-09-28");
        assert_eq!(g[0][3], "2026-10-01");
        assert_eq!(g.last().unwrap().last().unwrap(), "2026-11-01");
        assert_eq!(g.len(), 5);
        assert_eq!(month_grid("2027-02").len(), 4); // starts on a Monday, 28 days
    }
}
