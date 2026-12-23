//! Devices talking directly (`frisk_net`): one node per run, started when there is someone
//! to talk to or to invite. The calls block, on flutter_rust_bridge's worker threads.

use std::sync::{Arc, LazyLock, Mutex};

use anyhow::{Context, Result};
use frisk_core::app::peers::Kind;
use frisk_net::{Node, Reach};
use tokio::runtime::Runtime;

use super::app::{app, dir, PeersView};
use crate::frb_generated::StreamSink;

static RUNTIME: LazyLock<Runtime> =
    LazyLock::new(|| Runtime::new().expect("no threads for the network"));
static NODE: tokio::sync::Mutex<Option<Arc<Node>>> = tokio::sync::Mutex::const_new(None);
static NEWS: Mutex<Option<StreamSink<bool>>> = Mutex::new(None);

fn tell(changed: bool) {
    if let Some(s) = &*NEWS.lock().unwrap_or_else(|e| e.into_inner()) {
        let _ = s.add(changed);
    }
}

fn key() -> Result<[u8; 32]> {
    Ok(frisk_net::key_in(&dir().context("no database")?)?)
}

async fn node(name: &str) -> Result<Arc<Node>> {
    let mut n = NODE.lock().await;
    if let Some(n) = &*n {
        return Ok(n.clone());
    }
    let new = Node::start(app(), key()?, name, Reach::World, tell).await?;
    *n = Some(new.clone());
    Ok(new)
}

fn started() -> Option<Arc<Node>> {
    RUNTIME.block_on(async { NODE.lock().await.clone() })
}

/// Another database is about to be opened, with a key of its own.
pub(crate) fn stop() {
    RUNTIME.block_on(async {
        if let Some(n) = NODE.lock().await.take() {
            n.stop().await;
        }
    });
}

/// True when something here changed because of another device, false when only who can be
/// reached did.
pub fn peer_news(sink: StreamSink<bool>) {
    *NEWS.lock().unwrap_or_else(|e| e.into_inner()) = Some(sink);
}

/// Starts talking to the devices known, if there are any. `name`: what they call this one.
pub fn start_peers(name: String) -> Result<()> {
    let me = frisk_net::public(&key()?);
    if super::app::with(|a| a.contacts(&me))?.is_empty() {
        return Ok(());
    }
    RUNTIME.block_on(node(&name)).map(|_| ())
}

/// Something was changed here.
pub fn nudge_peers() {
    if let Some(n) = started() {
        n.nudge();
    }
}

/// The app is back from sleep.
pub fn wake_peers() {
    if let Some(n) = started() {
        RUNTIME.block_on(n.wake());
    }
}

pub struct PeersNow {
    pub view: PeersView,
    /// The keys of those that can be reached now.
    pub reached: Vec<String>,
}

pub fn peers() -> Result<PeersNow> {
    let me = frisk_net::public(&key()?);
    Ok(PeersNow {
        view: super::app::with(|a| a.peers_view(&me))?,
        reached: started().map(|n| n.reached()).unwrap_or_default(),
    })
}

/// An invitation, as text to send and as a square to read with a camera.
pub struct Invitation {
    pub code: String,
    /// Dots a side; row by row, 1 = dark.
    pub size: i32,
    pub dots: Vec<u8>,
}

/// `own`: for one of my devices, which gets everything; else for someone else.
pub fn invite(own: bool, name: String) -> Result<Invitation> {
    let kind = if own { Kind::Own } else { Kind::Friend };
    let code = RUNTIME.block_on(async { anyhow::Ok(node(&name).await?.invite(kind).await?) })?;
    let qr = qrcodegen::QrCode::encode_text(&code, qrcodegen::QrCodeEcc::Low)?;
    let n = qr.size();
    Ok(Invitation {
        dots: (0..n * n)
            .map(|i| u8::from(qr.get_module(i % n, i / n)))
            .collect(),
        size: n,
        code,
    })
}

pub struct InvitedBy {
    pub who: String,
    /// To be one of my devices; else to know someone.
    pub own: bool,
}

pub fn look_at_invitation(code: String) -> Result<InvitedBy> {
    let i = frisk_net::look(&code)?;
    Ok(InvitedBy {
        who: i.who,
        own: i.kind == Kind::Own,
    })
}

pub fn accept_invitation(code: String, name: String) -> Result<()> {
    RUNTIME.block_on(async { Ok(node(&name).await?.pair(&code).await?) })
}

/// This device stops being one of mine; what is on it stays.
pub fn leave_devices() -> Result<()> {
    let me = frisk_net::public(&key()?);
    super::app::with(|a| a.remove_device(&me))?;
    nudge_peers();
    Ok(())
}
