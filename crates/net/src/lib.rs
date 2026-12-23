//! Devices talking to each other directly, over iroh: encrypted connections to a key
//! rather than an address, through holes in the routers between them, or by a relay that
//! sees only that they talk. What is said, and who may ask what, is `frisk_core::app::peers`.
//!
//! A connection is made for one meeting and closed. One side leads: it asks, the other
//! answers, each question on a stream of its own. The database is locked for one answer
//! at a time and never while waiting for the network.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use frisk_core::app::App;
use frisk_core::app::peers::{Ask, Kind, Known, PROTOCOL, Say};
use frisk_core::app::view::Contact;
use frisk_core::store::Error as StoreError;
use frisk_core::store::schema::MIGRATIONS;
use iroh::endpoint::{Connection, presets};
use iroh::protocol::{AcceptError, ProtocolHandler, Router};
use iroh::{Endpoint, EndpointAddr, EndpointId, RelayMode, SecretKey, TransportAddr};
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;
use tokio::time::timeout;

const ALPN: &[u8] = b"frisk/1";
/// How often others are looked for when nothing happens.
const EVERY: Duration = Duration::from_secs(20);
/// And at least this long after they weren't there, more each time.
const PATIENCE: Duration = Duration::from_secs(300);
const CONNECT: Duration = Duration::from_secs(12);
const ANSWER: Duration = Duration::from_secs(90);
const CODE: &str = "frisk:";
/// Addresses in a code: it has to fit in a square to read with a camera.
const MAX_IPS: usize = 4;

#[derive(Debug, Clone)]
pub enum Error {
    /// Not there, or not to be reached from here.
    Unreachable,
    /// The other said no, or the core did: the word is one of `store::Error::Bad`'s.
    Refused(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Unreachable => write!(f, "bad data: unreachable"),
            Error::Refused(why) => write!(f, "bad data: {why}"),
        }
    }
}
impl std::error::Error for Error {}

impl From<StoreError> for Error {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::Bad(why) => Error::Refused(why),
            e => Error::Refused(e.to_string()),
        }
    }
}

type Result<T> = std::result::Result<T, Error>;

fn lost<E>(_: E) -> Error {
    Error::Unreachable
}

/// The open database; none when it is closed.
pub type Shared = Arc<Mutex<Option<App>>>;

/// What an invitation says, as text or in a square.
#[derive(Serialize, Deserialize)]
struct Code {
    #[serde(rename = "a")]
    addr: EndpointAddr,
    #[serde(rename = "s")]
    secret: String,
    #[serde(rename = "k")]
    kind: Kind,
    #[serde(rename = "w")]
    who: String,
}

/// What an invitation is, before it is accepted.
pub struct Invited {
    pub who: String,
    pub kind: Kind,
}

fn read_code(text: &str) -> Result<Code> {
    text.trim()
        .strip_prefix(CODE)
        .and_then(|t| serde_json::from_slice(&from_base64(t)?).ok())
        .ok_or_else(|| Error::Refused("code".into()))
}

pub fn look(code: &str) -> Result<Invited> {
    let c = read_code(code)?;
    Ok(Invited {
        who: c.who.chars().take(60).collect(),
        kind: c.kind,
    })
}

/// This device's key, made the first time. Beside the database and not in it: a copy of
/// the database is then not a copy of the device.
pub fn key_in(dir: &Path) -> std::io::Result<[u8; 32]> {
    let file = dir.join("device.key");
    if let Ok(b) = std::fs::read(&file)
        && let Ok(k) = <[u8; 32]>::try_from(b.as_slice())
    {
        return Ok(k);
    }
    let key = SecretKey::generate().to_bytes();
    let mut how = std::fs::OpenOptions::new();
    how.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
    std::io::Write::write_all(&mut how.open(&file)?, &key)?;
    Ok(key)
}

/// What others know a device with this key as.
pub fn public(key: &[u8; 32]) -> String {
    SecretKey::from_bytes(key).public().to_string()
}

#[derive(Default)]
struct Tried {
    failed: u32,
    at: Option<Instant>,
    ok: bool,
    /// Being met right now, and to be met again after that.
    busy: bool,
    again: bool,
}

pub struct Node {
    app: Shared,
    me: Known,
    reach: Reach,
    endpoint: Endpoint,
    router: Mutex<Option<Router>>,
    nudge: Notify,
    tried: Mutex<HashMap<String, Tried>>,
    /// Recipes someone couldn't or wouldn't give (their key, the recipe), not asked for
    /// again until the app starts anew.
    refused: Mutex<HashSet<(String, String)>>,
    /// Called when something here has changed because of others (true), or only who is
    /// there (false).
    news: Box<dyn Fn(bool) + Send + Sync>,
}

