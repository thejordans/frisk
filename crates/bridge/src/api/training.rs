//! Träning: exercises, workouts, doing them, and what has been done. Times are milliseconds
//! since 1970, told by the app.

use anyhow::Result;
pub use frisk_core::app::view::*;

use super::app::with;

// ---- exercises
pub fn exercises() -> Result<ExerciseList> {
    with(|a| a.exercises())
}
/// `near`: those most like this one first, to swap it for.
pub fn find_exercises(q: String, near: Option<String>) -> Result<Vec<ExerciseRow>> {
    with(|a| a.find_exercises(&q, near.as_deref()))
}
pub fn training_search(q: String) -> Result<TrainingSearch> {
    with(|a| a.training_search(&q))
}
pub fn exercise_choices() -> Result<ExerciseChoices> {
    with(|a| a.exercise_choices())
}
pub fn exercise(id: String) -> Result<ExerciseView> {
    with(|a| a.exercise(&id))
}
pub fn exercise_draft(id: Option<String>) -> Result<ExerciseDraft> {
    with(|a| a.exercise_draft(id.as_deref()))
}
pub fn save_exercise(draft: ExerciseDraft) -> Result<String> {
    with(|a| a.save_exercise(&draft))
}

// ---- workouts
pub fn workouts() -> Result<Vec<WorkoutGroup>> {
    with(|a| a.workouts())
}
pub fn workout(id: String) -> Result<WorkoutView> {
    with(|a| a.workout(&id))
}
pub fn workout_draft(id: Option<String>) -> Result<WorkoutDraft> {
    with(|a| a.workout_draft(id.as_deref()))
}
pub fn save_workout(draft: WorkoutDraft) -> Result<String> {
    with(|a| a.save_workout(&draft))
}
pub fn copy_workout(id: String) -> Result<String> {
    with(|a| a.copy_workout(&id))
}
pub fn order_workouts(ids: Vec<String>) -> Result<()> {
    with(|a| a.order_workouts(&ids))
}
#[flutter_rust_bridge::frb(sync)]
pub fn new_part() -> BlockDraft {
    frisk_core::app::training::new_part()
}
/// A row for an exercise as one would begin, with as many sets as the row before it.
pub fn new_row(exercise: String, sets: i64, mode: String) -> Result<RowDraft> {
    with(|a| a.new_row(&exercise, sets, &mode))
}
/// The first row for an exercise that isn't there yet: it is made when the row is saved.
pub fn fresh_row(name: String, sets: i64, mode: String) -> Result<RowDraft> {
    with(|a| a.fresh_row(&name, sets, &mode))
}
/// The row counted in another way (reps | time | distance), with what one then usually aims for.
pub fn count_row(row: RowDraft, count: String, mode: String) -> Result<RowDraft> {
    with(|a| a.count_row(&row, &count, &mode))
}
/// The row as it is after a change, or what is wrong with it.
pub fn check_row(row: RowDraft, mode: String) -> Result<RowDraft> {
    with(|a| a.check_row(&row, &mode))
}
/// "3 varv", "Så många varv du hinner på 12 min"; empty when done set by set.
#[flutter_rust_bridge::frb(sync)]
pub fn part_words(block: BlockDraft) -> String {
    frisk_core::app::training::part_words(&block)
}
pub fn rest_table() -> Result<Vec<RestView>> {
    with(|a| a.rest_table())
}
pub fn set_rests(seconds: Vec<i32>) -> Result<()> {
    let seconds: Vec<i64> = seconds.into_iter().map(i64::from).collect();
    with(|a| a.set_rests(&seconds))
}

