//! Devices that talk to each other directly (`frisk_net` carries the messages): who may
//! ask what, and the answers.
//!
//! - **One's own** devices get everything: the changes the other lacks, and photos.
//! - **Someone else's** (a friend's) get the shopping lists and collections shared with
//!   them and nothing more. There what is sent is not changes but how the list is: each
//!   field with its clock. A newer one is taken as a change made here with the clock it
//!   had, so it goes on to one's own other devices like any change, and doesn't come back
//!   as news. The recipes in a shared collection are fetched by who lacks them, as files
//!   (`share`): once, as they are then.
//! - Anyone else is refused, unless they have the secret of an invitation shown here.
//!
//! A device is known by its key (`node`), which the connection proves.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::view::{Contact, FriendView, LinkView, PeersView};
use super::{App, json as parse_json, now};
use crate::store::{Error, Fields, Op, Result, RowFields, Version, new_id, schema::MIGRATIONS};

/// Of the messages; one that differs is not talked to.
pub const PROTOCOL: u32 = 1;
/// Changes in one message.
const PAGE: usize = 4000;
/// How long an invitation holds.
const INVITED: Duration = Duration::from_secs(15 * 60);
const MAX_ROWS: usize = 3000;
const MAX_SHARED: usize = 400;
const MAX_DEVICES: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// One of my devices.
    Own,
    /// Someone else.
    Friend,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Known {
    pub node: String,
    pub name: String,
}

/// A list or a collection as it is: its rows, each field with its clock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SharedState {
    /// list | collection
    pub tbl: String,
    pub id: String,
    pub rows: Vec<RowState>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RowState {
    pub tbl: String,
    pub id: String,
    /// column, clock, value
    pub fields: Vec<(String, String, Value)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Ask {
    /// With the secret from an invitation. `who`: the person, `me`: their devices.
    Pair {
        secret: String,
        kind: Kind,
        who: String,
        me: Vec<Known>,
        addr: Option<String>,
    },
    Hello {
        protocol: u32,
        schema: usize,
        me: Vec<Known>,
        addr: Option<String>,
    },
    /// The clock of a device's change number `seq`.
    Stamp { device: String, seq: i64 },
    /// Changes the asker lacks.
    Give { have: Version },
    /// Changes for the one asked.
    Take { ops: Vec<Op> },
    /// Which photos the one asked lacks.
    Missing,
    /// A photo, in the body of the answer.
    Photo { hash: String },
    /// A photo, in the body.
    Keep { hash: String },
    /// What is shared, as the asker has it.
    Shared { all: Vec<SharedState> },
    /// A recipe in a shared collection, as a file in the body of the answer.
    Recipe { id: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Say {
    Paired {
        who: String,
        me: Vec<Known>,
    },
    Hello {
        protocol: u32,
        schema: usize,
        device: String,
        have: Version,
    },
    Stamp(Option<String>),
    Ops(Vec<Op>),
    Have(Version),
    Hashes(Vec<String>),
    Photo,
    Shared(Vec<SharedState>),
    Recipe,
    Done,
    No(String),
}

pub(super) struct Invitation {
    secret: String,
    kind: Kind,
    until: Instant,
}

/// Something that can be shared, and which of its fields are. Not whether I have removed
/// it: that is between me and my devices. Nor which ingredient of mine an item is.
struct Sort {
    tbl: &'static str,
    cols: &'static [&'static str],
    /// The tables of its rows, which say in `of` whose they are.
    of: &'static str,
    rows: &'static [(&'static str, &'static [&'static str])],
    /// With whom.
    share: &'static str,
}

