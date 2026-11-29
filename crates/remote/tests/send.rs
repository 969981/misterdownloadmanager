//! Send to device (#2141) end to end on this computer (127.0.0.1 only): one MDM pairs with
//! another's remote control, sends it an address with its cookies, hands it a file, is refused
//! by a Play edition's YouTube rule, sees a changed certificate refused, and unpairs.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mdm_remote::client::{self, Error, Send};
use mdm_remote::{Config, Edition, Remote, Status, What};

/// The test's "network": the announcements of every MDM in this test process.
fn network() -> mdm_remote::discovery::Memory {
    static NET: std::sync::OnceLock<mdm_remote::discovery::Memory> = std::sync::OnceLock::new();
    NET.get_or_init(Default::default).clone()
}

struct Mdm {
    remote: Remote,
    base: String,
    seen: Arc<Mutex<Vec<mdm_ipc::Command>>>,
    dir: tempfile::TempDir,
}

/// An MDM on 127.0.0.1, any port, named `name`, whose stand-in app puts handed-over files in
/// `<dir>/Downloads` and records every command.
fn mdm(rt: &tokio::runtime::Runtime, name: &str, edition: Edition) -> Mdm {
    let dir = tempfile::tempdir().unwrap();
    let downloads = dir.path().join("Downloads");
    let (tx, rx) = std::sync::mpsc::channel::<mdm_ipc::Incoming>();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        while let Ok(inc) = rx.recv() {
            let answer = match &inc.cmd.received {
                Some(mdm_ipc::Received::Where { .. }) => {
                    serde_json::json!({ "dir": downloads }).to_string()
                }
                Some(mdm_ipc::Received::Placed { .. }) => r#"{"id":7}"#.to_owned(),
                None => r#"{"id":3}"#.to_owned(),
            };
            log.lock().unwrap().push(inc.cmd);
            if let Some(r) = inc.reply {
                let _ = r.send(answer);
            }
        }
    });
    let sink = mdm_ipc::Sink::new(tx, Arc::new(|| {}));
    let texts: mdm_remote::Texts = Arc::new(|_: &str| mdm_remote::PageTexts::default());
    // Tests listen on 127.0.0.1 only (a bind elsewhere panics), and find each other within the
    // process: no multicast socket, no firewall question.
    mdm_remote::loopback_only(true);
    let remote = Remote::new(rt.handle().clone(), dir.path().join("remote"), sink, texts);
    remote.set_discovery(mdm_remote::discovery::Transport::Memory(network()));
    remote.apply(Config {
        on: true,
        port: 0,
        listen: "127.0.0.1".into(),
        hosts: Vec::new(),
        name: name.into(),
        edition,
    });
    let Status::Listening(addrs) = remote.status() else {
        panic!("not listening: {:?}", remote.status());
    };
    let base = format!("https://127.0.0.1:{}/", addrs[0].port());
    Mdm {
        remote,
        base,
        seen,
        dir,
    }
}

/// A pending result, waited for (10 s at most).
fn wait<T>(slot: &mdm_remote::Pending<T>) -> T {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(v) = slot.lock().unwrap().take() {
            return v;
        }
        assert!(Instant::now() < until, "no result in time");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The pairing's own pace: one try a second from one address (all of these are 127.0.0.1).
fn pace() {
    std::thread::sleep(mdm_remote::pairing::PACE + Duration::from_millis(50));
}

/// `from` paired with `to` (a code shown there).
fn pair(from: &Mdm, to: &Mdm) -> mdm_remote::Peer {
    let code = to.remote.start_pairing();
    wait(&from.remote.pair_with(&to.base, &code, None)).expect("paired")
}

#[test]
fn pair_then_send_an_address_with_its_cookies() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let desk = mdm(&rt, "Desk", Edition::Full);
    let laptop = mdm(&rt, "Laptop", Edition::Full);
    let peer = pair(&desk, &laptop);
    assert_eq!(peer.name, "Laptop", "its own name, from /api/about");
    assert_eq!(peer.edition, Edition::Full);
    assert_eq!(peer.instance, laptop.remote.instance());
    assert_eq!(
        laptop.remote.devices()[0].name,
        "Desk",
        "paired under this MDM's name"
    );
    // A wrong code is refused with the tries left.
    let code = laptop.remote.start_pairing();
    let wrong = if code == "00000000" {
        "11111111"
    } else {
        "00000000"
    };
    pace();
    assert_eq!(
        wait(&desk.remote.pair_with(&laptop.base, wrong, None)),
        Err(Error::WrongCode { left: 4 })
    );
    laptop.remote.stop_pairing();
    let job = desk
        .remote
        .send(
            &peer.id,
            What::Address(Send {
                url: "https://files.example/a.zip".into(),
                referer: Some("https://files.example/page".into()),
                cookies: Some("sid=secret".into()),
                user_agent: Some("Agent/1".into()),
                name: Some("../a.zip".into()),
            }),
        )
        .unwrap();
    assert_eq!(wait(&job.result), Ok(Some(3)));
    let seen = laptop.seen.lock().unwrap();
    let add = seen.iter().find(|c| c.url.is_some()).expect("added there");
    assert_eq!(add.url.as_deref(), Some("https://files.example/a.zip"));
    assert_eq!(add.cookies.as_deref(), Some("sid=secret"));
    assert_eq!(add.referer.as_deref(), Some("https://files.example/page"));
    assert_eq!(add.user_agent.as_deref(), Some("Agent/1"));
    assert_eq!(add.name.as_deref(), Some(".._a.zip"), "a plain name only");
    assert!(add.remote && !add.later, "a paired device's, started now");
}

