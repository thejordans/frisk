//! Browsing Recept: the filters, what each choice would show, and the order, also by a
//! value per serving (Food's home page and "Filtrera"). The rules are in
//! `food/browse.rs`; this gives them my recipes.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::log::grade_key;
use super::tips::color_key;
use super::view::*;
use super::{App, Result};
use crate::food::balance::{brings, points, recipe_facts};
use crate::food::browse::{
    BrowseCard, Filters, Sort, TIMES, counts, is_filtered, matches, sort_cards,
};
use crate::food::format::lang;
use crate::food::groceries::{
    Grocery, Suggestion, TreeNode, build_tree, grocery_path, path_of, suggest,
};
use crate::food::nutrients::{SORTABLE, fmt_amount, nutrient};
use crate::food::quality::{Grade, density, grade_of, is_treat, short_name};
use crate::food::recipe_nutrition::{NData, Picks, recipe_nutrition, summary};
use crate::food::shopping::{SECTIONS, name_key, section_order};
use crate::food::sv;

/// In any of my collections.
const SAVED: &str = "fav";
/// The ten latest, and the ten with the most stars.
const NEW: &str = "new";
const TOP: &str = "top";
/// How many a row on the first page has.
const ROW: usize = 10;
const QUICK: i64 = 30;

fn filters(f: &RecipeFilters) -> Filters {
    Filters {
        tags: f.tags.clone(),
        ing: f.ingredients.clone(),
        time: f.minutes.and_then(|m| u32::try_from(m).ok()),
        c: f.collection.clone(),
        q: name_key(&f.q),
        sort: Sort::parse(&f.sort).unwrap_or_default(),
    }
}

/// What a recipe can be sorted by, per serving.
pub fn sort_choices() -> SortChoices {
    let some = |keep: fn(&(&str, bool)) -> bool| {
        SORTABLE
            .iter()
            .filter(|s| keep(s))
            .map(|(k, _)| SortChoice {
                key: (*k).into(),
                name: short_name(k).into(),
            })
            .collect()
    };
    SortChoices {
        most: some(|(k, low)| !low || *k == "fat"),
        least: some(|(_, low)| *low),
    }
}

/// The library entries in a recipe, and in the recipes it uses.
fn add_groceries<'a>(
    data: &'a NData,
    recipe: &str,
    seen: &mut HashSet<&'a str>,
    out: &mut HashSet<&'a str>,
) {
    let Some((id, recipe)) = data.recipes.get_key_value(recipe) else {
        return;
    };
    if !seen.insert(id) {
        return;
    }
    for l in &recipe.lines {
        out.extend(l.grocery_id.as_deref());
        if let Some(sub) = &l.sub_recipe_id {
            add_groceries(data, sub, seen, out);
        }
    }
}

/// The recipes in "new" or "top", by where they are among all.
fn best(all: &[(RecipeCard, BrowseCard)], which: &str) -> Vec<usize> {
    let mut v: Vec<usize> = (0..all.len()).collect();
    if which == NEW {
        v.sort_by(|a, b| all[*b].1.created_at.cmp(&all[*a].1.created_at));
    } else {
        v.retain(|i| all[*i].0.stars.is_some());
        v.sort_by_key(|i| std::cmp::Reverse(all[*i].0.stars));
    }
    v.truncate(ROW);
    v
}

pub(super) fn flatten(
    nodes: Vec<TreeNode>,
    depth: i64,
    count: &dyn Fn(&str) -> i64,
    out: &mut Vec<IngredientChoice>,
) {
    for n in nodes {
        out.push(IngredientChoice {
            count: count(&n.item.id),
            id: n.item.id,
            name: n.item.name,
            depth,
        });
        flatten(n.children, depth + 1, count, out);
    }
}