const SORTS: [Sort; 2] = [
    Sort {
        tbl: "list",
        cols: &["name"],
        of: "list_id",
        rows: &[
            (
                "list_item",
                &[
                    "deleted", "name", "quantity", "unit", "section", "checked", "position",
                ],
            ),
            ("list_choice", &["deleted", "recipe", "options"]),
        ],
        share: "shared_list",
    },
    Sort {
        tbl: "collection",
        cols: &["name", "by_day", "week"],
        of: "collection_id",
        rows: &[(
            "collection_item",
            &[
                "deleted",
                "recipe_id",
                "title",
                "weekday",
                "servings",
                "position",
            ],
        )],
        share: "shared_collection",
    },
];

fn sort(tbl: &str) -> Option<&'static Sort> {
    SORTS.iter().find(|s| s.tbl == tbl)
}

/// Is a value one that can be in the column?
fn sane(col: &str, v: &Value) -> bool {
    match col {
        "deleted" | "checked" | "by_day" => matches!(v.as_i64(), Some(0 | 1)),
        _ if v.is_null() => true,
        "quantity" | "position" => v.as_f64().is_some_and(f64::is_finite),
        "servings" => v.as_f64().is_some_and(|n| n.is_finite() && n > 0.0),
        "weekday" => matches!(v.as_i64(), Some(1..=7)),
        "week" => v.as_str().is_some_and(crate::food::week::is_week),
        "recipe_id" => v.as_str().is_some_and(is_row_id),
        "options" => v.as_str().is_some_and(|s| s.len() < 50_000),
        _ => v.as_str().is_some_and(|s| s.len() < 1000),
    }
}

fn bad(what: &str) -> Error {
    Error::Bad(what.into())
}