// ---- doing one
pub fn start_training(workout: Option<String>, day: String, now: i64) -> Result<TrainingView> {
    with(|a| a.start_training(workout.as_deref(), &day, now))
}
/// One exercise by itself, done as the row says.
pub fn start_exercise(row: RowDraft, day: String, now: i64) -> Result<TrainingView> {
    with(|a| a.start_exercise(&row, &day, now))
}
/// down | up | intervals. `rounds`: 0 for intervals until one stops.
pub fn start_timer(
    kind: String,
    seconds: i64,
    rest: i64,
    rounds: i64,
    now: i64,
) -> Result<TrainingView> {
    with(|a| a.start_timer(&kind, seconds, rest, rounds, now))
}
/// What is going on, with what has happened by itself.
pub fn training(now: i64) -> Result<Option<TrainingView>> {
    with(|a| a.training(now))
}
pub fn train_done(now: i64) -> Result<Option<TrainingView>> {
    with(|a| a.train_done(now))
}
pub fn train_clock(now: i64) -> Result<Option<TrainingView>> {
    with(|a| a.train_clock(now))
}
pub fn train_skip_rest(now: i64) -> Result<Option<TrainingView>> {
    with(|a| a.train_skip_rest(now))
}
pub fn train_add_rest(seconds: i64, now: i64) -> Result<Option<TrainingView>> {
    with(|a| a.train_add_rest(seconds, now))
}
pub fn train_pause(now: i64) -> Result<Option<TrainingView>> {
    with(|a| a.train_pause(now))
}
pub fn train_jump(index: i64, now: i64) -> Result<Option<TrainingView>> {
    with(|a| a.train_jump(index, now))
}
pub fn train_set(index: i64, values: SetValues, now: i64) -> Result<Option<TrainingView>> {
    with(|a| a.train_set(index, &values, now))
}
pub fn train_skip(group: i64, now: i64) -> Result<Option<TrainingView>> {
    with(|a| a.train_skip(group, now))
}
pub fn train_sets(group: i64, more: bool, now: i64) -> Result<Option<TrainingView>> {
    with(|a| a.train_sets(group, more, now))
}
/// Another exercise for what is left of a row, or (without one) one more, last.
pub fn train_exercise(
    group: Option<i64>,
    exercise: String,
    now: i64,
) -> Result<Option<TrainingView>> {
    with(|a| a.train_exercise(group, &exercise, now))
}
/// How a row of the workout going on is done, to change it.
pub fn train_row(group: i64) -> Result<Option<RowDraft>> {
    with(|a| a.train_row(group))
}
/// What is left of a row done in another way, or (without one) one more exercise, last.
pub fn train_as(group: Option<i64>, row: RowDraft, now: i64) -> Result<Option<TrainingView>> {
    with(|a| a.train_as(group, &row, now))
}
pub fn training_summary(now: i64) -> Result<Option<TrainingSummary>> {
    with(|a| a.training_summary(now))
}
pub fn finish_training(
    title: String,
    effort: String,
    note: String,
    keep: bool,
    now: i64,
) -> Result<Option<String>> {
    with(|a| a.finish_training(&title, &effort, &note, keep, now))
}
pub fn throw_training() -> Result<()> {
    with(|a| a.throw_training())
}

// ---- what has been done
pub fn activities() -> Result<Vec<ActivityView>> {
    with(|a| Ok(a.activities()))
}
/// m, km, mil, miles: what a distance can be written in.
#[flutter_rust_bridge::frb(sync)]
pub fn distance_units() -> Vec<KeyName> {
    frisk_core::app::sessions::distance_units()
}
/// A distance written in one unit, in another.
#[flutter_rust_bridge::frb(sync)]
pub fn change_distance(value: f64, from: String, to: String) -> f64 {
    frisk_core::app::sessions::change_distance(value, &from, &to)
}
pub fn session(id: String) -> Result<SessionView> {
    with(|a| a.session(&id))
}
pub fn session_draft(id: Option<String>, day: String) -> Result<SessionDraft> {
    with(|a| a.session_draft(id.as_deref(), &day))
}
pub fn save_session(draft: SessionDraft) -> Result<String> {
    with(|a| a.save_session(&draft))
}
pub fn change_set(id: String, values: SetValues) -> Result<()> {
    with(|a| a.change_set(&id, &values))
}

// ---- how it goes
pub fn training_trends(from: String, to: String) -> Result<TrainingTrends> {
    with(|a| a.training_trends(&from, &to))
}
/// The day trained last, for the reminder.
pub fn last_trained() -> Result<Option<String>> {
    with(|a| a.last_trained())
}
/// A written time of day, in minutes after midnight: "17", "7:30", "18.45".
#[flutter_rust_bridge::frb(sync)]
pub fn time_of_day(text: String) -> Option<i64> {
    frisk_core::training::reminder::time_of_day(&text)
}

// ---- a workout in a file
pub fn share_workout(id: String, path: String) -> Result<()> {
    with(|a| a.share_workout(&id, path))
}
/// The workout in a file, before adding it. None: another kind of file.
pub fn look_at_workout(path: String) -> Result<Option<SharedWorkout>> {
    with(|a| a.look_at_workout(path))
}
pub fn add_shared_workout(path: String) -> Result<String> {
    with(|a| a.add_shared_workout(path))
}