#[test]
fn a_file_is_handed_over_whole_and_checked() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let desk = mdm(&rt, "Desk", Edition::Full);
    let phone = mdm(&rt, "Phone", Edition::Play);
    let peer = pair(&desk, &phone);
    // Three pieces and a bit.
    let body: Vec<u8> = (0..(client::CHUNK * 3 + 1234))
        .map(|i| (i % 251) as u8)
        .collect();
    let src = desk.dir.path().join("talk.mp4");
    std::fs::write(&src, &body).unwrap();
    let job = desk
        .remote
        .send(
            &peer.id,
            What::File {
                path: src.clone(),
                name: "talk.mp4".into(),
            },
        )
        .unwrap();
    assert_eq!(wait(&job.result), Ok(Some(7)));
    let placed = phone.dir.path().join("Downloads").join("talk.mp4");
    assert_eq!(std::fs::read(&placed).unwrap(), body);
    let seen = phone.seen.lock().unwrap();
    let got = seen
        .iter()
        .find_map(|c| match &c.received {
            Some(mdm_ipc::Received::Placed { path, size, from }) => Some((path, *size, from)),
            _ => None,
        })
        .expect("told the app");
    assert_eq!(got.0, &placed);
    assert_eq!(got.1, body.len() as u64);
    assert_eq!(got.2, "Desk");
    drop(seen);
    // Sent again: a file of its own, the first kept.
    let job = desk
        .remote
        .send(
            &peer.id,
            What::File {
                path: src,
                name: "talk.mp4".into(),
            },
        )
        .unwrap();
    assert_eq!(wait(&job.result), Ok(Some(7)));
    let names: Vec<String> = std::fs::read_dir(phone.dir.path().join("Downloads"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names.iter().all(|n| !n.ends_with(".mdmpart")), "{names:?}");
}

#[test]
fn the_play_edition_never_takes_a_youtube_address() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let desk = mdm(&rt, "Desk", Edition::Full);
    let phone = mdm(&rt, "Phone", Edition::Play);
    let peer = pair(&desk, &phone);
    assert_eq!(peer.edition, Edition::Play);
    let yt = Send {
        url: "https://www.youtube.com/watch?v=x".into(),
        ..Default::default()
    };
    // The sender knows: it doesn't send it (the file goes instead).
    let job = desk
        .remote
        .send(&peer.id, What::Address(yt.clone()))
        .unwrap();
    assert_eq!(wait(&job.result), Err(Error::Refuses("youtube.com".into())));
    // A sender that thinks it's the full edition: refused by the phone itself.
    let mut stale = peer.clone();
    stale.edition = Edition::Full;
    let got = rt.block_on(client::send(&stale, &yt));
    assert_eq!(got, Err(Error::Refuses("youtube.com".into())));
    let gv = Send {
        url: "https://rr1---sn-x.googlevideo.com/videoplayback?id=1".into(),
        ..Default::default()
    };
    assert!(matches!(
        rt.block_on(client::send(&stale, &gv)),
        Err(Error::Refuses(_))
    ));
    assert!(
        phone.seen.lock().unwrap().iter().all(|c| c.url.is_none()),
        "nothing reached its app"
    );
    // Any other address goes.
    let other = Send {
        url: "https://files.example/a.zip".into(),
        ..Default::default()
    };
    assert_eq!(rt.block_on(client::send(&peer, &other)), Ok(Some(3)));
}

