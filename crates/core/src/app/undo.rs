//! Taking things away at once, and putting them back ("Ångra"): the changes a removal
//! makes are remembered for as long as the app is open, whatever they were.

use crate::store::{Error, Replaced, Result};

use super::App;

/// How many removals can still be undone.
const KEPT: usize = 20;

#[derive(Default)]
pub(super) struct Undo {
    last: i64,
    done: Vec<(i64, Vec<Replaced>)>,
}

impl App {
    /// Takes something away; the number is what `undo` asks for. `kind`: recipe,
    /// grocery, place, dish, tool, list, collection, entry, list_item, collection_item,
    /// barcode, body (what was weighed and measured on a day), measure ("<day>/<kind>", also
    /// for the weight), exercise, workout, session, session_set; list_all and list_done: what is on
    /// a list, or ticked on it; exercise_changes: one of Frisk's own as it was again.
    pub fn take_away(&mut self, kind: &str, id: &str) -> Result<i64> {
        self.store.record();
        let done = match kind {
            "recipe" => self.delete_recipe(id),
            "grocery" => self.delete_grocery(id),
            "place" => self.delete_place(id),
            "dish" => self.delete_dish(id),
            "tool" => self.delete_tool(id),
            "list" => self.delete_list(id),
            "collection" => self.delete_collection(id),
            "entry" => self.delete_entry(id),
            "list_item" => self.remove_list_item(id),
            "list_all" => self.clear_list(id),
            "list_done" => self.clear_done(id),
            "collection_item" => self.remove_collection_item(id),
            "barcode" => self.unlink_barcode(id),
            "body" => self.forget_body(id),
            "measure" => self.forget_measure(id),
            "exercise" => self.delete_exercise(id),
            "exercise_changes" => self.reset_exercise(id),
            "workout" => self.delete_workout(id),
            "session" => self.delete_session(id),
            "session_set" => self.delete_set(id),
            _ => Err(Error::Bad(format!("nothing called {kind}"))),
        };
        let what = self.store.recorded();
        done?;
        self.undo.last += 1;
        self.undo.done.push((self.undo.last, what));
        if self.undo.done.len() > KEPT {
            self.undo.done.remove(0);
        }
        Ok(self.undo.last)
    }

    /// Puts back what was taken away. Once: a second time there is nothing left to do.
    pub fn undo(&mut self, number: i64) -> Result<()> {
        let Some(at) = self.undo.done.iter().position(|(n, _)| *n == number) else {
            return Ok(());
        };
        let (_, what) = self.undo.done.remove(at);
        self.store.take_back(&what)?;
        self.kitchen_changed();
        Ok(())
    }
}