impl App {
    /// Every recipe by title: its card, and what the filters look at.
    fn browse_cards(&mut self) -> Result<Vec<(RecipeCard, BrowseCard)>> {
        let picks = Picks {
            usual: self.usual()?,
            ..Default::default()
        };
        let track = self.track()?;
        let data = self.data()?;
        let library = self.groceries()?;
        let mut within: HashMap<String, Vec<String>> = HashMap::new();
        for (recipe, collection) in self.pairs(
            "SELECT DISTINCT i.recipe_id, i.collection_id FROM collection_item i JOIN collection c ON c.id = i.collection_id
             WHERE i.deleted = 0 AND c.deleted = 0 AND i.recipe_id IS NOT NULL",
        )? {
            within
                .entry(recipe)
                .or_insert_with(|| vec![SAVED.into()])
                .push(collection);
        }
        let created: HashMap<String, String> = self
            .pairs("SELECT id, coalesce(created_at, '') FROM recipe WHERE deleted = 0")?
            .into_iter()
            .collect();
        // an entry and everything it is under, looked up once
        let mut paths: HashMap<&str, Vec<&str>> = HashMap::new();
        let mut out = vec![];
        for mut card in self.recipe_cards()? {
            let mut own = HashSet::new();
            add_groceries(&data, &card.id, &mut HashSet::new(), &mut own);
            let mut ing: HashSet<&str> = HashSet::new();
            for id in own {
                // the key borrows from `data`, the path from `library`
                let path = paths.entry(id).or_insert_with(|| {
                    path_of(&library, id)
                        .iter()
                        .map(|g| g.id.as_str())
                        .collect()
                });
                ing.extend(path.iter());
            }
            let counted = recipe_nutrition(&data, &card.id, &picks);
            let sum = summary(&counted);
            let kcal = sum.as_ref().map(|s| s.kcal);
            card.saved = within.contains_key(&card.id);
            if sum.is_some() {
                let n = &counted.per_serving;
                card.kcal = kcal.filter(|_| track.kcal);
                card.treat = is_treat(n);
                card.grade = grade_of(density(n))
                    .filter(|g| matches!(g, Grade::Rich | Grade::Good))
                    .map_or(String::new(), grade_key);
                if track.points || track.balance {
                    let facts = recipe_facts(&data, &card.id, 1.0, &picks);
                    card.points = track.points.then(|| points(n, &facts.zero));
                    if track.balance {
                        card.colors = brings(&facts, n)
                            .colors
                            .into_iter()
                            .map(color_key)
                            .collect();
                    }
                }
            }
            let recipe = data.recipes.get(&card.id);
            let lines: Vec<&str> = recipe
                .iter()
                .flat_map(|r| &r.lines)
                .map(|l| l.name.as_str())
                .collect();
            // one that doesn't say how many it is for has no values per serving: the
            // whole pot would always be the most of everything
            let per_serving = sum.is_some() && recipe.is_some_and(|r| r.servings.is_some());
            let b = BrowseCard {
                id: card.id.clone(),
                title: card.title.clone(),
                tags: card.tags.clone(),
                ing: ing.into_iter().map(Into::into).collect(),
                in_: within.remove(&card.id).unwrap_or_default(),
                minutes: card.minutes.map(|m| m as f64),
                kcal,
                n: per_serving.then_some(counted.per_serving),
                rating_avg: card.stars.map(|s| s as f64),
                created_at: created.get(&card.id).cloned().unwrap_or_default(),
                search: format!("{} {} {}", card.title, card.tags.join(" "), lines.join(" "))
                    .to_lowercase(),
                ..Default::default()
            };
            out.push((card, b));
        }
        for name in [NEW, TOP] {
            for i in best(&out, name) {
                out[i].1.in_.push(name.into());
            }
        }
        Ok(out)
    }

    /// The first page: round pictures that filter, and rows of recipes.
    fn home(&self, all: &[(RecipeCard, BrowseCard)]) -> Result<Home> {
        let mut quick: Vec<usize> = (0..all.len())
            .filter(|i| all[*i].0.minutes.is_some_and(|m| m <= QUICK))
            .collect();
        quick.sort_by_key(|i| all[*i].0.minutes);
        let saved: Vec<usize> = (0..all.len()).filter(|i| all[*i].0.saved).collect();
        let (new, top) = (best(all, NEW), best(all, TOP));
        // each picture one no other has yet, so they don't look alike
        let mut used: HashSet<String> = HashSet::new();
        let mut photo = |list: &[usize]| {
            let photos = || list.iter().filter_map(|i| all[*i].0.photo.as_ref());
            let p = photos()
                .find(|p| !used.contains(&p.path))
                .or_else(|| photos().next())?;
            used.insert(p.path.clone());
            Some(p.clone())
        };
        let mut bubbles = vec![];
        for (kind, list) in [("quick", &quick), ("new", &new), (SAVED, &saved)] {
            if !list.is_empty() {
                bubbles.push(Bubble {
                    kind: kind.into(),
                    tag: String::new(),
                    count: list.len() as i64,
                    photo: photo(list),
                });
            }
        }
        let mut tags = self.recipe_tags()?;
        tags.sort_by(|a, b| sv::cmp(&a.tag, &b.tag));
        for t in tags {
            let list: Vec<usize> = (0..all.len())
                .filter(|i| all[*i].0.tags.contains(&t.tag))
                .collect();
            bubbles.push(Bubble {
                kind: "tag".into(),
                count: t.count,
                photo: photo(&list),
                tag: t.tag,
            });
        }
        let shelves = [(SAVED, saved), ("quick", quick), (TOP, top), (NEW, new)]
            .into_iter()
            .filter(|(_, list)| !list.is_empty())
            .map(|(kind, list)| Shelf {
                kind: kind.into(),
                cards: list.iter().take(ROW).map(|i| all[*i].0.clone()).collect(),
            })
            .collect();
        Ok(Home { bubbles, shelves })
    }