#[test]
fn another_certificate_is_refused_and_unpairing_works_both_ways() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let desk = mdm(&rt, "Desk", Edition::Full);
    let laptop = mdm(&rt, "Laptop", Edition::Full);
    let other = mdm(&rt, "Other", Edition::Full);
    let peer = pair(&desk, &laptop);
    // Another MDM at its address: its certificate isn't the one pinned.
    let mut moved = peer.clone();
    moved.url = other.base.clone();
    assert_eq!(rt.block_on(client::about(&moved)), Err(Error::CertChanged));
    // A QR code's fingerprint that isn't the one shown: refused before the code is sent.
    let code = laptop.remote.start_pairing();
    let wrong_pin = "ab".repeat(32);
    assert_eq!(
        wait(&desk.remote.pair_with(&laptop.base, &code, Some(&wrong_pin))),
        Err(Error::CertChanged)
    );
    let right_pin = laptop.remote.fingerprint().unwrap();
    pace();
    assert!(wait(&desk.remote.pair_with(&laptop.base, &code, Some(&right_pin))).is_ok());
    assert_eq!(laptop.remote.devices().len(), 2);
    // Unpaired there: refused here next time, and forgotten.
    let peer = desk.remote.peers()[0].clone();
    for d in laptop.remote.devices() {
        laptop.remote.remove(&d.id);
    }
    let job = desk
        .remote
        .send(
            &peer.id,
            What::Address(Send {
                url: "https://files.example/b.zip".into(),
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(wait(&job.result), Err(Error::Unpaired));
    assert!(desk.remote.peers().is_empty());
    // Unpaired here: there too.
    pace();
    let peer = pair(&desk, &laptop);
    assert_eq!(laptop.remote.devices().len(), 1);
    desk.remote.forget_peer(&peer.id);
    let until = Instant::now() + Duration::from_secs(10);
    while !laptop.remote.devices().is_empty() {
        assert!(Instant::now() < until, "not unpaired there");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn only_local_network_addresses_are_paired_with() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let desk = mdm(&rt, "Desk", Edition::Full);
    assert_eq!(
        wait(&desk.remote.pair_with("8.8.8.8", "12345678", None)),
        Err(Error::NotLocal)
    );
}

#[test]
fn devices_find_each_other_and_paired_ones_leave_the_list() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let desk = mdm(&rt, "Desk", Edition::Full);
    let phone = mdm(&rt, "Phone", Edition::Play);
    let found = desk.remote.found();
    let it = found
        .iter()
        .find(|f| f.id == phone.remote.instance())
        .expect("the phone is found");
    assert_eq!(it.name, "Phone");
    assert_eq!(it.edition, Edition::Play);
    assert_eq!(it.urls, std::slice::from_ref(&phone.base));
    assert!(
        found.iter().all(|f| f.id != desk.remote.instance()),
        "never itself"
    );
    // Found is not trusted: sending still needs a pairing.
    assert!(desk.remote.peers().is_empty());
    pair(&desk, &phone);
    assert!(
        desk.remote
            .found()
            .iter()
            .all(|f| f.id != phone.remote.instance()),
        "paired: listed with the paired ones only"
    );
    // Off: withdrawn.
    phone.remote.stop();
    assert!(
        desk.remote
            .found()
            .iter()
            .all(|f| f.id != phone.remote.instance()),
        "stopped: no longer found"
    );
}

/// The check every test here runs under: a test that listens anywhere but on 127.0.0.1 fails.
#[test]
#[should_panic(expected = "tests listen on 127.0.0.1 only")]
fn a_test_listening_on_the_network_fails() {
    mdm_remote::loopback_only(true);
    assert!(mdm_remote::may_bind(std::net::IpAddr::from([127, 0, 0, 1])));
    mdm_remote::may_bind(std::net::IpAddr::from([192, 168, 1, 20]));
}
