//! What a tape measure says about a body. Not in Food.
//!
//! - **Waist to height**: NICE's guideline NG246: under 0.5 is healthy, 0.5–0.59 increased,
//!   from 0.6 high. For adults with a BMI under 35.
//! - **Body fat**: the US Navy's equations (Hodgdon & Beckett 1984, reports 84-11 for men
//!   and 84-29 for women) give the body's density from circumferences and height, and
//!   Siri's gives the fat from that. Off by 3–4 percentage points for one person in three.
//! - **Visceral fat**: Samouda and others 2013 (Obesity 21:E41–50), made from CT scans of
//!   253 adults. Off by about 50 cm² for one in three, so it says something of a direction
//!   and little of a level.

use serde::{Deserialize, Serialize};

use super::goals::Sex;

/// What can be measured, in the order it is shown. `Fat` is what a scale says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Measure {
    Waist,
    Hips,
    Neck,
    Chest,
    Arm,
    Thigh,
    Calf,
    Fat,
}

impl Measure {
    pub const ALL: [Measure; 8] = [
        Measure::Waist,
        Measure::Hips,
        Measure::Neck,
        Measure::Chest,
        Measure::Arm,
        Measure::Thigh,
        Measure::Calf,
        Measure::Fat,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Measure::Waist => "waist",
            Measure::Hips => "hips",
            Measure::Neck => "neck",
            Measure::Chest => "chest",
            Measure::Arm => "arm",
            Measure::Thigh => "thigh",
            Measure::Calf => "calf",
            Measure::Fat => "fat",
        }
    }

    pub fn of(key: &str) -> Option<Measure> {
        Measure::ALL.into_iter().find(|m| m.key() == key)
    }

    pub fn unit(self) -> &'static str {
        if self == Measure::Fat { "%" } else { "cm" }
    }

    /// Not a slip of the finger.
    pub fn sensible(self, v: f64) -> bool {
        if self == Measure::Fat {
            (2.0..=75.0).contains(&v)
        } else {
            (10.0..=300.0).contains(&v)
        }
    }
}

/// What is worked out from the measurements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Worked {
    WaistHeight,
    BodyFat,
    Visceral,
}

impl Worked {
    pub const ALL: [Worked; 3] = [Worked::WaistHeight, Worked::BodyFat, Worked::Visceral];

    pub fn key(self) -> &'static str {
        match self {
            Worked::WaistHeight => "waist_height",
            Worked::BodyFat => "body_fat",
            Worked::Visceral => "visceral",
        }
    }

    pub fn of(key: &str) -> Option<Worked> {
        Worked::ALL.into_iter().find(|w| w.key() == key)
    }

    pub fn unit(self) -> &'static str {
        match self {
            Worked::WaistHeight => "",
            Worked::BodyFat => "%",
            Worked::Visceral => "cm²",
        }
    }

    /// The measurements it takes.
    pub fn takes(self, sex: Sex) -> &'static [Measure] {
        match (self, sex) {
            (Worked::WaistHeight, _) => &[Measure::Waist],
            (Worked::BodyFat, Sex::Male) => &[Measure::Waist, Measure::Neck],
            (Worked::BodyFat, Sex::Female) => &[Measure::Waist, Measure::Hips, Measure::Neck],
            (Worked::Visceral, _) => &[Measure::Waist, Measure::Thigh],
        }
    }

    /// It takes the weight too.
    pub fn takes_weight(self, sex: Sex) -> bool {
        self == Worked::Visceral && sex == Sex::Female
    }
}

/// A body on a day, in cm, kg and years.
#[derive(Debug, Clone, Copy)]
pub struct Tape {
    pub sex: Sex,
    pub age: f64,
    pub height: f64,
    pub weight: Option<f64>,
    pub waist: Option<f64>,
    pub hips: Option<f64>,
    pub neck: Option<f64>,
    pub thigh: Option<f64>,
}

impl Tape {
    fn bmi(&self) -> Option<f64> {
        Some(self.weight? / (self.height / 100.0).powi(2))
    }

    /// `None` when something is missing, or when they can't all be right.
    pub fn work_out(&self, what: Worked) -> Option<f64> {
        match what {
            Worked::WaistHeight => Some(self.waist? / self.height),
            Worked::BodyFat => {
                let density = match self.sex {
                    Sex::Male => {
                        let round = self.waist? - self.neck?;
                        if round <= 0.0 {
                            return None;
                        }
                        1.0324 - 0.19077 * round.log10() + 0.15456 * self.height.log10()
                    }
                    Sex::Female => {
                        let round = self.waist? + self.hips? - self.neck?;
                        if round <= 0.0 {
                            return None;
                        }
                        1.29579 - 0.35004 * round.log10() + 0.22100 * self.height.log10()
                    }
                };
                let fat = 495.0 / density - 450.0;
                (2.0..=70.0).contains(&fat).then_some(fat)
            }
            Worked::Visceral => {
                let (waist, thigh) = (self.waist?, self.thigh?);
                let v = match self.sex {
                    Sex::Male => 6.0 * waist - 4.41 * thigh + 1.19 * self.age - 213.65,
                    Sex::Female => {
                        2.15 * waist - 3.63 * thigh + 1.46 * self.age + 6.22 * self.bmi()? - 92.713
                    }
                };
                Some(v.max(0.0))
            }
        }
    }