fn is_node(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_row_id(s: &str) -> bool {
    (8..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn tidy(v: Vec<Known>) -> Vec<Known> {
    v.into_iter()
        .filter(|k| is_node(&k.node))
        .take(MAX_DEVICES)
        .map(|k| Known {
            node: k.node,
            name: k.name.trim().chars().take(60).collect(),
        })
        .collect()
}

impl App {
    // ------------------------------------------------------------ who I know

    fn own_devices(&self) -> Result<Vec<Known>> {
        let mut st = self
            .store
            .conn()
            .prepare_cached("SELECT id, name FROM own_device WHERE deleted = 0 ORDER BY id")?;
        let v = st
            .query_map([], |r| {
                Ok(Known {
                    node: r.get(0)?,
                    name: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// (id, name, their devices)
    fn friends(&self) -> Result<Vec<(String, String, Vec<Known>)>> {
        let mut st = self
            .store
            .conn()
            .prepare_cached("SELECT id, name, devices FROM friend WHERE deleted = 0 ORDER BY id")?;
        let v = st
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    parse_json(r.get(2)?).unwrap_or_default(),
                ))
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    fn friend_of(&self, node: &str) -> Result<Option<(String, String, Vec<Known>)>> {
        Ok(self
            .friends()?
            .into_iter()
            .find(|f| f.2.iter().any(|d| d.node == node)))
    }

    fn is_own(&self, node: &str) -> Result<bool> {
        Ok(self.own_devices()?.iter().any(|d| d.node == node))
    }

    /// Everyone to talk to from here: `me` is this device's key.
    pub fn contacts(&self, me: &str) -> Result<Vec<Contact>> {
        let mut out = vec![];
        let own = self.own_devices()?;
        // one that my other devices have removed talks to nobody
        if !own.is_empty() && !own.iter().any(|d| d.node == me) {
            return Ok(out);
        }
        let mut add = |k: Known, own: bool| -> Result<()> {
            if k.node != me {
                out.push(Contact {
                    addr: self.store.note(&format!("addr.{}", k.node))?,
                    met: self.store.note(&format!("met.{}", k.node))?,
                    node: k.node,
                    name: k.name,
                    own,
                });
            }
            Ok(())
        };
        for k in own {
            add(k, true)?;
        }
        for f in self.friends()? {
            for k in f.2 {
                add(k, false)?;
            }
        }
        Ok(out)
    }

    pub fn peers_view(&self, me: &str) -> Result<PeersView> {
        let contacts = self.contacts(me)?;
        let met = |nodes: &[Known]| {
            contacts
                .iter()
                .filter(|c| nodes.iter().any(|n| n.node == c.node))
                .filter_map(|c| c.met.clone())
                .max()
        };
        Ok(PeersView {
            my_name: self
                .one("SELECT name FROM profile WHERE id = 'profile'", [])?
                .unwrap_or_default(),
            removed: self
                .one::<i64>("SELECT deleted FROM own_device WHERE id = ?1", [me])?
                .is_some_and(|d| d == 1),
            devices: contacts.iter().filter(|c| c.own).cloned().collect(),
            friends: self
                .friends()?
                .into_iter()
                .map(|(id, name, devices)| {
                    Ok(FriendView {
                        met: met(&devices),
                        shares: SORTS
                            .iter()
                            .map(|s| Ok(self.shared_ids(s, &id)?.into_iter().map(|l| l.title)))
                            .collect::<Result<Vec<_>>>()?
                            .into_iter()
                            .flatten()
                            .collect(),
                        id,
                        name,
                    })
                })
                .collect::<Result<_>>()?,
        })
    }

    pub fn set_my_name(&mut self, name: &str) -> Result<()> {
        let name: String = name.trim().chars().take(60).collect();
        self.store.write_changed(&[(
            "profile",
            "profile".into(),
            vec![("deleted", json!(0)), ("name", super::text(&name))],
        )])
    }

    pub fn rename_friend(&mut self, id: &str, name: &str) -> Result<()> {
        self.must_exist("friend", id)?;
        let name = name.trim();
        if name.is_empty() {
            return Err(bad("name"));
        }
        self.store.write("friend", id, &[("name", json!(name))])
    }

    /// No longer talks to them. Lists shared stay with both, each their own.
    pub fn remove_friend(&mut self, id: &str) -> Result<()> {
        self.must_exist("friend", id)?;
        let mut rows: Vec<Fields> = vec![("friend", id.into(), vec![("deleted", json!(1))])];
        for s in &SORTS {
            for l in self.shared_ids(s, id)? {
                rows.push((
                    s.share,
                    format!("{}/{id}", l.id),
                    vec![("deleted", json!(1))],
                ));
            }
        }
        self.store.write_changed(&rows)
    }

    /// One of my devices is lost or given away: the others stop talking to it.
    pub fn remove_device(&mut self, node: &str) -> Result<()> {
        self.must_exist("own_device", node)?;
        self.store.delete("own_device", node)
    }

    // ------------------------------------------------------------ meeting

    /// Shown here for someone to read: their first message must have the secret.
    pub fn invite(&mut self, kind: Kind) -> String {
        let secret = uuid::Uuid::new_v4().simple().to_string();
        self.invitations.retain(|i| i.until > Instant::now());
        self.invitations.push(Invitation {
            secret: secret.clone(),
            kind,
            until: Instant::now() + INVITED,
        });
        secret
    }

    /// Me as others see me: the person's name, and the devices to know.
    pub fn introduce(&self, kind: Kind, me: &Known) -> Result<(String, Vec<Known>)> {
        let who: Option<String> = self.one("SELECT name FROM profile WHERE id = 'profile'", [])?;
        let mut mine = self.own_devices()?;
        if !mine.iter().any(|d| d.node == me.node) {
            mine.push(me.clone());
        }
        Ok((
            match kind {
                Kind::Own => me.name.clone(),
                Kind::Friend => who.unwrap_or_else(|| me.name.clone()),
            },
            mine,
        ))
    }

    /// Remembers who was just met, on either side.
    pub fn met(
        &mut self,
        me: &Known,
        node: &str,
        kind: Kind,
        who: &str,
        theirs: Vec<Known>,
    ) -> Result<()> {
        if node == me.node {
            return Err(bad("oneself"));
        }
        let mut theirs = tidy(theirs);
        if !theirs.iter().any(|d| d.node == node) {
            return Err(bad("not a device"));
        }
        let who: String = who.trim().chars().take(60).collect();
        let friend = self.friend_of(node)?;
        let rows: Vec<Fields> = match kind {
            Kind::Own => {
                if friend.is_some() {
                    return Err(bad("known_otherwise"));
                }
                theirs.push(me.clone());
                theirs
                    .into_iter()
                    .map(|d| {
                        (
                            "own_device",
                            d.node,
                            vec![("deleted", json!(0)), ("name", json!(d.name))],
                        )
                    })
                    .collect()
            }
            Kind::Friend => {
                if self.is_own(node)? {
                    return Err(bad("known_otherwise"));
                }
                let id = friend.map_or_else(new_id, |f| f.0);
                vec![(
                    "friend",
                    id,
                    vec![
                        ("deleted", json!(0)),
                        ("name", json!(who)),
                        ("devices", json!(theirs)),
                    ],
                )]
            }
        };
        self.store.write_changed(&rows)
    }

    /// Notes that a device was talked to, and where it was. Not data: this device's own.
    pub fn talked(&mut self, node: &str, addr: Option<&str>) -> Result<()> {
        self.store.set_note(&format!("met.{node}"), Some(&now()))?;
        if let Some(a) = addr.filter(|a| a.len() < 4000) {
            self.store.set_note(&format!("addr.{node}"), Some(a))?;
        }
        Ok(())
    }

    // ------------------------------------------------------------ answering

    /// What another device asked; `body` is a photo or nothing. The second is whether
    /// anything here changed.
    pub fn answer(
        &mut self,
        me: &Known,
        node: &str,
        ask: Ask,
        body: &[u8],
    ) -> (Say, Vec<u8>, bool) {
        match self.answer_or(me, node, ask, body) {
            Ok(a) => a,
            Err(Error::Bad(why)) => (Say::No(why), vec![], false),
            // what is wrong here is nobody else's business
            Err(_) => (Say::No("trouble".into()), vec![], false),
        }
    }

    fn answer_or(
        &mut self,
        me: &Known,
        node: &str,
        ask: Ask,
        body: &[u8],
    ) -> Result<(Say, Vec<u8>, bool)> {
        if let Ask::Pair {
            secret,
            kind,
            who,
            me: theirs,
            addr,
        } = ask
        {
            let now = Instant::now();
            let i = self
                .invitations
                .iter()
                .position(|i| i.secret == secret && i.kind == kind && i.until > now)
                .ok_or_else(|| bad("invitation"))?;
            let (mine_who, mine) = self.introduce(kind, me)?;
            self.met(me, node, kind, &who, theirs)?;
            self.invitations.remove(i); // once only
            self.talked(node, addr.as_deref())?;
            return Ok((
                Say::Paired {
                    who: mine_who,
                    me: mine,
                },
                vec![],
                true,
            ));
        }
        let own = self.is_own(node)?;
        let friend = self.friend_of(node)?;
        // one that my other devices have removed gives nothing away
        if (!own && friend.is_none()) || (own && !self.is_own(&me.node)?) {
            return Err(bad("stranger"));
        }
        let say = |s: Say| Ok((s, vec![], false));
        match ask {
            Ask::Hello {
                protocol,
                me: theirs,
                addr,
                ..
            } => {
                self.talked(node, addr.as_deref())?;
                let mut changed = false;
                if let Some((id, _, had)) = friend {
                    let theirs = tidy(theirs);
                    if protocol == PROTOCOL
                        && theirs != had
                        && theirs.iter().any(|d| d.node == node)
                    {
                        self.store.write_changed(&[(
                            "friend",
                            id,
                            vec![("devices", json!(theirs))],
                        )])?;
                        changed = true;
                    }
                }
                Ok((
                    Say::Hello {
                        protocol: PROTOCOL,
                        schema: MIGRATIONS.len(),
                        device: if own {
                            self.store.device().into()
                        } else {
                            String::new()
                        },
                        have: if own {
                            self.store.version()?
                        } else {
                            Version::new()
                        },
                    },
                    vec![],
                    changed,
                ))
            }
            Ask::Shared { all } if friend.is_some() => {
                let id = friend.map(|f| f.0).unwrap_or_default();
                let n = self.take_shared(&id, all)?;
                Ok((Say::Shared(self.shared_for(&id)?), vec![], n > 0))
            }
            Ask::Recipe { id } if friend.is_some() => {
                let f = friend.map(|f| f.0).unwrap_or_default();
                Ok((Say::Recipe, self.give_recipe(&f, &id)?, false))
            }
            _ if !own => Err(bad("stranger")),
            Ask::Stamp { device, seq } => say(Say::Stamp(self.stamp(&device, seq)?)),
            Ask::Give { have } => say(Say::Ops(self.ops_after(&have)?)),
            Ask::Take { ops } => {
                let n = self.take_ops(ops)?;
                Ok((Say::Have(self.store.version()?), vec![], n > 0))
            }
            Ask::Missing => say(Say::Hashes(self.missing_photos()?)),
            Ask::Photo { hash } => match self.photo_bytes(&hash)? {
                Some(b) => Ok((Say::Photo, b, false)),
                None => Err(bad("no such photo")),
            },
            Ask::Keep { hash } => {
                let kept = self.keep_photo(&hash, body)?;
                Ok((Say::Done, vec![], kept))
            }
            Ask::Shared { .. } | Ask::Recipe { .. } | Ask::Pair { .. } => Err(bad("stranger")),
        }
    }

    // ------------------------------------------------------------ all of it, with my own

    pub fn version(&self) -> Result<Version> {
        self.store.version()
    }

    /// This database's id among its changes (not its key).
    pub fn device_id(&self) -> String {
        self.store.device().into()
    }

    pub fn stamp(&self, device: &str, seq: i64) -> Result<Option<String>> {
        Ok(self
            .store
            .ops_of(device, seq, seq)?
            .into_iter()
            .next()
            .map(|o| o.hlc))
    }

    /// The next changes someone with `have` lacks; empty when they have it all.
    pub fn ops_after(&self, have: &Version) -> Result<Vec<Op>> {
        let mut out = vec![];
        for (device, last) in self.store.version()? {
            let from = have.get(&device).copied().unwrap_or(0) + 1;
            if from <= last && out.len() < PAGE {
                let to = last.min(from + (PAGE - out.len()) as i64 - 1);
                out.extend(self.store.ops_of(&device, from, to)?);
            }
        }
        Ok(out)
    }

    /// Takes in changes from one of my devices, never with a gap.
    pub fn take_ops(&mut self, ops: Vec<Op>) -> Result<usize> {
        let mut have = self.store.version()?;
        for o in &ops {
            let h = have.entry(o.device.clone()).or_insert(0);
            if o.seq > *h + 1 || o.seq < 1 {
                return Err(bad("a gap"));
            }
            *h = (*h).max(o.seq);
        }
        let n = self.store.apply(&ops)?;
        if n > 0 {
            self.kitchen_changed();
        }
        Ok(n)
    }

    /// This database was restored and has numbered changes like ones made before.
    pub fn part_from(&mut self, seq: i64) -> Result<()> {
        self.store.become_new_device(seq)
    }

    pub fn missing_photos(&self) -> Result<Vec<String>> {
        Ok(self
            .used_photos()?
            .into_iter()
            .filter(|b| super::photos::is_hash(b) && !self.blobs.join(b).exists())
            .collect())
    }

    pub fn photo_bytes(&self, hash: &str) -> Result<Option<Vec<u8>>> {
        if !super::photos::is_hash(hash) || !self.blobs.join(hash).exists() {
            return Ok(None);
        }
        Ok(Some(std::fs::read(self.blobs.join(hash))?))
    }

    /// Keeps a photo that is missing here, if it is the one it says.
    pub fn keep_photo(&mut self, hash: &str, bytes: &[u8]) -> Result<bool> {
        if !super::photos::is_hash(hash)
            || self.blobs.join(hash).exists()
            || blake3::hash(bytes).to_hex().as_str() != hash
            || !self.used_photos()?.contains(hash)
        {
            return Ok(false);
        }
        std::fs::write(self.blobs.join(hash), bytes)?;
        Ok(true)
    }

    // ------------------------------------------------------------ what is shared with friends

    /// What of a sort is shared with a friend.
    fn shared_ids(&self, s: &Sort, friend: &str) -> Result<Vec<LinkView>> {
        let mut st = self.store.conn().prepare_cached(&format!(
            "SELECT l.id, l.name FROM {} s JOIN {} l ON l.id = s.{} WHERE s.friend_id = ?1 AND s.deleted = 0 AND l.deleted = 0 ORDER BY l.id",
            s.share, s.tbl, s.of
        ))?;
        let v = st
            .query_map([friend], |r| {
                Ok(LinkView {
                    id: r.get(0)?,
                    title: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// The friends a list or a collection (`tbl`) is shared with.
    pub(super) fn shared_with(&self, tbl: &str, id: &str) -> Result<Vec<LinkView>> {
        let s = sort(tbl).ok_or_else(|| bad("not shared"))?;
        let mut st = self.store.conn().prepare_cached(&format!(
            "SELECT f.id, f.name FROM {} s JOIN friend f ON f.id = s.friend_id WHERE s.{} = ?1 AND s.deleted = 0 AND f.deleted = 0 ORDER BY f.name",
            s.share, s.of
        ))?;
        let v = st
            .query_map([id], |r| {
                Ok(LinkView {
                    id: r.get(0)?,
                    title: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Shares a list or a collection (`tbl`) with a friend, or stops.
    pub fn share(&mut self, tbl: &str, id: &str, friend: &str, on: bool) -> Result<()> {
        let s = sort(tbl).ok_or_else(|| bad("not shared"))?;
        self.must_exist(s.tbl, id)?;
        self.must_exist("friend", friend)?;
        self.store.write_changed(&[(
            s.share,
            format!("{id}/{friend}"),
            vec![
                ("deleted", json!(i64::from(!on))),
                (s.of, json!(id)),
                ("friend_id", json!(friend)),
            ],
        )])
    }

    /// Removes a list or a collection here. Those it was shared with keep theirs.
    pub(super) fn remove_shareable(&mut self, tbl: &str, id: &str) -> Result<()> {
        let s = sort(tbl).ok_or_else(|| bad("not shared"))?;
        self.must_exist(s.tbl, id)?;
        let mut rows: Vec<Fields> = vec![(s.tbl, id.into(), vec![("deleted", json!(1))])];
        for f in self.shared_with(tbl, id)? {
            rows.push((
                s.share,
                format!("{id}/{}", f.id),
                vec![("deleted", json!(1))],
            ));
        }
        self.store.write_changed(&rows)
    }

    /// What is shared with a friend, as it is here.
    pub fn shared_for(&self, friend: &str) -> Result<Vec<SharedState>> {
        let mut out = vec![];
        for s in &SORTS {
            for l in self.shared_ids(s, friend)? {
                let mut rows = vec![RowState {
                    fields: self.store.fields(s.tbl, &l.id, s.cols)?,
                    tbl: s.tbl.into(),
                    id: l.id.clone(),
                }];
                for (tbl, cols) in s.rows {
                    let mut st = self.store.conn().prepare_cached(&format!(
                        "SELECT id FROM {tbl} WHERE {} = ?1 ORDER BY id",
                        s.of
                    ))?;
                    let ids = st
                        .query_map([&l.id], |r| r.get(0))?
                        .collect::<std::result::Result<Vec<String>, _>>()?;
                    for id in ids {
                        let mut fields = self.store.fields(tbl, &id, cols)?;
                        if *tbl == "collection_item" {
                            self.name_recipe(&id, &mut fields)?;
                        }
                        rows.push(RowState {
                            fields,
                            tbl: tbl.to_string(),
                            id,
                        });
                    }
                }
                out.push(SharedState {
                    tbl: s.tbl.into(),
                    id: l.id,
                    rows,
                });
            }
        }
        Ok(out)
    }

    /// An item that is a recipe has no title of its own; the friend gets the recipe's, to
    /// show until they have the recipe.
    fn name_recipe(&self, item: &str, fields: &mut [(String, String, Value)]) -> Result<()> {
        for (c, _, v) in fields {
            if c == "title" && v.is_null() {
                *v = json!(self.one::<String>(
                    "SELECT r.title FROM collection_item i JOIN recipe r ON r.id = i.recipe_id WHERE i.id = ?1",
                    [item],
                )?);
            }
        }
        Ok(())
    }

    /// Takes in what a friend has; returns how many fields were newer. Only what is
    /// shared with that friend, and what they newly share with me.
    pub fn take_shared(&mut self, friend: &str, all: Vec<SharedState>) -> Result<usize> {
        let mut take: Vec<RowFields> = vec![];
        let mut fresh: Vec<Fields> = vec![];
        for l in all.into_iter().take(MAX_SHARED) {
            let Some(s) = sort(&l.tbl) else { continue };
            if !is_row_id(&l.id) || l.rows.len() > MAX_ROWS {
                continue;
            }
            let share: Option<i64> = self.one(
                &format!("SELECT deleted FROM {} WHERE id = ?1", s.share),
                [format!("{}/{friend}", l.id)],
            )?;
            let here: Option<i64> = self.one(
                &format!("SELECT deleted FROM {} WHERE id = ?1", s.tbl),
                [&l.id],
            )?;
            match (share, here) {
                (Some(0), Some(0)) => {}
                // one I've never seen: now it is shared with me
                (None, None) => {
                    fresh.push((s.tbl, l.id.clone(), vec![("deleted", json!(0))]));
                    fresh.push((
                        s.share,
                        format!("{}/{friend}", l.id),
                        vec![
                            ("deleted", json!(0)),
                            (s.of, json!(l.id)),
                            ("friend_id", json!(friend)),
                        ],
                    ));
                }
                // one I have left or removed, or never shared with them
                _ => continue,
            }
            for r in l.rows {
                if !is_row_id(&r.id) {
                    continue;
                }
                let cols = if r.tbl == s.tbl && r.id == l.id {
                    s.cols
                } else if let Some((tbl, cols)) = s.rows.iter().find(|(t, _)| *t == r.tbl) {
                    // a row of something else of mine is not theirs to change
                    let at: Option<String> = self.one(
                        &format!("SELECT coalesce({}, '') FROM {tbl} WHERE id = ?1", s.of),
                        [&r.id],
                    )?;
                    match at {
                        Some(at) if at != l.id => continue,
                        Some(_) => {}
                        None => fresh.push((*tbl, r.id.clone(), vec![(s.of, json!(l.id))])),
                    }
                    *cols
                } else {
                    continue;
                };
                let fields: Vec<_> = r
                    .fields
                    .into_iter()
                    .filter(|(c, _, v)| cols.contains(&c.as_str()) && sane(c, v))
                    .collect();
                if r.tbl == "collection_item" {
                    fresh.extend(self.put_by_friend(&r.id, &fields)?);
                }
                take.push((r.tbl, r.id, fields));
            }
        }
        let n = fresh.len();
        self.store.write_changed(&fresh)?;
        Ok(n + self.store.take_fields(&take)?)
    }

    /// Marks a recipe of mine that a friend put in a collection by naming it. They have it
    /// then; if they don't, that is no way to get it.
    fn put_by_friend(
        &self,
        item: &str,
        fields: &[(String, String, Value)],
    ) -> Result<Option<Fields<'static>>> {
        let Some(recipe) = fields
            .iter()
            .find(|f| f.0 == "recipe_id")
            .and_then(|f| f.2.as_str())
        else {
            return Ok(None);
        };
        let was: Option<String> = self.one(
            "SELECT recipe_id FROM collection_item WHERE id = ?1",
            [item],
        )?;
        let here: Option<i64> = self.one("SELECT 1 FROM recipe WHERE id = ?1", [recipe])?;
        Ok((was.as_deref() != Some(recipe) && here.is_some()).then(|| {
            (
                "collection_item",
                item.to_string(),
                vec![("theirs", json!(recipe))],
            )
        }))
    }

    /// The recipes in collections shared with a friend that I have never had. One I have
    /// removed stays removed.
    pub fn wanted_recipes(&self, friend: &str) -> Result<Vec<String>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT DISTINCT i.recipe_id FROM collection_item i
             JOIN shared_collection s ON s.collection_id = i.collection_id
             JOIN collection c ON c.id = i.collection_id
             WHERE s.friend_id = ?1 AND s.deleted = 0 AND c.deleted = 0 AND i.deleted = 0 AND i.recipe_id IS NOT NULL
               AND NOT EXISTS (SELECT 1 FROM recipe r WHERE r.id = i.recipe_id) ORDER BY 1",
        )?;
        let v = st
            .query_map([friend], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// A recipe as a file, if it is in a collection I share with the friend.
    fn give_recipe(&mut self, friend: &str, id: &str) -> Result<Vec<u8>> {
        let shared: Option<i64> = self.one(
            "SELECT 1 FROM collection_item i
             JOIN shared_collection s ON s.collection_id = i.collection_id
             JOIN collection c ON c.id = i.collection_id
             JOIN recipe r ON r.id = i.recipe_id
             WHERE s.friend_id = ?1 AND i.recipe_id = ?2 AND s.deleted = 0 AND c.deleted = 0 AND i.deleted = 0 AND r.deleted = 0
               AND coalesce(i.theirs, '') <> i.recipe_id LIMIT 1",
            [friend, id],
        )?;
        if shared.is_none() {
            return Err(bad("no such recipe"));
        }
        let file = self.passing_file()?;
        let bytes = self
            .share_recipe(id, &file)
            .and_then(|_| Ok(std::fs::read(&file)?));
        let _ = std::fs::remove_file(&file);
        bytes
    }

    /// Adds a recipe a friend gave, if it is the one asked for and still not here.
    pub fn receive_recipe(&mut self, friend: &str, id: &str, bytes: &[u8]) -> Result<bool> {
        if !self.wanted_recipes(friend)?.iter().any(|r| r == id) {
            return Ok(false);
        }
        let file = self.passing_file()?;
        std::fs::write(&file, bytes)?;
        let added = match self.look_at(&file) {
            Ok(Some(r)) if r.id == id => self.add_shared(&file, false).map(|_| true),
            Ok(_) => Err(bad("another recipe")),
            Err(e) => Err(e),
        };
        let _ = std::fs::remove_file(&file);
        added
    }

    fn passing_file(&self) -> Result<std::path::PathBuf> {
        let dir = self.drafts();
        std::fs::create_dir_all(&dir)?;
        Ok(dir.join(format!("{}.frisk", new_id())))
    }

    /// The friend a device is of, for the one who asks (`frisk_net`).
    pub fn friend_id(&self, node: &str) -> Result<Option<String>> {
        Ok(self.friend_of(node)?.map(|f| f.0))
    }
}
