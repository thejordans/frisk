use pretty_assertions::assert_eq;
use serde_json::{Value, json};

use super::view::*;
use super::*;

const DAY: &str = "2026-12-26";
const LATER: &str = "2026-12-28";

struct Dir(PathBuf);
impl Dir {
    fn new() -> Dir {
        let p = std::env::temp_dir().join(format!("frisk-train-{}", crate::store::new_id()));
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn gym() -> (App, Dir) {
    let d = Dir::new();
    (App::open(&d.0).unwrap(), d)
}

fn part(app: &App, mode: &str, rows: &[(&str, i64, &str)]) -> BlockDraft {
    BlockDraft {
        mode: mode.into(),
        rows: rows
            .iter()
            .map(|(x, sets, aim)| {
                let r = app.new_row(x, *sets, mode).unwrap();
                let aim = if aim.is_empty() {
                    r.aim.clone()
                } else {
                    aim.to_string()
                };
                app.check_row(&RowDraft { aim, ..r }, mode).unwrap()
            })
            .collect(),
        ..training::new_part()
    }
}

fn words(app: &App, text: &str, aim: &str) -> RowDraft {
    app.check_row(
        &RowDraft {
            exercise: None,
            title: text.into(),
            aim: aim.into(),
            ..app.new_row("x/plank", 1, "sets").unwrap()
        },
        "sets",
    )
    .unwrap()
}

/// Warm up, pull-ups and rows.
fn pull(app: &mut App, name: &str, ups: &str) -> String {
    let warm = BlockDraft {
        name: "Uppvärmning".into(),
        rows: vec![words(app, "Flow", "5 min")],
        ..training::new_part()
    };
    let work = part(app, "sets", &[("x/pull-up", 2, ups), ("x/ring-row", 1, "")]);
    app.save_workout(&WorkoutDraft {
        id: None,
        name: name.into(),
        note: String::new(),
        groups: vec!["Drag".into()],
        photos: vec![],
        parts: vec![warm, work],
    })
    .unwrap()
}

fn values(reps: f64, weight: Option<f64>) -> SetValues {
    SetValues {
        reps: Some(reps),
        seconds: None,
        meters: None,
        weight,
        warm: false,
    }
}

/// Does all of a workout: (set, reps, weight) as said, the rest as it is filled in.
fn train(app: &mut App, workout: &str, day: &str, did: &[(i64, f64, Option<f64>)]) -> String {
    let mut t = 1_000_000;
    app.start_training(Some(workout), day, t).unwrap();
    for (i, reps, weight) in did {
        app.train_set(*i, &values(*reps, *weight), t).unwrap();
    }
    while app.training(t).unwrap().unwrap().now.is_some() {
        t += 60_000;
        app.train_done(t).unwrap();
        app.train_skip_rest(t).unwrap();
    }
    app.finish_training("", "ok", "", false, t)
        .unwrap()
        .unwrap()
}

fn texts(v: &TrainingView, row: usize) -> Vec<&str> {
    v.rows[row].sets.iter().map(|s| &*s.text).collect()
}

#[test]
fn there_are_exercises_from_the_start() {
    let (mut app, _d) = gym();
    let all = app.exercises().unwrap();
    assert!(all.count > 90);
    assert_eq!(all.mine.len(), 0);
    assert_eq!(all.groups[0].name, "Drag");
    // found in either language, by other names, by muscle and by group
    let found = |app: &App, q: &str| -> Vec<String> {
        app.find_exercises(q, None)
            .unwrap()
            .into_iter()
            .map(|e| e.name)
            .collect()
    };
    assert_eq!(found(&app, "bänk")[0], "Bänkpress");
    assert_eq!(found(&app, "bench")[0], "Bänkpress");
    assert!(found(&app, "räckhäv").contains(&"Pull-up".to_string()));
    assert!(found(&app, "drag biceps").contains(&"Chin-up".to_string()));
    assert!(found(&app, "soffa").is_empty());
    // what is most like it, to swap with
    let like = app.find_exercises("", Some("x/pull-up")).unwrap();
    assert!(like.iter().take(4).any(|e| e.id == "x/chin-up"));
    assert!(like.iter().all(|e| e.id != "x/pull-up"));

    // changed, it is mine
    let mut d = app.exercise_draft(Some("x/pull-up")).unwrap();
    assert_eq!(d.groups, ["Drag"]);
    d.groups.push("Över".into());
    d.variants = vec!["Ringar".into(), " Bred ".into(), "ringar".into()];
    app.save_exercise(&d).unwrap();
    let v = app.exercise("x/pull-up").unwrap();
    assert_eq!(v.groups, ["Drag", "Över"]);
    assert_eq!(v.variants, ["Ringar", "Bred"]);
    let all = app.exercises().unwrap();
    assert_eq!(all.mine.len(), 1);
    assert_eq!(all.groups.last().unwrap().name, "Över");
    assert!(
        app.exercise_choices()
            .unwrap()
            .groups
            .contains(&"Över".into())
    );

    // taken away and back
    let n = app.exercises().unwrap().count;
    let undo = app.take_away("exercise", "x/dips").unwrap();
    assert_eq!(app.exercises().unwrap().count, n - 1);
    assert!(found(&app, "dips").iter().all(|e| e != "Dips"));
    app.undo(undo).unwrap();
    assert_eq!(app.exercises().unwrap().count, n);
    assert_eq!(app.exercise("x/dips").unwrap().name, "Dips");
}

#[test]
fn an_exercise_of_my_own() {
    let (mut app, _d) = gym();
    let mut d = app.exercise_draft(None).unwrap();
    assert!(app.save_exercise(&d).is_err());
    d.name = "Sandsäck, axel till axel".into();
    d.how = "Lyft.\n\n Byt axel. ".into();
    d.link = "youtube.com/watch?v=x".into();
    d.main = vec!["back".into(), "nonsense".into()];
    d.also = vec!["back".into(), "abs".into()];
    let photo = app
        .draft_photo(&[0, 200, 0, 255].repeat(20 * 10), 20, 10)
        .unwrap();
    d.photos = vec![photo];
    let id = app.save_exercise(&d).unwrap();
    let v = app.exercise(&id).unwrap();
    assert_eq!(v.how, ["Lyft.", "Byt axel."]);
    assert_eq!(v.link.as_deref(), Some("https://youtube.com/watch?v=x"));
    assert_eq!((v.main.len(), v.also.len(), v.photos.len()), (1, 1, 1));
    // its photo is kept in copies, and leaves with it
    let blob = app.exercise_draft(Some(&id)).unwrap().photos[0]
        .blob
        .clone();
    assert!(app.used_photos().unwrap().contains(&blob));
    let mut d = app.exercise_draft(Some(&id)).unwrap();
    d.photos.clear();
    app.save_exercise(&d).unwrap();
    assert!(!app.used_photos().unwrap().contains(&blob));
    for bad in ["javascript:alert(1)", "en länk", "file:///etc"] {
        d.link = bad.into();
        assert!(app.save_exercise(&d).is_err(), "{bad}");
    }
}

#[test]
fn a_workout_says_what_is_in_it() {
    let (mut app, _d) = gym();
    let rounds = BlockDraft {
        name: "Avslutning".into(),
        rounds: 3,
        rest: 30,
        ..part(
            &app,
            "rounds",
            &[("x/push-up", 1, "max"), ("x/side-plank", 1, "")],
        )
    };
    let amrap = BlockDraft {
        seconds: 720,
        ..part(&app, "amrap", &[("x/burpee", 1, "10")])
    };
    let every = BlockDraft {
        rounds: 10,
        seconds: 60,
        ..part(&app, "every", &[("x/kettlebell-swing", 1, "15")])
    };
    let mut bench = part(
        &app,
        "sets",
        &[("x/bench-press", 3, "12/10/8"), ("x/squat", 5, "5")],
    );
    bench.rows[1].weight = Some(60.0);
    bench.rows[1].rest = Some(180);
    bench.rows[1].note = "Långsamt ner".into();
    let id = app
        .save_workout(&WorkoutDraft {
            id: None,
            name: " Allt ".into(),
            note: "Vatten med".into(),
            groups: vec!["Ben".into(), "Helkropp".into(), "legs".into()],
            photos: vec![],
            parts: vec![training::new_part(), bench, rounds, amrap, every],
        })
        .unwrap();
    let v = app.workout(&id).unwrap();
    assert_eq!((&*v.name, v.exercises, v.times), ("Allt", 6, 0));
    assert_eq!(v.groups, ["Ben", "Helkropp"]);
    let said: Vec<(&str, Vec<&str>)> = v
        .parts
        .iter()
        .map(|p| (&*p.text, p.rows.iter().map(|r| &*r.detail).collect()))
        .collect();
    assert_eq!(
        said,
        [
            (
                "",
                vec!["12/10/8 · vila 1:30", "5 × 5 · 60 kg · vila 3 min"]
            ),
            ("3 varv", vec!["max", "30–60 s · per sida"]),
            ("Så många varv du hinner på 12 min", vec!["10"]),
            ("10 varv, ett varje minut", vec!["15"]),
        ]
    );
    assert_eq!(v.parts[0].rows[1].note, "Långsamt ner");
    // about an hour: 25 of sets, 10 of rounds, 12 and 10
    assert!((45..=65).contains(&v.minutes), "{}", v.minutes);

    // changed: what stays keeps its place in the database
    let mut d = app.workout_draft(Some(&id)).unwrap();
    let kept = d.parts[0].rows[1].id.clone();
    d.parts[0].rows.remove(0);
    d.parts.truncate(1);
    app.save_workout(&d).unwrap();
    let d = app.workout_draft(Some(&id)).unwrap();
    assert_eq!(d.parts.len(), 1);
    assert_eq!(d.parts[0].rows[0].id, kept);
    let copy = app.copy_workout(&id).unwrap();
    assert_eq!(app.workout(&copy).unwrap().name, "Allt (kopia)");
    assert_eq!(
        app.workout(&copy).unwrap().parts,
        app.workout(&id).unwrap().parts
    );

    // in groups, in the order one wants
    let groups = app.workouts().unwrap();
    let names: Vec<&str> = groups.iter().map(|g| &*g.name).collect();
    assert_eq!(names, ["Ben", "Helkropp"]);
    app.order_workouts(&[copy.clone(), id.clone()]).unwrap();
    assert_eq!(app.workouts().unwrap()[0].rows[0].id, copy);
    let undo = app.take_away("workout", &copy).unwrap();
    assert_eq!(app.workouts().unwrap()[0].rows.len(), 1);
    app.undo(undo).unwrap();
    assert_eq!(app.workouts().unwrap()[0].rows.len(), 2);

    let hits = app.training_search("allt").unwrap();
    assert_eq!((hits.workouts.len(), hits.exercises.len()), (2, 0));
}

#[test]
fn a_row_that_cannot_be_read_is_refused() {
    let (app, _d) = gym();
    let r = app.new_row("x/bench-press", 3, "sets").unwrap();
    assert_eq!((&*r.aim, r.auto_rest, r.sets), ("8–12", 90, 3));
    let with = |f: &dyn Fn(&mut RowDraft)| {
        let mut r = r.clone();
        f(&mut r);
        app.check_row(&r, "sets")
    };
    assert_eq!(with(&|r| r.aim = "21+".into()).unwrap().auto_rest, 30);
    assert!(with(&|r| r.aim = "en massa".into()).is_err());
    assert!(with(&|r| r.weight = Some(5000.0)).is_err());
    assert!(with(&|r| r.exercise = Some("x/nothing".into())).is_err());
    // words: to tick off, or for a time
    assert_eq!(words(&app, "Flow", "5 min").detail, "5 min");
    assert_eq!(words(&app, "Hoppa", "").count, "reps");
}

#[test]
fn from_the_start_to_the_log() {
    let (mut app, dir) = gym();
    app.set_weight(DAY, Some(80.0)).unwrap();
    let id = pull(&mut app, "Drag 1", "4-7");
    let v = app.start_training(Some(&id), DAY, 0).unwrap();
    let n = v.now.unwrap();
    assert_eq!((&*n.title, &*n.aim, n.timed), ("Flow", "5 min", true));
    // one at a time
    assert!(app.start_training(None, DAY, 0).is_err());
    let v = app.train_clock(0).unwrap().unwrap();
    assert_eq!(v.clock.as_ref().unwrap().kind, "down");
    assert_eq!(v.alarms.len(), 1);
    let says = |v: &TrainingView| -> Vec<(String, String)> {
        v.alarms
            .iter()
            .map(|a| (a.title.clone(), a.body.clone()))
            .collect()
    };
    let two = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(says(&v), [two("Pull-up", "Set 1 av 2 · 4")]);

    // the app is closed, and opened again long after the clock was over
    drop(app);
    let mut app = App::open(&dir.0).unwrap();
    let v = app.training(400_000).unwrap().unwrap();
    let n = v.now.as_ref().unwrap();
    assert_eq!((&*n.title, &*n.aim, n.nr, n.of), ("Pull-up", "4–7", 1, 2));
    assert_eq!((&*n.last, v.last), ("", Some(0)));
    // nothing from before: the least to aim for
    assert_eq!(texts(&v, 1), ["4", "4"]);
    app.train_set(1, &values(6.0, Some(10.0)), 401_000).unwrap();
    let v = app.train_done(410_000).unwrap().unwrap();
    assert_eq!(texts(&v, 1), ["10 kg × 6", "10 kg × 4"]);
    assert_eq!(v.clock.unwrap().until, Some(530_000));
    app.train_skip_rest(420_000).unwrap();
    app.train_done(430_000).unwrap();
    app.train_skip_rest(440_000).unwrap();
    let v = app.train_done(460_000).unwrap().unwrap();
    assert_eq!(v.now, None);
    let s = app.training_summary(900_000).unwrap().unwrap();
    assert_eq!(
        (s.sets, s.kg, s.seconds, s.changed),
        (3, Some(100.0), 460.0, false)
    );
    // the first time is not a best
    assert_eq!(s.bests.len(), 0);
    let done = app
        .finish_training("", "hard", " Bra ", false, 900_000)
        .unwrap()
        .unwrap();
    assert_eq!(app.training(900_000).unwrap(), None);

    let day = app.day(DAY).unwrap();
    assert_eq!(day.training.len(), 1);
    let row = &day.training[0];
    assert_eq!((&*row.title, row.sets, row.minutes), ("Drag 1", 3, 8));
    // 3.5 × 1.3 × 80 kg for 7:40
    assert_eq!(row.kcal, Some(50.0));
    // and it changes nothing of what one may eat
    assert_eq!(day.kcal, 0.0);
    let v = app.session(&done).unwrap();
    let said: Vec<(&str, &str)> = v.rows.iter().map(|r| (&*r.title, &*r.text)).collect();
    assert_eq!(
        said,
        [
            ("Flow", "5 min"),
            ("Pull-up", "10 kg × 6, 4"),
            ("Rodd i ringar", "8")
        ]
    );
    // Flow is not a set
    assert_eq!((&*v.note, v.sets, v.workout), ("Bra", 3, Some(id.clone())));
    assert_eq!(app.workout(&id).unwrap().times, 1);

    // an exercise knows what has been done
    let e = app.exercise("x/pull-up").unwrap();
    let w = &e.ways[0];
    assert_eq!((&*w.best, w.best_day.as_deref()), ("10 kg × 6", Some(DAY)));
    assert_eq!(e.times[0].text, "10 kg × 6, 4");
    assert_eq!(app.exercises().unwrap().mine.len(), 2);

    // what is written wrong is corrected
    let set = v.rows[1].sets[1].id.clone();
    app.change_set(&set, &values(5.0, Some(10.0))).unwrap();
    assert_eq!(app.session(&done).unwrap().rows[1].text, "10 kg × 6, 5");
    let undo = app.take_away("session", &done).unwrap();
    assert!(app.day(DAY).unwrap().training.is_empty());
    assert!(app.exercise("x/pull-up").unwrap().times.is_empty());
    app.undo(undo).unwrap();
    assert_eq!(app.day(DAY).unwrap().training.len(), 1);
}

#[test]
fn a_heavy_day_and_a_light_one_remember_their_own() {
    let (mut app, _d) = gym();
    let light = pull(&mut app, "Drag 1", "4-7");
    let heavy = pull(&mut app, "Drag 2", "1-3");
    train(&mut app, &light, DAY, &[(1, 7.0, None), (2, 6.0, None)]);
    train(&mut app, &heavy, "2026-12-27", &[(1, 3.0, Some(20.0))]);
    let v = app.start_training(Some(&light), LATER, 0).unwrap();
    assert_eq!(texts(&v, 1), ["7", "6"]);
    assert_eq!(v.rows[1].last, "7, 6");
    app.throw_training().unwrap();
    let v = app.start_training(Some(&heavy), LATER, 0).unwrap();
    assert_eq!(texts(&v, 1), ["20 kg × 3", "20 kg × 1"]);
    // more than before with that weight is a best, and only that
    app.train_jump(1, 0).unwrap();
    app.train_set(1, &values(4.0, Some(20.0)), 0).unwrap();
    app.train_done(1000).unwrap();
    app.train_done(2000).unwrap();
    let s = app.training_summary(3000).unwrap().unwrap();
    assert_eq!(s.bests, ["Pull-up: 20 kg × 4"]);
    app.throw_training().unwrap();
    assert_eq!(app.training(0).unwrap(), None);
    assert!(app.day(LATER).unwrap().training.is_empty());
}

#[test]
fn what_changes_on_the_way_can_change_the_workout() {
    let (mut app, _d) = gym();
    let id = pull(&mut app, "Drag 1", "4-7");
    app.start_training(Some(&id), DAY, 0).unwrap();
    app.train_done(1000).unwrap();
    app.train_done(2000).unwrap();
    app.train_skip_rest(2000).unwrap();
    // the ring rows for face pulls, one more set, and dips last
    app.train_exercise(Some(2), "x/face-pull", 3000).unwrap();
    app.train_sets(2, true, 3000).unwrap();
    let v = app.train_exercise(None, "x/dips", 3000).unwrap().unwrap();
    assert_eq!(v.rows.len(), 4);
    assert_eq!((&*v.rows[2].title, v.rows[2].sets.len()), ("Face pull", 2));
    assert!(app.training_summary(3000).unwrap().unwrap().changed);
    app.finish_training("", "ok", "", true, 4000)
        .unwrap()
        .unwrap();
    let w = app.workout(&id).unwrap();
    let rows: Vec<(&str, &str)> = w.parts[1]
        .rows
        .iter()
        .map(|r| (&*r.title, &*r.detail))
        .collect();
    assert_eq!(
        rows,
        [
            ("Pull-up", "2 × 4–7 · vila 2 min"),
            ("Face pull", "2 × 8–12 · vila 1:30"),
            ("Dips", "2 × 8–12 · vila 1:30")
        ]
    );
    assert_eq!(w.parts[0].name, "Uppvärmning");
    // only what was done is in the log
    assert_eq!(app.day(DAY).unwrap().training[0].sets, 1);
}

#[test]
fn without_a_workout_one_can_be_made_of_it() {
    let (mut app, _d) = gym();
    let v = app.start_training(None, DAY, 0).unwrap();
    assert_eq!((v.now, v.rows.len()), (None, 0));
    app.train_exercise(None, "x/squat", 0).unwrap();
    app.train_set(0, &values(8.0, Some(60.0)), 0).unwrap();
    app.train_done(1000).unwrap();
    app.finish_training("Benpass", "ok", "", true, 2000)
        .unwrap()
        .unwrap();
    let w = &app.workouts().unwrap()[0].rows[0];
    assert_eq!((&*w.name, w.last_day.as_deref()), ("Benpass", Some(DAY)));
    // nothing done, nothing logged
    app.start_training(None, LATER, 0).unwrap();
    assert_eq!(app.finish_training("", "ok", "", false, 0).unwrap(), None);
    assert!(app.day(LATER).unwrap().training.is_empty());
}

#[test]
fn only_a_clock() {
    let (mut app, _d) = gym();
    let v = app.start_timer("intervals", 20, 10, 8, 0).unwrap();
    assert!(v.timer);
    assert_eq!(v.alarms.len(), 16);
    // what comes, as the locked phone says it then
    let says = |i: usize| (&*v.alarms[i].title, &*v.alarms[i].body);
    assert_eq!(says(0), ("Intervall", "Varv 1 av 8"));
    assert_eq!(says(1), ("Vila", "Sedan varv 2 av 8"));
    assert_eq!(says(15), ("Tiden är ute", ""));
    let v = app.training(26_000).unwrap().unwrap();
    assert_eq!(v.clock.unwrap().kind, "rest");
    assert_eq!(
        app.finish_training("", "ok", "", true, 30_000).unwrap(),
        None
    );
    assert!(app.workouts().unwrap().is_empty());
    let v = app.start_timer("up", 1, 0, 1, 0).unwrap();
    assert_eq!((v.clock.unwrap().kind, v.alarms.len()), ("up".into(), 0));
}

#[test]
fn intervals_until_one_stops() {
    let (mut app, _d) = gym();
    let v = app.start_timer("intervals", 20, 10, 0, 0).unwrap();
    let n = v.now.unwrap();
    assert_eq!((n.nr, n.of), (1, 0));
    // as many sounds as a phone takes, and never an end
    assert_eq!(v.alarms.len(), 40);
    assert!(v.alarms.iter().all(|a| a.kind != "end"));
    // the wait of five seconds, and then half a minute each
    let v = app.training(5_000 + 30_000 * 6 + 21_000).unwrap().unwrap();
    assert_eq!(v.clock.unwrap().kind, "rest");
    // resting before the eighth
    assert_eq!(v.now.unwrap().nr, 8);
    // left on for a week, it is still right, and what it keeps doesn't grow
    let week = 7 * 24 * 3600 * 1000;
    let v = app.training(5_000 + week + 1_000).unwrap().unwrap();
    let n = v.now.unwrap();
    assert_eq!(n.nr, week / 30_000 + 1);
    assert_eq!(v.clock.unwrap().from, 5_000 + week);
    assert!(v.rows[0].sets.len() < 60);
    // held, and let go
    app.train_pause(5_000 + week + 2_000).unwrap();
    let v = app.train_pause(5_000 + week + 9_000).unwrap().unwrap();
    assert_eq!(v.clock.unwrap().from, 12_000 + week);
}

/// "title | detail | kind | seconds it takes | act"
fn glances(v: &TrainingView) -> Vec<String> {
    v.glance
        .iter()
        .map(|g| {
            let c = g.clock.as_ref();
            format!(
                "{} | {} | {} | {} | {}",
                g.title,
                g.detail,
                c.map_or("", |c| &c.kind),
                match (c, g.ends) {
                    (Some(c), Some(e)) => ((e - c.from) / 1000).to_string(),
                    _ => "-".into(),
                },
                g.act
            )
        })
        .collect()
}

#[test]
fn what_a_locked_phone_says() {
    let (mut app, _d) = gym();
    let id = pull(&mut app, "Drag 1", "4-7");
    let v = app.start_training(Some(&id), DAY, 0).unwrap();
    assert_eq!(glances(&v), ["Flow | 5 min |  | - | clock"]);
    // the clock, after a few seconds; and what comes when it is over
    let v = app.train_clock(1000).unwrap().unwrap();
    assert_eq!(
        glances(&v),
        [
            "Flow |  | down | 300 | done",
            "Pull-up | Set 1 av 2 · 4 |  | - | done"
        ]
    );
    let v = app.train_done(20_000).unwrap().unwrap();
    assert_eq!(v.glance[0].index, 1);
    app.train_set(1, &values(6.0, Some(10.0)), 21_000).unwrap();
    // resting, and the set after it
    let v = app.train_done(30_000).unwrap().unwrap();
    assert_eq!(
        glances(&v),
        [
            "Vila | Sedan Pull-up · Set 2 av 2 | rest | 120 | skip",
            "Pull-up | Set 2 av 2 · 10 kg × 4 |  | - | done"
        ]
    );
    // held it says only how it is, and lets go
    let v = app.train_pause(40_000).unwrap().unwrap();
    assert_eq!(
        glances(&v),
        ["Vila | Sedan Pull-up · Set 2 av 2 | rest | - | go"]
    );
    // a workout isn't ended by a tap on a locked phone
    assert_eq!(v.glance[0].other, "");
    app.train_pause(41_000).unwrap();
    app.throw_training().unwrap();

    let v = app.start_timer("intervals", 20, 10, 2, 0).unwrap();
    assert_eq!(
        glances(&v),
        [
            "Gör dig redo | Varv 1 av 2 | ready | 5 | pause",
            "Intervall | Varv 1 av 2 | down | 20 | pause",
            "Vila | Sedan varv 2 av 2 | rest | 10 | pause",
            "Intervall | Varv 2 av 2 | down | 20 | pause",
            "Tiden är ute |  |  | - | stop"
        ]
    );
    assert!(v.glance.iter().all(|g| g.other.is_empty()));
    // a clock can be stopped when it is held
    let v = app.train_pause(7_000).unwrap().unwrap();
    assert_eq!(glances(&v), ["Intervall | Varv 1 av 2 | down | - | go"]);
    assert_eq!(v.glance[0].other, "stop");
}

#[test]
fn something_done_without_the_app() {
    let (mut app, _d) = gym();
    app.set_weight(DAY, Some(80.0)).unwrap();
    let mut d = app.session_draft(None, DAY).unwrap();
    d.minutes = 60;
    d.distance = Some(5.0);
    let id = app.save_session(&d).unwrap();
    let row = app.day(DAY).unwrap().training.remove(0);
    assert_eq!(
        (&*row.title, row.minutes, row.distance.as_deref()),
        ("Promenad", 60, Some("5 km"))
    );
    assert_eq!(row.kcal, Some(280.0));
    // changed: harder, and by another name
    let mut d = app.session_draft(Some(&id), DAY).unwrap();
    assert_eq!((&*d.title, d.distance, &*d.unit), ("", Some(5.0), "km"));
    d.activity = Some("other".into());
    d.title = "Gräva i trädgården".into();
    d.effort = "hard".into();
    app.save_session(&d).unwrap();
    let row = app.day(DAY).unwrap().training.remove(0);
    assert_eq!((&*row.title, row.kcal), ("Gräva i trädgården", Some(470.0)));
    assert_eq!(app.day(DAY).unwrap().training.len(), 1);
    d.minutes = 0;
    assert!(app.save_session(&d).is_err());

    // a workout of mine, with its sets
    let w = pull(&mut app, "Drag 1", "4-7");
    let mut d = app.session_draft(None, DAY).unwrap();
    d.activity = None;
    d.workout = Some(w.clone());
    d.minutes = 40;
    let id = app.save_session(&d).unwrap();
    let v = app.session(&id).unwrap();
    assert_eq!((&*v.title, v.sets, v.workout), ("Drag 1", 3, Some(w)));
}

#[test]
fn how_long_to_rest_is_ones_own() {
    let (mut app, _d) = gym();
    let t = app.rest_table().unwrap();
    assert_eq!((&*t[4].range, t[4].seconds), ("21+", 30));
    let time: Vec<_> = t.iter().filter(|r| r.count == "time").collect();
    assert_eq!(
        time.iter().map(|r| &*r.range).collect::<Vec<_>>(),
        ["1–10 s", "10–30 s", "30–60 s", "1–2 min", "2+ min"]
    );
    assert_eq!((&*t[10].count, &*t[10].range), ("distance", ""));
    let mut own: Vec<i64> = t.iter().map(|r| r.seconds).collect();
    (own[0], own[1], own[7], own[10]) = (240, 150, 75, 100);
    app.set_rests(&own).unwrap();
    assert_eq!(app.new_row("x/pull-up", 2, "sets").unwrap().auto_rest, 150);
    let mut r = app.new_row("x/pull-up", 2, "sets").unwrap();
    (r.count, r.aim) = ("time".into(), "30–60 s".into());
    assert_eq!(app.check_row(&r, "sets").unwrap().auto_rest, 75);
    (r.count, r.aim) = ("distance".into(), "400 m".into());
    assert_eq!(app.check_row(&r, "sets").unwrap().auto_rest, 100);
    assert!(app.set_rests(&[1, 2]).is_err());
}

#[test]
fn training_syncs_and_is_in_copies() {
    let (mut a, _da) = gym();
    let (mut b, db) = gym();
    let id = pull(&mut a, "Drag 1", "4-7");
    train(&mut a, &id, DAY, &[]);
    let file = db.0.join("copy.frisk");
    a.write_backup(&file).unwrap();
    // what is going on stays on the device
    a.start_training(None, DAY, 0).unwrap();
    b.merge_backup(&file).unwrap();
    assert_eq!(b.workout(&id).unwrap(), a.workout(&id).unwrap());
    assert_eq!(b.day(DAY).unwrap().training, a.day(DAY).unwrap().training);
    assert_eq!(b.training(0).unwrap(), None);
}

fn did(app: &mut App, activity: &str, day: &str, minutes: i64, effort: &str) {
    let mut d = app.session_draft(None, day).unwrap();
    d.activity = Some(activity.into());
    d.minutes = minutes;
    d.effort = effort.into();
    app.save_session(&d).unwrap();
}

#[test]
fn a_week_against_the_advice() {
    let (mut app, _d) = gym();
    // 2026-12-26 is a Saturday
    assert_eq!(app.day(DAY).unwrap().training_week, None);
    let w = pull(&mut app, "Drag 1", "4-7");
    train(&mut app, &w, "2026-12-22", &[]);
    train(&mut app, &w, "2026-12-22", &[]);
    did(&mut app, "walk", "2026-12-23", 40, "ok");
    did(&mut app, "walk", "2026-12-23", 40, "easy"); // doesn't raise the pulse
    did(&mut app, "run", "2026-12-24", 30, "ok"); // hard: twice
    did(&mut app, "yoga", "2026-12-25", 60, "ok");
    did(&mut app, "strength", "2026-12-26", 45, "ok");
    did(&mut app, "run", "2026-12-21", 10, "ok");
    did(&mut app, "run", "2026-12-20", 60, "ok"); // the week before
    let week = app.day(DAY).unwrap().training_week.unwrap();
    assert_eq!((week.minutes, week.minutes_goal), (120.0, 150.0));
    // twice on the same day is one day
    assert_eq!((week.strength, week.strength_goal), (2, 2));
    assert_eq!(week.sessions.len(), 8);
    // the Thursday knows only what had been done by then
    let then = app.day("2026-12-24").unwrap().training_week.unwrap();
    assert_eq!((then.minutes, then.strength), (120.0, 1));
    // long after, nothing is said
    assert_eq!(app.day("2027-03-01").unwrap().training_week, None);
    assert_eq!(app.last_trained().unwrap().as_deref(), Some(DAY));
}

#[test]
fn a_circuit_raises_the_pulse_and_is_strength_too() {
    let (mut app, _d) = gym();
    let round = BlockDraft {
        rounds: 4,
        rest: 60,
        ..part(
            &app,
            "rounds",
            &[("x/push-up", 1, "10"), ("x/air-squat", 1, "10")],
        )
    };
    let mut d = app.workout_draft(None).unwrap();
    d.name = "Cirkel".into();
    d.parts = vec![round];
    let id = app.save_workout(&d).unwrap();
    train(&mut app, &id, DAY, &[]);
    let w = app.day(DAY).unwrap().training_week.unwrap();
    // eight sets a minute apart
    assert_eq!((w.minutes, w.strength), (8.0, 1));
}

#[test]
fn how_the_training_goes() {
    let (mut app, _d) = gym();
    let w = pull(&mut app, "Drag 1", "4-7");
    train(
        &mut app,
        &w,
        "2026-12-01",
        &[(1, 5.0, None), (2, 4.0, None)],
    );
    train(
        &mut app,
        &w,
        "2026-12-15",
        &[(1, 7.0, None), (2, 6.0, None)],
    );
    did(&mut app, "walk", "2026-12-15", 30, "ok");
    let t = app.training_trends("2026-12-01", "2026-12-28").unwrap();
    assert_eq!((t.times, t.sets, t.weeks, t.weekly), (3, 6, 4.0, false));
    assert_eq!(t.by_minutes.len(), 28);
    assert_eq!(t.by_times[14].value, Some(2.0));
    // six sets of the back in four weeks; the biceps in the rows too, by half
    assert_eq!((&*t.muscles[0].name, t.muscles[0].sets), ("Rygg", 1.5));
    assert_eq!((&*t.muscles[1].name, t.muscles[1].sets), ("Biceps", 1.25));
    assert_eq!((&*t.groups[0].name, t.groups[0].sets), ("Drag", 1.5));
    let p = &t.progress[0];
    assert_eq!(
        (&*p.name, &*p.from, &*p.to, p.better),
        ("Pull-up", "5", "7", true)
    );
    assert!(!t.progress[1].better);
    // a year: by weeks
    let t = app.training_trends("2026-01-01", "2026-12-31").unwrap();
    assert!(t.weekly && t.by_times.len() == 53);
    assert!(app.training_trends("2026-01-01", "2020-01-01").is_err());

    // the exercise's own curve, from the first time; with a weight, once that is the way
    let e = app.exercise("x/pull-up").unwrap();
    let curve: Vec<f64> = e.ways[0].curve.iter().map(|c| c.value).collect();
    assert_eq!((&*e.ways[0].curve_of, curve), ("reps", vec![5.0, 7.0]));
    for (day, kg) in [
        ("2026-12-17", 5.0),
        ("2026-12-18", 10.0),
        ("2026-12-19", 12.5),
    ] {
        train(&mut app, &w, day, &[(1, 5.0, Some(kg))]);
    }
    let e = app.exercise("x/pull-up").unwrap();
    let curve: Vec<f64> = e.ways[0].curve.iter().map(|c| c.value).collect();
    assert_eq!(
        (&*e.ways[0].curve_of, curve),
        ("weight", vec![5.0, 10.0, 12.5])
    );
}

#[test]
fn a_workout_in_a_file() {
    let (mut a, da) = gym();
    let (mut b, _db) = gym();
    // one of my own with a photo, one of Frisk's changed, one as it is, and words
    let mut d = a.exercise_draft(None).unwrap();
    d.name = "Säck till axel".into();
    d.photos = vec![
        a.draft_photo(&[0, 200, 0, 255].repeat(20 * 10), 20, 10)
            .unwrap(),
    ];
    let own = a.save_exercise(&d).unwrap();
    let mut d = a.exercise_draft(Some("x/pull-up")).unwrap();
    d.name = "Räck".into();
    a.save_exercise(&d).unwrap();
    let mut d = a.workout_draft(None).unwrap();
    d.name = "Drag".into();
    d.note = "Med säck".into();
    d.groups = vec!["Drag".into(), "Över".into()];
    let mut work = part(
        &a,
        "sets",
        &[
            ("x/pull-up", 2, "4-7"),
            ("x/dips", 3, "8-12"),
            (&own, 2, "5"),
        ],
    );
    work.rows[2].weight = Some(20.0);
    work.rows.push(words(&a, "Flow", "5 min"));
    d.parts = vec![work];
    let id = a.save_workout(&d).unwrap();
    let file = da.0.join("Drag.frisk");
    a.share_workout(&id, &file).unwrap();

    // what one sees before taking it: what is new, and what it will be here
    let s = b.look_at_workout(&file).unwrap().unwrap();
    assert_eq!(
        (&*s.name, s.here, s.minutes),
        ("Drag", false, a.workout(&id).unwrap().minutes)
    );
    assert_eq!(s.exercises, ["Säck till axel"]);
    let rows: Vec<(&str, &str)> = s.parts[0]
        .rows
        .iter()
        .map(|r| (&*r.title, &*r.detail))
        .collect();
    let want = [
        ("Pull-up", "2 × 4–7 · vila 2 min"),
        ("Dips", "3 × 8–12 · vila 1:30"),
        ("Säck till axel", "2 × 5 · 20 kg · vila 2 min"),
        ("Flow", "5 min"),
    ];
    assert_eq!(rows, want);
    // it is not a recipe, nor a copy of everything
    assert!(b.look_at(&file).is_err());
    let here = b.add_shared_workout(&file).unwrap();
    let w = b.workout(&here).unwrap();
    let rows: Vec<(&str, &str)> = w.parts[0]
        .rows
        .iter()
        .map(|r| (&*r.title, &*r.detail))
        .collect();
    assert_eq!(rows, want);
    assert_eq!((w.groups.len(), &*w.note), (2, "Med säck"));
    assert_eq!(b.exercise(&own).unwrap().photos.len(), 1);
    // once more: another beside it, and no exercise twice
    let n = b.exercises().unwrap().count;
    b.add_shared_workout(&file).unwrap();
    assert_eq!(b.exercises().unwrap().count, n);
    assert_eq!(b.workouts().unwrap()[0].rows.len(), 2);
    // a recipe's file is not a workout's
    let other = da.0.join("copy.frisk");
    a.write_backup(&other).unwrap();
    assert_eq!(b.look_at_workout(&other).unwrap(), None);
}

/// Logs an exercise by itself, set by set.
fn alone(app: &mut App, row: &RowDraft, day: &str, did: &[SetValues]) -> TrainingSummary {
    let mut t = 1000;
    app.start_exercise(row, day, t).unwrap();
    for v in did {
        let i = app.training(t).unwrap().unwrap().now.unwrap().index;
        app.train_set(i, v, t).unwrap();
        t += 1000;
        app.train_done(t).unwrap();
        app.train_skip_rest(t).unwrap();
    }
    let s = app.training_summary(t).unwrap().unwrap();
    app.finish_training("", "ok", "", false, t).unwrap();
    s
}

fn held(seconds: f64) -> SetValues {
    SetValues {
        reps: None,
        seconds: Some(seconds),
        ..values(0.0, None)
    }
}

#[test]
fn how_an_exercise_is_done_belongs_to_where_it_is_used() {
    let (mut app, _d) = gym();
    let mut d = app.exercise_draft(None).unwrap();
    d.name = "Ringhäng".into();
    let id = app.save_exercise(&d).unwrap();
    // nothing is known: reps, and the usual ones
    let r = app.new_row(&id, 2, "sets").unwrap();
    assert_eq!((&*r.count, &*r.detail), ("reps", "2 × 8–12 · vila 1:30"));
    // counted in another way, with something to aim for that fits
    let hang = app.count_row(&r, "time", "sets").unwrap();
    assert_eq!(
        (&*hang.count, &*hang.detail),
        ("time", "2 × 30–60 s · vila 1 min")
    );
    assert_eq!(
        app.count_row(&r, "distance", "sets").unwrap().detail,
        "2 set · vila 1:30"
    );
    assert!(app.count_row(&r, "sheep", "sets").is_err());
    // in a workout it stays so, whatever else is done with it
    let hang = RowDraft {
        aim: "10–30 s".into(),
        ..hang
    };
    let w = app
        .save_workout(&WorkoutDraft {
            name: "Häng".into(),
            parts: vec![BlockDraft {
                rows: vec![hang],
                ..training::new_part()
            }],
            ..app.workout_draft(None).unwrap()
        })
        .unwrap();
    let line = |app: &App| app.workout(&w).unwrap().parts[0].rows[0].detail.clone();
    assert_eq!(line(&app), "2 × 10–30 s · vila 1:30");
    // never done: as in the workout it is in
    assert_eq!(app.new_row(&id, 5, "sets").unwrap().aim, "10–30 s");

    // done by itself, in reps and with a weight
    let row = RowDraft {
        aim: "5".into(),
        sides: true,
        sets: 3,
        ..app.count_row(&r, "reps", "sets").unwrap()
    };
    let kg = |reps| values(reps, Some(10.0));
    alone(&mut app, &row, DAY, &[kg(5.0), kg(5.0), kg(4.0)]);
    assert_eq!(app.day(DAY).unwrap().training[0].title, "Ringhäng");
    // the next time begins as the last one was
    let next = app.new_row(&id, 2, "sets").unwrap();
    assert_eq!(
        (next.sets, &*next.aim, &*next.count, next.sides),
        (3, "5", "reps", true)
    );
    assert_eq!(line(&app), "2 × 10–30 s · vila 1:30");
    // and counted in time, as in the workout
    assert_eq!(app.count_row(&next, "time", "sets").unwrap().aim, "10–30 s");
    // the weight is there to take up again
    let v = app.start_training(Some(&w), LATER, 0).unwrap();
    assert_eq!(
        (v.rows[0].weight, v.rows[0].sets[0].weight),
        (Some(10.0), None)
    );
    assert_eq!(v.rows[0].last, "");
    app.throw_training().unwrap();

    // seconds don't beat reps, nor are they a first best
    let long = app.count_row(&next, "time", "sets").unwrap();
    assert_eq!(alone(&mut app, &long, LATER, &[held(20.0)]).bests.len(), 0);
    let s = alone(&mut app, &long, "2026-12-29", &[held(25.0), held(15.0)]);
    assert_eq!(s.bests, ["Ringhäng: 25 s"]);
    let e = app.exercise(&id).unwrap();
    let ways: Vec<(&str, &str, usize)> = e
        .ways
        .iter()
        .map(|w| (&*w.count, &*w.best, w.curve.len()))
        .collect();
    assert_eq!(ways, [("time", "25 s", 2), ("reps", "10 kg × 5", 1)]);
    let t = app.training_trends(DAY, "2026-12-31").unwrap();
    assert_eq!((&*t.progress[0].from, &*t.progress[0].to), ("20 s", "25 s"));
}

#[test]
fn how_a_row_is_done_can_change_on_the_way() {
    let (mut app, _d) = gym();
    let id = pull(&mut app, "Drag 1", "4-7");
    app.start_training(Some(&id), DAY, 0).unwrap();
    app.train_done(1000).unwrap();
    app.train_set(1, &values(6.0, Some(10.0)), 1000).unwrap();
    app.train_done(2000).unwrap();
    app.train_skip_rest(2000).unwrap();
    // fewer reps in what is left, and one set more: the same row, with the weight on
    let r = app.train_row(1).unwrap().unwrap();
    assert_eq!((r.sets, &*r.aim, r.rest), (2, "4–7", None));
    let r = RowDraft {
        aim: "1–3".into(),
        sets: 3,
        ..r
    };
    let v = app.train_as(Some(1), &r, 3000).unwrap().unwrap();
    assert_eq!((v.rows.len(), v.rows[1].sets.len()), (3, 3));
    assert_eq!(texts(&v, 1), ["10 kg × 6", "10 kg × 1", "10 kg × 1"]);
    assert_eq!(&*v.now.unwrap().aim, "1–3");
    // the rows held instead: nothing of it is done, so it is still the same row
    let r = app.train_row(2).unwrap().unwrap();
    let r = app.count_row(&r, "time", "sets").unwrap();
    let v = app.train_as(Some(2), &r, 3000).unwrap().unwrap();
    assert_eq!((v.rows.len(), &*v.rows[2].sets[0].count), (3, "time"));
    // the pull-ups counted otherwise: what is done stays what it was
    let r = app.train_row(1).unwrap().unwrap();
    let r = app.count_row(&r, "time", "sets").unwrap();
    let v = app.train_as(Some(1), &r, 3000).unwrap().unwrap();
    assert_eq!(v.rows.len(), 4);
    assert_eq!(texts(&v, 1), ["10 kg × 6"]);
    assert_eq!((&*v.rows[2].title, v.rows[2].sets.len()), ("Pull-up", 2));
    // and one more, last
    let dips = RowDraft {
        aim: "20".into(),
        ..app.new_row("x/dips", 1, "sets").unwrap()
    };
    let v = app.train_as(None, &dips, 3000).unwrap().unwrap();
    assert_eq!(&*v.rows[4].title, "Dips");
    assert!(app.training_summary(3000).unwrap().unwrap().changed);
    app.finish_training("", "ok", "", true, 4000).unwrap();
    let w = app.workout(&id).unwrap();
    let rows: Vec<&str> = w.parts[1].rows.iter().map(|r| &*r.detail).collect();
    assert_eq!(
        rows,
        [
            "1 × 4–7 · vila 2 min",
            "2 × 30–60 s · vila 1 min",
            "1 × 30–60 s · vila 1 min",
            "1 × 20 · vila 1 min"
        ]
    );
}

#[test]
fn an_exercise_with_only_a_name_is_made_when_it_is_saved() {
    let (mut app, _d) = gym();
    let n = app.exercises().unwrap().count;
    let r = app.fresh_row(" Bärsgång ", 2, "sets").unwrap();
    assert_eq!(
        (&*r.title, &*r.detail),
        ("Bärsgång", "2 × 8–12 · vila 1:30")
    );
    let far = app.count_row(&r, "distance", "sets").unwrap();
    let far = RowDraft {
        aim: "20 m".into(),
        ..far
    };
    assert!(app.fresh_row(" ", 2, "sets").is_err());
    assert_eq!(app.exercises().unwrap().count, n);
    let workout = |app: &App, rows: Vec<RowDraft>| WorkoutDraft {
        name: "Nytt".into(),
        parts: vec![BlockDraft {
            rows,
            ..training::new_part()
        }],
        ..app.workout_draft(None).unwrap()
    };
    // twice in it, and one that is there already by that name: one new
    let up = app.fresh_row("pull-UP", 3, "sets").unwrap();
    let d = workout(&app, vec![far, r, up]);
    let w = app.save_workout(&d).unwrap();
    assert_eq!(app.exercises().unwrap().count, n + 1);
    let v = app.workout(&w).unwrap();
    let rows: Vec<(&str, &str)> = v.parts[0]
        .rows
        .iter()
        .map(|r| (&*r.title, &*r.detail))
        .collect();
    assert_eq!(
        rows,
        [
            ("Bärsgång", "2 × 20 m · vila 1:30"),
            ("Bärsgång", "2 × 8–12 · vila 1:30"),
            ("Pull-up", "3 × 8–12 · vila 1:30"),
        ]
    );
    assert_eq!(v.exercises, 2);
    // on the way too, and words
    app.start_training(None, DAY, 0).unwrap();
    let r = app.fresh_row("Klättervägg", 1, "sets").unwrap();
    app.train_as(None, &r, 0).unwrap();
    let flow = words(&app, "Flow", "5 min");
    let v = app.train_as(None, &flow, 0).unwrap().unwrap();
    assert_eq!((v.rows.len(), v.rows[1].exercise.as_ref()), (2, None));
    assert_eq!(app.exercises().unwrap().count, n + 2);
    app.train_done(1000).unwrap();
    app.finish_training("Vägg", "ok", "", true, 2000).unwrap();
    let hit = app.training_search("vägg").unwrap().workouts.remove(0);
    let v = app.workout(&hit.id).unwrap();
    let rows: Vec<&str> = v.parts[0].rows.iter().map(|r| &*r.title).collect();
    assert_eq!(rows, ["Klättervägg", "Flow"]);
}

#[test]
fn what_was_made_before_the_row_said_it_is_as_it_was() {
    let (mut app, _d) = gym();
    // an exercise held for a time, and a row that doesn't say so: as version 5 wrote them
    let mut d = app.exercise_draft(None).unwrap();
    d.name = "Tuck".into();
    let id = app.save_exercise(&d).unwrap();
    let set = |app: &mut App, table: &'static str, id: &str, f: Vec<(&'static str, Value)>| {
        app.store
            .write_changed(&[(table, id.to_string(), f)])
            .unwrap();
    };
    let old = vec![
        ("count", json!("time")),
        ("aim", json!("10-30")),
        ("body", json!(1)),
        ("sides", json!(1)),
    ];
    set(&mut app, "exercise", &id, old);
    let w = app
        .save_workout(&WorkoutDraft {
            name: "Gammalt".into(),
            parts: vec![BlockDraft {
                rows: vec![app.new_row(&id, 2, "sets").unwrap()],
                ..training::new_part()
            }],
            ..app.workout_draft(None).unwrap()
        })
        .unwrap();
    let row = app.workout_draft(Some(&w)).unwrap().parts[0].rows[0].clone();
    set(
        &mut app,
        "workout_row",
        row.id.as_ref().unwrap(),
        vec![("count", Value::Null)],
    );
    let line = |app: &App| app.workout(&w).unwrap().parts[0].rows[0].detail.clone();
    assert_eq!(line(&app), "2 × 10–30 s · per sida · vila 1:30");
    // changing what it is called changes nothing of that
    let mut d = app.exercise_draft(Some(&id)).unwrap();
    d.name = "Tuck front lever".into();
    app.save_exercise(&d).unwrap();
    assert_eq!(line(&app), "2 × 10–30 s · per sida · vila 1:30");
    // nor for one of Frisk's own
    let mut d = app.exercise_draft(Some("x/plank")).unwrap();
    d.name = "Planka".into();
    app.save_exercise(&d).unwrap();
    assert_eq!(app.new_row("x/plank", 1, "sets").unwrap().count, "time");
}

#[test]
fn how_far_is_kept_as_it_was_said() {
    let (mut app, _d) = gym();
    let mut d = app.session_draft(None, DAY).unwrap();
    assert_eq!((d.distance, &*d.unit), (None, "km"));
    (d.distance, d.unit) = (Some(3.0), "mi".into());
    let id = app.save_session(&d).unwrap();
    assert_eq!(
        app.session(&id).unwrap().distance.as_deref(),
        Some("3 eng. mil")
    );
    let back = app.session_draft(Some(&id), DAY).unwrap();
    assert_eq!((back.distance, &*back.unit), (Some(3.0), "mi"));
    // the next one begins with the same unit
    let mut d = app.session_draft(None, LATER).unwrap();
    assert_eq!((d.distance, &*d.unit), (None, "mi"));
    d.distance = Some(0.0);
    let none = app.save_session(&d).unwrap();
    assert_eq!(app.session(&none).unwrap().distance, None);
    d.distance = Some(1e9);
    assert!(app.save_session(&d).is_err());
    (d.distance, d.unit) = (Some(1.0), "ly".into());
    assert!(app.save_session(&d).is_err());
    assert_eq!(sessions::change_distance(5.0, "km", "m"), 5000.0);
    assert_eq!(sessions::distance_units().len(), 4);
}