/// How a node reaches others.
#[derive(Clone, Copy, PartialEq)]
pub enum Reach {
    /// Over the internet, found by its key.
    World,
    /// Only by addresses known (tests, on one machine).
    Here,
}

impl Node {
    /// Starts listening, and looking for others now and then. Within a tokio runtime.
    pub async fn start(
        app: Shared,
        key: [u8; 32],
        name: &str,
        reach: Reach,
        news: impl Fn(bool) + Send + Sync + 'static,
    ) -> Result<Arc<Node>> {
        let key = SecretKey::from_bytes(&key);
        let endpoint = match reach {
            Reach::World => Endpoint::builder(presets::N0),
            Reach::Here => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled),
        }
        .secret_key(key.clone())
        .bind()
        .await
        .map_err(lost)?;
        let node = Arc::new(Node {
            app,
            me: Known {
                node: key.public().to_string(),
                name: name.into(),
            },
            reach,
            endpoint: endpoint.clone(),
            router: Mutex::new(None),
            nudge: Notify::new(),
            tried: Mutex::default(),
            refused: Mutex::default(),
            news: Box::new(news),
        });
        let router = Router::builder(endpoint)
            .accept(ALPN, Answers(Arc::downgrade(&node)))
            .spawn();
        *node.router.lock().unwrap() = Some(router);
        tokio::spawn(look_around(Arc::downgrade(&node)));
        Ok(node)
    }

    pub fn key(&self) -> &str {
        &self.me.node
    }

    /// With the database, off the network's threads. The lock is held only meanwhile.
    async fn app<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut App) -> frisk_core::store::Result<T> + Send + 'static,
    ) -> Result<T> {
        let app = self.app.clone();
        tokio::task::spawn_blocking(move || {
            let mut app = app.lock().unwrap_or_else(|e| e.into_inner());
            Ok(f(app.as_mut().ok_or(Error::Unreachable)?)?)
        })
        .await
        .map_err(lost)?
    }

    /// Where this device is now, without the many addresses a computer may have.
    fn addr(&self) -> EndpointAddr {
        let mut a = self.endpoint.addr();
        let mut ips = 0;
        a.addrs.retain(|x| match x {
            TransportAddr::Ip(_) => {
                ips += 1;
                ips <= MAX_IPS
            }
            x => x.is_relay(),
        });
        a
    }

    fn addr_text(&self) -> Option<String> {
        serde_json::to_string(&self.addr()).ok()
    }

    /// An invitation to show someone: holds for a quarter of an hour, for one device.
    pub async fn invite(&self, kind: Kind) -> Result<String> {
        // with a relay the code works also from outside the house
        if self.reach == Reach::World {
            let _ = timeout(Duration::from_secs(5), self.endpoint.online()).await;
        }
        let me = self.me.clone();
        let (secret, who) = self
            .app(move |a| Ok((a.invite(kind), a.introduce(kind, &me)?.0)))
            .await?;
        let code = Code {
            addr: self.addr(),
            secret,
            kind,
            who,
        };
        Ok(format!(
            "{CODE}{}",
            base64(&serde_json::to_vec(&code).map_err(lost)?)
        ))
    }

    /// Accepts an invitation read from another device.
    pub async fn pair(&self, code: &str) -> Result<()> {
        let code = read_code(code)?;
        let (kind, node) = (code.kind, code.addr.id.to_string());
        if node == self.me.node {
            return Err(Error::Refused("oneself".into()));
        }
        let me = self.me.clone();
        let (who, mine) = self.app(move |a| a.introduce(kind, &me)).await?;
        let addr = serde_json::to_string(&code.addr).ok();
        let c = self.connect(code.addr).await?;
        let ask = Ask::Pair {
            secret: code.secret,
            kind,
            who,
            me: mine,
            addr: self.addr_text(),
        };
        let said = call(&c, &ask, &[]).await;
        c.close(0u32.into(), b"");
        let Say::Paired { who, me: theirs } = said?.0 else {
            return Err(Error::Refused("code".into()));
        };
        let me = self.me.clone();
        self.app(move |a| {
            a.met(&me, &node, kind, &who, theirs)?;
            a.talked(&node, addr.as_deref())
        })
        .await?;
        (self.news)(true);
        self.nudge();
        Ok(())
    }

    /// Something changed here: tell the others soon.
    pub fn nudge(&self) {
        for t in self.tried.lock().unwrap().values_mut() {
            t.failed = 0;
        }
        self.nudge.notify_one();
    }

    /// The app is back after sleeping, maybe on another network.
    pub async fn wake(&self) {
        self.endpoint.network_change().await;
        for t in self.tried.lock().unwrap().values_mut() {
            t.failed = 0;
        }
        self.nudge.notify_one();
    }

    /// Devices talked to lately, by key.
    pub fn reached(&self) -> Vec<String> {
        self.tried
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, t)| t.ok && t.at.is_some_and(|a| a.elapsed() < EVERY * 3))
            .map(|(k, _)| k.clone())
            .collect()
    }

    pub async fn stop(&self) {
        let router = self.router.lock().unwrap().take();
        if let Some(r) = router {
            let _ = r.shutdown().await;
        }
        self.endpoint.close().await;
    }

    async fn connect(&self, to: EndpointAddr) -> Result<Connection> {
        timeout(CONNECT, self.endpoint.connect(to, ALPN))
            .await
            .map_err(lost)?
            .map_err(lost)
    }

    /// Starts meeting everyone who is due, each for itself: one that isn't there must not
    /// hold up the others.
    async fn start_meetings(self: &Arc<Self>) -> tokio::task::JoinSet<bool> {
        let mut all = tokio::task::JoinSet::new();
        let me = self.me.node.clone();
        let Ok(contacts) = self.app(move |a| a.contacts(&me)).await else {
            return all;
        };
        for c in contacts {
            let due = {
                let mut tried = self.tried.lock().unwrap();
                let t = tried.entry(c.node.clone()).or_default();
                let wait = (EVERY / 2 * t.failed.min(60)).min(PATIENCE);
                let due = t.failed == 0 || t.at.is_none_or(|a| a.elapsed() >= wait);
                if t.busy {
                    t.again = true;
                } else if due {
                    (t.busy, t.again) = (true, false);
                }
                due && !t.again
            };
            if due {
                let node = self.clone();
                all.spawn(async move { node.meet_and_tell(c).await });
            }
        }
        all
    }

    /// Meets everyone who is due and waits for it. Returns how many could be reached.
    pub async fn meet_all(self: &Arc<Self>) -> usize {
        self.start_meetings()
            .await
            .join_all()
            .await
            .into_iter()
            .filter(|ok| *ok)
            .count()
    }

    async fn meet_and_tell(&self, c: Contact) -> bool {
        let met = self.meet(&c).await;
        let ok = met.is_ok();
        let (was, again) = {
            let mut tried = self.tried.lock().unwrap();
            let t = tried.entry(c.node).or_default();
            let was = std::mem::replace(&mut t.ok, ok);
            t.at = Some(Instant::now());
            t.failed = if ok { 0 } else { t.failed + 1 };
            t.busy = false;
            (was, std::mem::take(&mut t.again))
        };
        let changed = matches!(met, Ok(true));
        if changed || was != ok {
            (self.news)(changed);
        }
        // others may want what came, and something may have been done here meanwhile
        if changed || (again && ok) {
            self.nudge.notify_one();
        }
        ok
    }

    /// One meeting, led from here. Whether anything here changed.
    async fn meet(&self, to: &Contact) -> Result<bool> {
        let id: EndpointId = to.node.parse().map_err(lost)?;
        let addr = to
            .addr
            .as_deref()
            .and_then(|a| serde_json::from_str::<EndpointAddr>(a).ok())
            .filter(|a| a.id == id)
            .unwrap_or_else(|| EndpointAddr::new(id));
        let c = self.connect(addr).await?;
        let done = self.talk(&c, to).await;
        c.close(0u32.into(), b"");
        done
    }

    async fn talk(&self, c: &Connection, to: &Contact) -> Result<bool> {
        let kind = if to.own { Kind::Own } else { Kind::Friend };
        let me = self.me.clone();
        let (_, mine) = self.app(move |a| a.introduce(kind, &me)).await?;
        let hello = Ask::Hello {
            protocol: PROTOCOL,
            schema: MIGRATIONS.len(),
            me: mine,
            addr: self.addr_text(),
        };
        let Say::Hello {
            protocol,
            schema,
            device,
            mut have,
        } = call(c, &hello, &[]).await?.0
        else {
            return Err(Error::Unreachable);
        };
        let node = to.node.clone();
        self.app(move |a| a.talked(&node, None)).await?;
        if protocol != PROTOCOL {
            return Err(Error::Refused("newer".into()));
        }
        if !to.own {
            return self.shared(c, &to.node).await;
        }
        if schema != MIGRATIONS.len() {
            return Err(Error::Refused("newer".into()));
        }

        // ---- a database restored from a copy may have used its numbers again
        let (mine, us) = self.app(|a| Ok((a.version()?, a.device_id()))).await?;
        let both = |d: &str| {
            let n = |v: &BTreeMap<String, i64>| v.get(d).copied().unwrap_or(0);
            n(&mine).min(n(&have))
        };
        if let Some(seq) = self.parted(c, &us, both(&us)).await? {
            self.app(move |a| a.part_from(seq)).await?;
        }
        if device != us && self.parted(c, &device, both(&device)).await?.is_some() {
            // it finds out itself when it leads
            return Err(Error::Refused("later".into()));
        }

        // ---- what I lack, then what the other lacks
        let mut changed = false;
        loop {
            let have = self.app(|a| a.version()).await?;
            let Say::Ops(ops) = call(c, &Ask::Give { have }, &[]).await?.0 else {
                return Err(Error::Unreachable);
            };
            if ops.is_empty() {
                break;
            }
            changed |= self.app(move |a| a.take_ops(ops)).await? > 0;
        }
        loop {
            let theirs = have.clone();
            let ops = self.app(move |a| a.ops_after(&theirs)).await?;
            if ops.is_empty() {
                break;
            }
            let Say::Have(now) = call(c, &Ask::Take { ops }, &[]).await?.0 else {
                return Err(Error::Unreachable);
            };
            if now == have {
                break; // it takes nothing in: no use going on
            }
            have = now;
        }

        // ---- photos, both ways
        for hash in self.app(|a| a.missing_photos()).await? {
            // the other may lack it too
            if let Ok((Say::Photo, bytes)) = call(c, &Ask::Photo { hash: hash.clone() }, &[]).await
            {
                changed |= self.app(move |a| a.keep_photo(&hash, &bytes)).await?;
            }
        }
        if let Say::Hashes(lacks) = call(c, &Ask::Missing, &[]).await?.0 {
            for hash in lacks {
                let h = hash.clone();
                if let Some(bytes) = self.app(move |a| a.photo_bytes(&h)).await? {
                    call(c, &Ask::Keep { hash }, &bytes).await?;
                }
            }
        }
        Ok(changed)
    }

    /// The first of a device's changes that isn't the same here and there, of the `upto`
    /// both have. Once they differ they differ from there on.
    async fn parted(&self, c: &Connection, device: &str, upto: i64) -> Result<Option<i64>> {
        let same = |seq: i64| async move {
            let d = device.to_string();
            let mine = self.app(move |a| a.stamp(&d, seq)).await?;
            let ask = Ask::Stamp {
                device: device.into(),
                seq,
            };
            match call(c, &ask, &[]).await?.0 {
                Say::Stamp(theirs) => Ok::<bool, Error>(theirs == mine),
                _ => Err(Error::Unreachable),
            }
        };
        if upto == 0 || same(upto).await? {
            return Ok(None);
        }
        let (mut ok, mut differs) = (0, upto);
        while differs - ok > 1 {
            let mid = (ok + differs) / 2;
            if same(mid).await? {
                ok = mid;
            } else {
                differs = mid;
            }
        }
        Ok(Some(differs))
    }

    /// What is shared, both ways, then the recipes in it that I lack.
    async fn shared(&self, c: &Connection, node: &str) -> Result<bool> {
        let key = node.to_string();
        let (friend, all) = self
            .app(move |a| {
                let f = a
                    .friend_id(&key)?
                    .ok_or_else(|| StoreError::Bad("stranger".into()))?;
                let all = a.shared_for(&f)?;
                Ok((f, all))
            })
            .await?;
        let Say::Shared(theirs) = call(c, &Ask::Shared { all }, &[]).await?.0 else {
            return Err(Error::Unreachable);
        };
        let f = friend.clone();
        let (n, wanted) = self
            .app(move |a| Ok((a.take_shared(&f, theirs)?, a.wanted_recipes(&f)?)))
            .await?;
        let mut changed = n > 0;
        for id in wanted {
            let asked = (node.to_string(), id.clone());
            if self.refused.lock().unwrap().contains(&asked) {
                continue;
            }
            match call(c, &Ask::Recipe { id: id.clone() }, &[]).await {
                Ok((Say::Recipe, file)) => {
                    let (f, r) = (friend.clone(), id);
                    match self.app(move |a| a.receive_recipe(&f, &r, &file)).await {
                        Ok(new) => changed |= new,
                        // not one we can read: no use asking again
                        Err(_) => {
                            self.refused.lock().unwrap().insert(asked);
                        }
                    }
                }
                Err(Error::Refused(_)) => {
                    self.refused.lock().unwrap().insert(asked);
                }
                _ => return Err(Error::Unreachable),
            }
        }
        Ok(changed)
    }
}

