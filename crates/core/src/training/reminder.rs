//! When on the day one is reminded that it has been a while (`reminder.dart`).

/// A written time of day, in minutes after midnight: "17", "7:30", "18.45", "18,45", "0730".
/// None when it isn't one.
pub fn time_of_day(text: &str) -> Option<i64> {
    let t = text.trim();
    let two = |s: &str| {
        (matches!(s.len(), 1 | 2) && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<i64>().ok())
            .flatten()
    };
    let (h, m) = match t.split_once([':', '.', ',']) {
        // "7:" is on its way to be something else
        Some((h, m)) => (h, (m.len() == 2).then_some(m)?),
        None if t.is_ascii() && matches!(t.len(), 3 | 4) => t.split_at(t.len() - 2),
        None => (t, "0"),
    };
    let (h, m) = (two(h)?, two(m)?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_read_as_one_writes_it() {
        for (text, at) in [
            ("17", 1020),
            ("7", 420),
            ("7:30", 450),
            ("18.45", 1125),
            ("18,45", 1125),
            ("0730", 450),
            ("730", 450),
            (" 00:00 ", 0),
            ("23:59", 1439),
        ] {
            assert_eq!(time_of_day(text), Some(at), "{text}");
        }
        for text in [
            "", ":", "7:", "7:3", "24", "24:00", "12:60", "17:000", "12345", "-1", "+7", "5pm",
            "åtta", "1é",
        ] {
            assert_eq!(time_of_day(text), None, "{text}");
        }
    }
}
