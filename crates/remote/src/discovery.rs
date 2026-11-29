//! Finding the other MDMs on the local network (#2141): DNS-SD over multicast DNS, service
//! `_mdm._tcp`. While its remote control listens, an MDM announces itself on the addresses it
//! listens on (local network addresses only, as the remote control itself); while Send to
//! device's window is open, it looks for the others.
//!
//! Discovery only lists: a device found is never trusted for it. Sending still needs a pairing
//! (its code), and the certificate pinned then; an announcement can be made by anyone on the
//! network, so it carries nothing secret and gives nothing but a name and an address to try.
//!
//! An announcement: instance `mdm-<id>` (the install's random id), its addresses and port, and
//! TXT `v=1`, `id=<id>`, `n=<name>` (the name it pairs under), `ed=<edition>`.
//!
//! Multicast DNS listens on every address (`0.0.0.0:5353`, as the protocol needs), which is
//! why nothing here opens a socket until the remote control listens on a local network address
//! (an announcement) or the user looks for devices; never for a remote control on `127.0.0.1`
//! alone, nor in a test ([`crate::loopback_only`]). Tests use [`Transport::Memory`]: the same
//! announcements and look-ups, within the process.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::edition::Edition;

/// The service type.
pub const SERVICE: &str = "_mdm._tcp.local.";
/// How long a look goes on once nobody asks for its results.
const LOOK: Duration = Duration::from_secs(60);

/// An MDM found on the network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Its install's id (the one a paired MDM's `instance` is).
    pub id: String,
    pub name: String,
    pub edition: Edition,
    /// Its remote control's addresses, the most likely reached first (`addrs::rank`).
    pub urls: Vec<String>,
}

/// How announcements travel.
#[derive(Clone, Default)]
pub enum Transport {
    /// Multicast DNS on the local network.
    #[default]
    Mdns,
    /// Within this process only, through a shared list (tests): nothing is opened.
    Memory(Memory),
    /// None: nothing announced, nothing found.
    Off,
}

/// [`Transport::Memory`]'s list of announcements, by install id.
pub type Memory = Arc<Mutex<HashMap<String, Found>>>;

/// The daemon, the announcement and the look going on.
#[derive(Default)]
pub struct Discovery {
    pub transport: Transport,
    daemon: Option<mdns_sd::ServiceDaemon>,
    /// The daemon couldn't start (the port taken without sharing): not tried again.
    failed: bool,
    announced: Option<String>,
    /// What was found, by full name, while a look goes on; and when it was last asked for.
    found: Arc<Mutex<HashMap<String, Found>>>,
    looking: Arc<Mutex<Option<Instant>>>,
}

/// The addresses discovery uses: the local network's of this computer's adapters, and its
/// own (`127.0.0.1`, which reaches the MDMs on this computer).
fn interfaces() -> Vec<IpAddr> {
    let mut ips: Vec<IpAddr> = crate::addrs::chosen("", &mdm_engine::net::adapters());
    ips.push(IpAddr::from([127, 0, 0, 1]));
    ips
}

impl Discovery {
    fn daemon(&mut self) -> Option<&mdns_sd::ServiceDaemon> {
        if !matches!(self.transport, Transport::Mdns) {
            return None;
        }
        // Its sockets listen on every address: never where only this computer may be bound.
        if self.daemon.is_none() && !self.failed && !crate::may_bind(IpAddr::from([0, 0, 0, 0])) {
            self.failed = true;
        }
        if self.daemon.is_none() && !self.failed {
            match mdns_sd::ServiceDaemon::new() {
                Ok(d) => {
                    // Only the local network's interfaces (and this computer's): never one
                    // the internet reaches.
                    let _ = d.disable_interface(mdns_sd::IfKind::All);
                    let _ = d.enable_interface(
                        interfaces()
                            .into_iter()
                            .map(mdns_sd::IfKind::Addr)
                            .collect::<Vec<_>>(),
                    );
                    self.daemon = Some(d);
                }
                Err(e) => {
                    tracing::info!("send to device: no discovery on the network: {e}");
                    self.failed = true;
                }
            }
        }
        self.daemon.as_ref()
    }

    /// Announce this MDM, `id`, as `name` at `addrs` (its remote control's) on `port`; nothing
    /// for addresses that aren't the local network's or this computer's.
    pub fn announce(
        &mut self,
        id: &str,
        name: &str,
        edition: Edition,
        addrs: &[IpAddr],
        port: u16,
    ) {
        self.withdraw();
        // On the network: its local network addresses only, never for a remote control on
        // 127.0.0.1 alone (nothing is opened then). Within the process: any of them.
        let memory = !matches!(self.transport, Transport::Mdns);
        let addrs: Vec<IpAddr> = addrs
            .iter()
            .copied()
            .filter(|ip| crate::client::allowed(*ip) && (memory || !ip.is_loopback()))
            .collect();
        if addrs.is_empty() {
            return;
        }
        match &self.transport {
            Transport::Off => return,
            Transport::Memory(list) => {
                let mut ips = addrs.clone();
                ips.sort_by_key(|ip| crate::addrs::rank(*ip));
                list.lock().unwrap().insert(
                    id.to_owned(),
                    Found {
                        id: id.to_owned(),
                        name: crate::devices::clean_name(name),
                        edition,
                        urls: ips.iter().map(|ip| crate::addrs::url(*ip, port)).collect(),
                    },
                );
                self.announced = Some(id.to_owned());
                return;
            }
            Transport::Mdns => {}
        }
        let edition = match edition {
            Edition::Play => "play",
            _ => "full",
        };
        let instance = format!("mdm-{id}");
        let host = format!("{instance}.local.");
        let txt = [("v", "1"), ("id", id), ("n", name), ("ed", edition)];
        let Some(d) = self.daemon() else { return };
        match mdns_sd::ServiceInfo::new(SERVICE, &instance, &host, &addrs[..], port, &txt[..]) {
            Ok(info) => {
                let full = info.get_fullname().to_owned();
                if d.register(info).is_ok() {
                    self.announced = Some(full);
                }
            }
            Err(e) => tracing::info!("send to device: not announced: {e}"),
        }
    }