/// Looks for the others until the node is gone.
async fn look_around(node: Weak<Node>) {
    loop {
        let Some(n) = node.upgrade() else { return };
        if n.endpoint.is_closed() {
            return;
        }
        n.start_meetings().await.detach_all();
        let _ = timeout(EVERY, n.nudge.notified()).await;
    }
}

// ---------------------------------------------------------------- messages

/// The length of the words, the words (JSON), then a photo or nothing.
fn pack<T: Serialize>(words: &T, body: &[u8]) -> Result<Vec<u8>> {
    let w = serde_json::to_vec(words).map_err(lost)?;
    let mut out = Vec::with_capacity(4 + w.len() + body.len());
    out.extend((w.len() as u32).to_be_bytes());
    out.extend(w);
    out.extend(body);
    Ok(out)
}

fn unpack<T: for<'a> Deserialize<'a>>(bytes: &[u8]) -> Option<(T, &[u8])> {
    let (n, rest) = bytes.split_first_chunk::<4>()?;
    let (w, body) = rest.split_at_checked(u32::from_be_bytes(*n) as usize)?;
    Some((serde_json::from_slice(w).ok()?, body))
}

const MOST: usize = 64 << 20;

async fn call(c: &Connection, ask: &Ask, body: &[u8]) -> Result<(Say, Vec<u8>)> {
    let whole = async {
        let (mut send, mut recv) = c.open_bi().await.map_err(lost)?;
        send.write_all(&pack(ask, body)?).await.map_err(lost)?;
        send.finish().map_err(lost)?;
        let answer = recv.read_to_end(MOST).await.map_err(lost)?;
        let (say, body) = unpack::<Say>(&answer).ok_or(Error::Unreachable)?;
        match say {
            Say::No(why) => Err(Error::Refused(why)),
            say => Ok((say, body.to_vec())),
        }
    };
    timeout(ANSWER, whole).await.map_err(lost)?
}