    /// Any recipe at all, or one in a category.
    pub fn random_recipe(&mut self, tag: Option<&str>) -> Result<Option<String>> {
        let ids: Vec<String> = self
            .recipe_cards()?
            .into_iter()
            .filter(|c| tag.is_none_or(|t| c.tags.iter().any(|x| x == t)))
            .map(|c| c.id)
            .collect();
        let at = (super::collections::chance() * ids.len() as f64) as usize;
        Ok(ids.into_iter().nth(at))
    }

    fn pairs(&self, sql: &str) -> Result<Vec<(String, String)>> {
        let mut st = self.store.conn().prepare_cached(sql)?;
        let v = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// The recipes matching every word typed (title, category or ingredient), by title.
    pub fn recipes(&mut self, q: &str) -> Result<Vec<RecipeCard>> {
        Ok(self
            .browse(&RecipeFilters {
                q: q.into(),
                ..Default::default()
            })?
            .cards)
    }

    /// Recept: the recipes that fit all the filters, in the order asked for.
    pub fn browse(&mut self, f: &RecipeFilters) -> Result<Browse> {
        let want = filters(f);
        let library = self.groceries()?;
        let both = self.browse_cards()?;
        let home = (!is_filtered(&want))
            .then(|| self.home(&both))
            .transpose()?;
        let (cards, all): (Vec<_>, Vec<_>) = both.into_iter().unzip();

        let tag_count = counts(&all, &want, |c| c.tags.clone());
        let mut tags = self.recipe_tags()?;
        for t in &mut tags {
            t.count = tag_count.get(&t.tag).copied().unwrap_or(0) as i64;
        }
        // one picked that no recipe has any more can still be taken away
        for t in &f.tags {
            if !tags.iter().any(|x| x.tag == *t) {
                tags.push(TagCount {
                    tag: t.clone(),
                    count: 0,
                });
            }
        }
        tags.retain(|t| t.count > 0 || f.tags.contains(&t.tag));

        // typed "bönor": the ingredient too, which also finds the kidney beans
        let ing_count = counts(
            &all,
            &Filters {
                q: String::new(),
                ..want.clone()
            },
            |c| c.ing.clone(),
        );
        let hints = self.hints(&f.q, &want, &library, &ing_count, &cards)?;

        let ingredients = want
            .ing
            .iter()
            .map(|id| FilterChoice {
                name: library
                    .iter()
                    .find(|g| g.id == *id)
                    .map(|g| g.name.clone())
                    .unwrap_or_default(),
                count: ing_count.get(id).copied().unwrap_or(0) as i64,
                id: id.clone(),
            })
            .collect();
        let collection = match want.c.as_deref() {
            None | Some(SAVED | NEW | TOP) => None,
            Some(id) => self.one("SELECT name FROM collection WHERE id = ?1", [id])?,
        };

        let shown: Vec<BrowseCard> = all.into_iter().filter(|c| matches(c, &want)).collect();
        let by = want.sort.nutrient();
        let mut cards: HashMap<String, RecipeCard> =
            cards.into_iter().map(|c| (c.id.clone(), c)).collect();
        let cards = sort_cards(&shown, &want.sort)
            .into_iter()
            .filter_map(|b| {
                let mut c = cards.remove(&b.id)?;
                // kcal is on the card as it is
                c.value = by
                    .filter(|(k, _)| *k != "kcal")
                    .and_then(|(k, _)| Some((k, *b.n.as_ref()?.get(k)?)))
                    .map(|(k, v)| {
                        let unit = nutrient(k).map_or("", |n| n.unit);
                        format!("{} {unit} {}", fmt_amount(v, lang()), short_name(k))
                    });
                Some(c)
            })
            .collect();
        Ok(Browse {
            cards,
            tags,
            hints,
            ingredients,
            collection,
            sort_name: by.map(|(k, _)| short_name(k).into()),
            home,
        })
    }

    /// What is called what is typed: categories, ingredients some recipe has, recipes.
    fn hints(
        &self,
        q: &str,
        want: &Filters,
        library: &[Grocery],
        ing_count: &BTreeMap<String, usize>,
        cards: &[RecipeCard],
    ) -> Result<Vec<SearchHint>> {
        let k = name_key(q);
        if k.is_empty() {
            return Ok(vec![]);
        }
        let hint = |kind: &str, id: String, name: String, path: String| SearchHint {
            kind: kind.into(),
            id,
            name,
            path,
        };
        let mut out: Vec<SearchHint> = self
            .recipe_tags()?
            .into_iter()
            .filter(|t| !want.tags.contains(&t.tag) && name_key(&t.tag).contains(&k))
            .take(3)
            .map(|t| hint("tag", t.tag.clone(), t.tag, String::new()))
            .collect();
        let offered: Vec<Grocery> = library
            .iter()
            .filter(|g| ing_count.contains_key(&g.id) && !want.ing.contains(&g.id))
            .cloned()
            .collect();
        out.extend(
            suggest(q, &offered, &[], 5)
                .into_iter()
                .filter_map(|s| match s {
                    Suggestion::Grocery { grocery, .. } => Some(hint(
                        "grocery",
                        grocery.id.clone(),
                        grocery.name.clone(),
                        grocery_path(library, &grocery),
                    )),
                    Suggestion::Recipe { .. } => None,
                }),
        );
        out.extend(
            cards
                .iter()
                .filter(|c| name_key(&c.title).contains(&k))
                .take(4)
                .map(|c| hint("recipe", c.id.clone(), c.title.clone(), String::new())),
        );
        Ok(out)
    }

    /// "Filtrera": every choice, with how many recipes it would show together with the
    /// filters there are. `q` finds among the ingredients.
    pub fn filter_choices(
        &mut self,
        f: &RecipeFilters,
        q: &str,
        today: &str,
    ) -> Result<FilterChoices> {
        let want = filters(f);
        let library = self.groceries()?;
        let all: Vec<BrowseCard> = self.browse_cards()?.into_iter().map(|c| c.1).collect();

        let tag_count = counts(&all, &want, |c| c.tags.clone());
        let tags = self
            .recipe_tags()?
            .into_iter()
            .map(|t| FilterChoice {
                count: tag_count.get(&t.tag).copied().unwrap_or(0) as i64,
                id: t.tag.clone(),
                name: t.tag,
            })
            .collect();

        let no_time = Filters {
            time: None,
            ..want.clone()
        };
        let minutes = TIMES
            .iter()
            .map(|t| {
                let f = Filters {
                    time: Some(*t),
                    ..no_time.clone()
                };
                TimeChoice {
                    minutes: i64::from(*t),
                    count: all.iter().filter(|c| matches(c, &f)).count() as i64,
                }
            })
            .collect();

        let in_count = counts(
            &all,
            &Filters {
                c: None,
                ..want.clone()
            },
            |c| c.in_.clone(),
        );
        let n = |id: &str| in_count.get(id).copied().unwrap_or(0) as i64;
        let collections = self
            .collections(today, None)?
            .into_iter()
            .map(|c| FilterChoice {
                count: n(&c.id),
                id: c.id,
                name: c.name,
            })
            .collect();

        let ing_count = counts(&all, &want, |c| c.ing.clone());
        let ing_n = |id: &str| ing_count.get(id).copied().unwrap_or(0) as i64;
        // only what still leaves some recipe
        let mut used: Vec<Grocery> = library
            .iter()
            .filter(|g| ing_count.contains_key(&g.id) || want.ing.contains(&g.id))
            .cloned()
            .collect();
        let mut ingredients = vec![];
        if q.trim().is_empty() {
            for (i, (name, _)) in SECTIONS.iter().enumerate() {
                let (here, rest) = used
                    .into_iter()
                    .partition(|g| section_order(Some(&g.shop_section)) == i);
                used = rest;
                let mut choices = vec![];
                flatten(build_tree(&here), 0, &ing_n, &mut choices);
                if !choices.is_empty() {
                    ingredients.push(ChoiceSection {
                        name: (*name).into(),
                        choices,
                    });
                }
            }
        } else {
            let choices: Vec<_> = suggest(q, &used, &[], 30)
                .into_iter()
                .filter_map(|s| match s {
                    Suggestion::Grocery { grocery, .. } => Some(IngredientChoice {
                        count: ing_n(&grocery.id),
                        id: grocery.id,
                        name: grocery.name,
                        depth: 0,
                    }),
                    Suggestion::Recipe { .. } => None,
                })
                .collect();
            if !choices.is_empty() {
                ingredients.push(ChoiceSection {
                    name: String::new(),
                    choices,
                });
            }
        }
        Ok(FilterChoices {
            shown: all.iter().filter(|c| matches(c, &want)).count() as i64,
            tags,
            minutes,
            all: {
                let f = Filters {
                    c: None,
                    time: None,
                    ..want.clone()
                };
                all.iter().filter(|c| matches(c, &f)).count() as i64
            },
            special: [NEW, TOP, SAVED]
                .into_iter()
                .map(|id| FilterChoice {
                    id: id.into(),
                    name: String::new(),
                    count: n(id),
                })
                .filter(|c| c.count > 0 || want.c.as_ref() == Some(&c.id))
                .collect(),
            collections,
            ingredients,
        })
    }
}