    /// Stop announcing.
    pub fn withdraw(&mut self) {
        let Some(full) = self.announced.take() else {
            return;
        };
        match (&self.transport, &self.daemon) {
            (Transport::Memory(list), _) => {
                list.lock().unwrap().remove(&full);
            }
            (Transport::Mdns, Some(d)) => {
                let _ = d.unregister(&full);
            }
            _ => {}
        }
    }

    /// What was found so far, other than `own` (this install); and whether a look must start
    /// ([`Discovery::start_look`]: none goes on). Nothing is opened here: it is cheap, and called
    /// from the window's thread.
    pub fn found(&mut self, own: &str) -> (Vec<Found>, bool) {
        let source = match &self.transport {
            Transport::Mdns => None,
            Transport::Memory(list) => Some(list.clone()),
            Transport::Off => return (Vec::new(), false),
        };
        if let Some(list) = source {
            let mut list: Vec<Found> = list
                .lock()
                .unwrap()
                .values()
                .filter(|f| f.id != own)
                .cloned()
                .collect();
            list.sort_by_key(|f| (f.name.to_lowercase(), f.id.clone()));
            return (list, false);
        }
        let start = {
            let mut l = self.looking.lock().unwrap();
            let start = l.is_none();
            *l = Some(Instant::now());
            start
        };
        let mut list: Vec<Found> = self
            .found
            .lock()
            .unwrap()
            .values()
            .filter(|f| f.id != own)
            .cloned()
            .collect();
        list.sort_by_key(|f| (f.name.to_lowercase(), f.id.clone()));
        list.dedup_by(|a, b| a.id == b.id);
        (list, start)
    }

    /// Start looking (the daemon started first when it isn't): off the window's thread, as it
    /// opens sockets and reads the adapters.
    pub fn start_look(&mut self) {
        let (found, looking) = (self.found.clone(), self.looking.clone());
        let Some(d) = self.daemon() else {
            *looking.lock().unwrap() = None;
            return;
        };
        match d.browse(SERVICE) {
            Ok(rx) => {
                let d = d.clone();
                let started = std::thread::Builder::new()
                    .name("mdm-discovery".into())
                    .spawn(move || look(&d, &rx, &found, &looking));
                if started.is_err() {
                    *self.looking.lock().unwrap() = None;
                }
            }
            Err(_) => *looking.lock().unwrap() = None,
        }
    }
}

/// Read what the look finds, until nobody asked for it for [`LOOK`].
fn look(
    d: &mdns_sd::ServiceDaemon,
    rx: &mdns_sd::Receiver<mdns_sd::ServiceEvent>,
    found: &Mutex<HashMap<String, Found>>,
    looking: &Mutex<Option<Instant>>,
) {
    loop {
        let idle = looking.lock().unwrap().is_none_or(|t| t.elapsed() > LOOK);
        if idle {
            break;
        }
        match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(mdns_sd::ServiceEvent::ServiceResolved(s)) => {
                if let Some(f) = read(&s) {
                    found.lock().unwrap().insert(s.fullname.clone(), f);
                }
            }
            Ok(mdns_sd::ServiceEvent::ServiceRemoved(_, full)) => {
                found.lock().unwrap().remove(&full);
            }
            Ok(_) => {}
            Err(mdns_sd::RecvTimeoutError::Timeout) => {}
            Err(mdns_sd::RecvTimeoutError::Disconnected) => break,
        }
    }
    let _ = d.stop_browse(SERVICE);
    found.lock().unwrap().clear();
    *looking.lock().unwrap() = None;
}

/// An announcement as a [`Found`]: its local network addresses (and this computer's) only.
fn read(s: &mdns_sd::ResolvedService) -> Option<Found> {
    let id = s.get_property_val_str("id")?.trim();
    if id.is_empty() || id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let name = crate::devices::clean_name(s.get_property_val_str("n").unwrap_or_default());
    let edition = match s.get_property_val_str("ed") {
        Some("full") | None => Edition::Full,
        Some("play") => Edition::Play,
        Some(_) => Edition::Unknown,
    };
    let mut ips: Vec<IpAddr> = s
        .get_addresses()
        .iter()
        .map(|a| a.to_ip_addr())
        .filter(|ip| crate::client::allowed(*ip))
        .collect();
    ips.sort_by_key(|ip| crate::addrs::rank(*ip));
    ips.dedup();
    if ips.is_empty() || s.port == 0 {
        return None;
    }
    Some(Found {
        id: id.to_owned(),
        name: if name.is_empty() { id.to_owned() } else { name },
        edition,
        urls: ips
            .iter()
            .map(|ip| crate::addrs::url(*ip, s.port))
            .collect(),
    })
}