#[derive(Clone)]
struct Answers(Weak<Node>);

impl std::fmt::Debug for Answers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Answers")
    }
}

impl ProtocolHandler for Answers {
    async fn accept(&self, c: Connection) -> std::result::Result<(), AcceptError> {
        let who = c.remote_id().to_string();
        // until the other closes
        while let Ok((mut send, mut recv)) = c.accept_bi().await {
            let Some(node) = self.0.upgrade() else { break };
            // someone unknown gets to say very little
            let (w, me) = (who.clone(), node.me.node.clone());
            let known = node
                .app(move |a| Ok(a.contacts(&me)?.into_iter().find(|c| c.node == w)))
                .await
                .ok()
                .flatten();
            let most = match known {
                Some(c) if c.own => MOST,
                Some(_) => 8 << 20,
                None => 64 << 10,
            };
            let Ok(Ok(bytes)) = timeout(ANSWER, recv.read_to_end(most)).await else {
                break;
            };
            let (w, me) = (who.clone(), node.me.clone());
            let said = node
                .app(move |a| {
                    let (say, body, changed) = match unpack::<Ask>(&bytes) {
                        Some((ask, body)) => a.answer(&me, &w, ask, body),
                        None => (Say::No("newer".into()), vec![], false),
                    };
                    Ok((pack(&say, &body).ok(), changed))
                })
                .await;
            let Ok((Some(bytes), changed)) = said else {
                break;
            };
            if changed {
                (node.news)(true);
                node.nudge.notify_one();
            }
            if send.write_all(&bytes).await.is_err() || send.finish().is_err() {
                break;
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- codes as text

const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64 for web addresses, without padding.
fn base64(bytes: &[u8]) -> String {
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = c.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - c.len()));
        for i in 0..=c.len() {
            out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = vec![];
    // a code that was sent may have been broken into lines
    let t: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    for c in t.chunks(4) {
        let mut n = 0u32;
        for b in c {
            n = n << 6 | ABC.iter().position(|a| a == b)? as u32;
        }
        n <<= 6 * (4 - c.len());
        out.extend(&n.to_be_bytes()[1..c.len()]);
    }
    Some(out)
}

#[cfg(test)]
mod tests;
