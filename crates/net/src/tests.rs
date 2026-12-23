//! Real connections between devices on this machine.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use frisk_core::app::view::RecipeDraft;

use super::*;

struct Device {
    node: Arc<Node>,
    app: Shared,
    dir: PathBuf,
    news: Arc<AtomicUsize>,
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Device {
    fn with<T>(&self, f: impl FnOnce(&mut App) -> frisk_core::store::Result<T>) -> T {
        f(self.app.lock().unwrap().as_mut().unwrap()).unwrap()
    }
    fn lists(&self) -> Vec<(String, Vec<String>)> {
        self.with(|a| {
            let mut out = vec![];
            for l in a.lists()? {
                let v = a.list(&l.id)?;
                let mut items: Vec<String> = v
                    .sections
                    .iter()
                    .flat_map(|s| s.items.iter().map(|i| format!("{} {}", i.name, i.amount)))
                    .chain(v.done.iter().map(|i| format!("[{}]", i.name)))
                    .map(|s| s.trim().to_string())
                    .collect();
                items.sort();
                out.push((l.name, items));
            }
            Ok(out)
        })
    }
}

async fn device(name: &str) -> Device {
    let dir = std::env::temp_dir().join(format!("frisk-net-{}", SecretKey::generate().public()));
    device_in(name, dir).await
}

async fn device_in(name: &str, dir: PathBuf) -> Device {
    std::fs::create_dir_all(&dir).unwrap();
    let app: Shared = Arc::new(Mutex::new(Some(App::open(&dir).unwrap())));
    let news = Arc::new(AtomicUsize::new(0));
    let n = news.clone();
    let node = Node::start(
        app.clone(),
        key_in(&dir).unwrap(),
        name,
        Reach::Here,
        move |c| {
            n.fetch_add(usize::from(c), Ordering::Relaxed);
        },
    )
    .await
    .unwrap();
    Device {
        node,
        app,
        dir,
        news,
    }
}

/// Waits for something that happens by itself.
async fn until(what: &str, so: impl Fn() -> bool) {
    for _ in 0..200 {
        if so() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never: {what}");
}

fn recipe(a: &mut App, title: &str) -> frisk_core::store::Result<String> {
    let d: RecipeDraft = a.recipe_draft(None)?;
    let photo = a.draft_photo(&[200, 0, 0, 255].repeat(40 * 30), 40, 30)?;
    a.save_recipe(&RecipeDraft {
        title: title.into(),
        ingredients: "2 dl mjölk".into(),
        photos: vec![photo],
        ..d
    })
}

#[test]
fn text_and_bytes() {
    for n in 0..20u8 {
        let b: Vec<u8> = (0..n).map(|i| i.wrapping_mul(83)).collect();
        assert_eq!(from_base64(&base64(&b)).unwrap(), b);
    }
    assert!(look("hej").is_err() && look("frisk:!!").is_err() && look("frisk:AAAA").is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn my_own_devices_get_everything() {
    let (laptop, phone) = (device("Laptop").await, device("Phone").await);
    let id = laptop.with(|a| recipe(a, "Pannkakor"));
    phone.with(|a| a.save_list(None, "Handla"));
    let code = laptop.node.invite(Kind::Own).await.unwrap();
    let i = look(&code).unwrap();
    assert_eq!((i.who.as_str(), i.kind), ("Laptop", Kind::Own));
    phone.node.pair(&code).await.unwrap();
    // each finds the other by itself
    until("the recipe with its photo", || {
        phone.with(|a| a.recipe(&id, None, None).map(|r| r.photos.len()).or(Ok(0))) == 1
            && phone.with(|a| a.missing_photos()).is_empty()
    })
    .await;
    until("the list", || !laptop.lists().is_empty()).await;
    assert!(phone.news.load(Ordering::Relaxed) > 0);

    // a change goes over when it is made
    laptop.with(|a| a.rate(&id, 5));
    laptop.node.nudge();
    until("the stars", || {
        phone.with(|a| a.recipe(&id, None, None)).stars == 5
    })
    .await;

    // a third is introduced to one and known by all
    let desk = device("Desktop").await;
    let code = phone.node.invite(Kind::Own).await.unwrap();
    desk.node.pair(&code).await.unwrap();
    until("the laptop knows the desktop", || {
        laptop
            .with(|a| a.contacts(laptop.node.key()))
            .iter()
            .any(|c| c.name == "Desktop")
    })
    .await;
    until("the desktop has it all", || {
        desk.with(|a| a.recipe(&id, None, None).map(|r| r.photos.len()).or(Ok(0))) == 1
    })
    .await;

    // a code is for one, once
    let late = device("Late").await;
    assert!(matches!(
        late.node.pair(&code).await,
        Err(Error::Refused(w)) if w == "invitation"
    ));
    // found by its key over the internet; here it has to be told
    let addr = serde_json::to_string(&desk.node.endpoint.addr()).unwrap();
    laptop.with(|a| a.talked(desk.node.key(), Some(&addr)));
    // removed: nobody talks to it any more
    laptop.with(|a| a.remove_device(phone.node.key()));
    laptop.node.nudge();
    until("the desktop knows the phone is removed", || {
        let v = desk.with(|a| a.contacts(desk.node.key()));
        v.len() == 1 && v[0].name == "Laptop"
    })
    .await;
    let new = laptop.with(|a| recipe(a, "Hemligt"));
    laptop.node.nudge();
    until("the desktop still gets things", || {
        desk.with(|a| Ok(a.recipe(&new, None, None).is_ok()))
    })
    .await;
    assert!(phone.with(|a| Ok(a.recipe(&new, None, None).is_err())));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_friend_gets_the_lists_shared_and_nothing_else() {
    let (mine, theirs) = (device("Mine").await, device("Theirs").await);
    mine.with(|a| a.set_my_name("Kim"));
    mine.with(|a| recipe(a, "Privat"));
    let (shared, private) = mine.with(|a| {
        let s = a.save_list(None, "Helgen")?;
        a.add_list_item(&s, "2 dl mjölk")?;
        let p = a.save_list(None, "Presenter")?;
        a.add_list_item(&p, "bok")?;
        Ok((s, p))
    });
    let code = mine.node.invite(Kind::Friend).await.unwrap();
    assert_eq!(look(&code).unwrap().who, "Kim");
    theirs.node.pair(&code).await.unwrap();
    let friend = mine.with(|a| a.peers_view(mine.node.key())).friends[0]
        .id
        .clone();
    assert!(theirs.lists().is_empty());
    mine.with(|a| a.share_list(&shared, &friend, true));
    mine.node.nudge();
    let helgen = |items: &[&str]| {
        vec![(
            "Helgen".to_string(),
            items.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        )]
    };
    until("the list", || theirs.lists() == helgen(&["mjölk 2 dl"])).await;
    // only that
    assert_eq!(theirs.with(|a| a.counts()).recipes, 0);
    let kim = theirs.with(|a| a.peers_view(theirs.node.key())).friends;
    assert_eq!((kim[0].name.as_str(), kim[0].lists.len()), ("Kim", 1));

    // both write on it at once
    let item = theirs.with(|a| a.list(&shared)).sections[0].items[0]
        .id
        .clone();
    theirs.with(|a| {
        a.add_list_item(&shared, "ost")?;
        a.check_list_item(&item, true)
    });
    mine.with(|a| a.add_list_item(&shared, "bröd"));
    theirs.node.nudge();
    mine.node.nudge();
    let both = helgen(&["[mjölk]", "bröd", "ost"]);
    until("the same on both", || {
        theirs.lists() == both && mine.lists().iter().any(|l| *l == both[0])
    })
    .await;

    // when all is the same nothing more is written, however often they meet
    tokio::time::sleep(Duration::from_millis(300)).await;
    let before = (mine.with(|a| a.version()), theirs.with(|a| a.version()));
    for _ in 0..3 {
        mine.node.meet_all().await;
        theirs.node.meet_all().await;
    }
    assert_eq!(
        before,
        (mine.with(|a| a.version()), theirs.with(|a| a.version()))
    );

    // asking for more than one may
    let c = theirs
        .node
        .connect(mine.node.endpoint.addr())
        .await
        .unwrap();
    for ask in [
        Ask::Give {
            have: BTreeMap::new(),
        },
        Ask::Missing,
        Ask::Take { ops: vec![] },
        Ask::Stamp {
            device: "x".into(),
            seq: 1,
        },
    ] {
        assert!(matches!(call(&c, &ask, &[]).await, Err(Error::Refused(w)) if w == "stranger"));
    }
    // a list of mine that isn't shared can't be written to by naming it
    let mut forged = theirs.with(|a| a.lists_for(&kim[0].id));
    forged[0].id = private.clone();
    for r in &mut forged[0].rows {
        if r.tbl == "list" {
            r.id = private.clone();
        }
    }
    call(&c, &Ask::Lists { lists: forged }, &[]).await.unwrap();
    assert!(
        mine.lists()
            .contains(&("Presenter".into(), vec!["bok".into()]))
    );
    // nor a stranger anything
    let stranger = device("X").await;
    let c = stranger
        .node
        .connect(mine.node.endpoint.addr())
        .await
        .unwrap();
    assert!(call(&c, &Ask::Lists { lists: vec![] }, &[]).await.is_err());

    // no longer shared: each keeps their own
    mine.with(|a| a.share_list(&shared, &friend, false));
    mine.with(|a| a.add_list_item(&shared, "hemligt"));
    theirs.with(|a| a.add_list_item(&shared, "eget"));
    for _ in 0..2 {
        mine.node.meet_all().await;
        theirs.node.meet_all().await;
    }
    assert!(!format!("{:?}", theirs.lists()).contains("hemligt"));
    assert!(!format!("{:?}", mine.lists()).contains("eget"));
    // removed on their side it stays removed, though shared again
    theirs.with(|a| a.delete_list(&shared));
    mine.with(|a| a.share_list(&shared, &friend, true));
    mine.node.meet_all().await;
    assert!(theirs.lists().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restored_database_parts_from_its_old_numbers() {
    let (a, b) = (device("A").await, device("B").await);
    b.node
        .pair(&a.node.invite(Kind::Own).await.unwrap())
        .await
        .unwrap();
    until("they met", || {
        b.with(|x| x.contacts(b.node.key())).len() == 1
    })
    .await;
    a.with(|x| x.save_list(None, "Först"));
    a.node.nudge();
    until("first", || b.lists().len() == 1).await;
    let old = std::env::temp_dir().join(format!("frisk-old-{}", a.node.key()));
    std::fs::create_dir_all(&old).unwrap();
    a.with(|x| x.write_backup(old.join("copy.frisk")));
    std::fs::copy(a.dir.join("device.key"), old.join("device.key")).unwrap();
    a.with(|x| {
        x.save_list(None, "Efter kopian")?;
        x.save_list(None, "Och en till")
    });
    a.node.nudge();
    until("three", || b.lists().len() == 3).await;
    a.node.stop().await;
    // the database of the copy in place of the one it was, and used
    unzip(&old.join("copy.frisk"), &old.join("frisk.db"));
    let r = device_in("A", old).await;
    r.with(|x| x.save_list(None, "På den gamla"));
    r.node.nudge();
    until("all four on both", || {
        r.lists().len() == 4 && b.lists().len() == 4
    })
    .await;
}

fn unzip(from: &Path, to: &Path) {
    let mut z = zip::ZipArchive::new(std::fs::File::open(from).unwrap()).unwrap();
    std::io::copy(
        &mut z.by_name("frisk.db").unwrap(),
        &mut std::fs::File::create(to).unwrap(),
    )
    .unwrap();
}