    /// What it means, where that can be said: good | raised | high. Body fat has no limits
    /// everyone agrees on, and visceral fat gets one only when it is further from the limit
    /// than the formula is off.
    pub fn level(&self, what: Worked) -> Option<&'static str> {
        let v = self.work_out(what)?;
        match what {
            Worked::WaistHeight => {
                if self.bmi().is_some_and(|b| b >= 35.0) {
                    return None;
                }
                let v = (v * 100.0).round() / 100.0;
                match v {
                    v if v < 0.4 => None,
                    v if v < 0.5 => Some("good"),
                    v if v < 0.6 => Some("raised"),
                    _ => Some("high"),
                }
            }
            Worked::BodyFat => None,
            Worked::Visceral => {
                if v < VISCERAL_HIGH - VISCERAL_OFF {
                    Some("good")
                } else if v > VISCERAL_HIGH + VISCERAL_OFF {
                    Some("high")
                } else {
                    None
                }
            }
        }
    }
}

/// Where studies of adults put the limit for a raised risk, more or less (cm²): from about
/// 80 to 165 between them.
const VISCERAL_HIGH: f64 = 130.0;
/// How far off the formula often is (its standard error).
const VISCERAL_OFF: f64 = 50.0;

#[cfg(test)]
mod tests {
    use super::*;

    const HIM: Tape = Tape {
        sex: Sex::Male,
        age: 35.0,
        height: 180.0,
        weight: Some(78.4),
        waist: Some(88.0),
        hips: None,
        neck: Some(38.0),
        thigh: Some(56.0),
    };
    const HER: Tape = Tape {
        sex: Sex::Female,
        age: 40.0,
        height: 166.0,
        weight: Some(65.0),
        waist: Some(76.0),
        hips: Some(100.0),
        neck: Some(32.0),
        thigh: Some(58.0),
    };

    fn close(a: Option<f64>, b: f64, by: f64) {
        let a = a.unwrap();
        assert!((a - b).abs() < by, "{a} is not {b}");
    }

    #[test]
    fn works_out_fat_from_the_tape() {
        // the Navy's equations by hand: 495 / 1.05686 - 450 and 495 / 1.02957… - 450
        close(HIM.work_out(Worked::BodyFat), 18.4, 0.05);
        let d = 1.29579 - 0.35004 * 144f64.log10() + 0.221 * 166f64.log10();
        close(HER.work_out(Worked::BodyFat), 495.0 / d - 450.0, 1e-9);
        assert!((25.0..32.0).contains(&HER.work_out(Worked::BodyFat).unwrap()));
        // more around the waist is more, more around the neck is less
        let more = |t: Tape| t.work_out(Worked::BodyFat).unwrap();
        assert!(
            more(Tape {
                waist: Some(92.0),
                ..HIM
            }) > more(HIM)
        );
        assert!(
            more(Tape {
                neck: Some(40.0),
                ..HIM
            }) < more(HIM)
        );
    }

    #[test]
    fn works_out_visceral_fat() {
        close(HIM.work_out(Worked::Visceral), 109.04, 0.01);
        let bmi = 65.0 / 1.66f64.powi(2);
        close(
            HER.work_out(Worked::Visceral),
            2.15 * 76.0 - 3.63 * 58.0 + 1.46 * 40.0 + 6.22 * bmi - 92.713,
            1e-9,
        );
        // never less than none
        close(
            Tape {
                waist: Some(60.0),
                ..HER
            }
            .work_out(Worked::Visceral),
            0.0,
            40.0,
        );
    }

    #[test]
    fn says_a_level_only_where_it_can() {
        let waist = |w: f64| {
            Tape {
                waist: Some(w),
                ..HIM
            }
            .level(Worked::WaistHeight)
        };
        assert_eq!(waist(88.0), Some("good"));
        assert_eq!(waist(90.0), Some("raised"));
        assert_eq!(waist(108.0), Some("high"));
        assert_eq!(waist(70.0), None); // under 0.4: the guideline says nothing
        assert_eq!(
            Tape {
                weight: Some(120.0),
                ..HIM
            }
            .level(Worked::WaistHeight),
            None
        );
        assert_eq!(HIM.level(Worked::BodyFat), None);
        // 109 is within 50 of the limit: it could be either
        assert_eq!(HIM.level(Worked::Visceral), None);
        assert_eq!(
            Tape {
                waist: Some(80.0),
                ..HIM
            }
            .level(Worked::Visceral),
            Some("good")
        );
        assert_eq!(
            Tape {
                waist: Some(105.0),
                ..HIM
            }
            .level(Worked::Visceral),
            Some("high")
        );
    }

    #[test]
    fn says_nothing_without_what_it_takes() {
        assert_eq!(Tape { neck: None, ..HIM }.work_out(Worked::BodyFat), None);
        assert_eq!(Tape { hips: None, ..HER }.work_out(Worked::BodyFat), None);
        assert_eq!(
            Tape {
                weight: None,
                ..HER
            }
            .work_out(Worked::Visceral),
            None
        );
        assert_eq!(
            Tape {
                neck: Some(90.0),
                ..HIM
            }
            .work_out(Worked::BodyFat),
            None
        );
        assert!(
            Tape {
                weight: None,
                ..HIM
            }
            .work_out(Worked::Visceral)
            .is_some()
        );
        assert_eq!(Worked::BodyFat.takes(Sex::Female).len(), 3);
    }
}
