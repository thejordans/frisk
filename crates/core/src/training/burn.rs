//! About how many kcal training takes. METs (kcal per kg and hour) from the 2024 Adult
//! Compendium of Physical Activities, some from the one of 2011, checked through search in
//! the Compendium's own tables; how hard it was moves them a little, which is our own
//! guess. Only to show, never added to what one may eat: the kcal goal already has the
//! training in it (docs/ARCHITECTURE.md, "Träning").

use crate::food::format::say;

/// Something done without the app, to log afterwards.
pub struct Activity {
    pub key: &'static str,
    sv: &'static str,
    en: &'static str,
    pub met: f64,
    /// Whether one may want to say how far.
    pub far: bool,
}

const fn a(key: &'static str, sv: &'static str, en: &'static str, met: f64, far: bool) -> Activity {
    Activity {
        key,
        sv,
        en,
        met,
        far,
    }
}

pub const ACTIVITIES: [Activity; 14] = [
    a("walk", "Promenad", "Walk", 3.5, true),
    // between jogging (7.0) and 9.7 km/h (9.8)
    a("run", "Löpning", "Run", 8.4, true),
    a("cycle", "Cykling", "Cycling", 7.0, true),
    a("strength", "Styrka", "Strength", STRENGTH, false),
    a(
        "yoga",
        "Yoga och stretch",
        "Yoga and stretching",
        CALM,
        false,
    ),
    a("swim", "Simning", "Swimming", 6.0, true),
    // floorball isn't there; field hockey is
    a("floorball", "Innebandy", "Floorball", 7.8, false),
    a("football", "Fotboll", "Football", 7.0, false),
    a("racket", "Tennis och padel", "Tennis and padel", 6.8, false),
    a("hike", "Vandring", "Hiking", 5.3, true),
    a("ski", "Längdskidor", "Cross-country skiing", 9.0, true),
    a("climb", "Klättring", "Climbing", 5.8, false),
    a("dance", "Dans", "Dancing", 7.3, false),
    // the middle of moderate
    a("other", "Annat", "Other", 4.5, false),
];

/// Weight training, several exercises with 8–15 reps.
pub const STRENGTH: f64 = 3.5;
/// The same in a circuit.
pub const CIRCUIT: f64 = 5.8;
/// Yoga and stretching.
pub const CALM: f64 = 2.3;

/// How hard it was.
pub const EFFORTS: [(&str, f64); 3] = [("easy", 0.8), ("ok", 1.0), ("hard", 1.3)];

pub fn activity(key: &str) -> Option<&'static Activity> {
    ACTIVITIES.iter().find(|a| a.key == key)
}

pub fn is_effort(key: &str) -> bool {
    EFFORTS.iter().any(|e| e.0 == key)
}

/// In tens: it isn't known better than that.
pub fn kcal(met: f64, effort: Option<&str>, kg: f64, seconds: f64) -> f64 {
    let hard = EFFORTS
        .iter()
        .find(|e| Some(e.0) == effort)
        .map_or(1.0, |e| e.1);
    (met * hard * kg * seconds / 3600.0 / 10.0).round() * 10.0
}

impl Activity {
    pub fn name(&self) -> &'static str {
        say(self.sv, self.en)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_what_it_takes() {
        assert_eq!(kcal(STRENGTH, Some("ok"), 80.0, 1800.0), 140.0);
        assert_eq!(kcal(STRENGTH, None, 80.0, 1800.0), 140.0);
        let walk = activity("walk").unwrap();
        assert_eq!(kcal(walk.met, Some("easy"), 70.0, 3600.0), 200.0);
        assert!(activity("sofa").is_none());
    }
}
