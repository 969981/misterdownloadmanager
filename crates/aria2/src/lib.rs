//! Mister Download Manager as an aria2 RPC server (#2171): programs that hand downloads to
//! aria2 over its JSON-RPC (AriaNg and the other web front-ends, browser add-ons that send to
//! aria2, NAS tools, scripts) hand them to MDM instead, with no change on their side.
//!
//! Built from aria2's public manual (its RPC interface), not from its code:
//!
//! * [`rpc`]: the requests and batches, the methods, the `token:` secret ([`rpc::Auth`]).
//! * [`options`]: aria2's options read into MDM's (`dir`, `out`, `header`, `split`…).
//! * [`notify`]: the WebSocket notifications, from what changed in the downloads.
//! * The server (feature `server`): `/jsonrpc` over HTTP (POST, and GET with Base64 params) and
//!   WebSocket, on `127.0.0.1` and, when the user allows the local network, the remote
//!   control's addresses too (never every address at once). Off by default (Options → Remote →
//!   aria2 RPC...).
//!
//! Every call goes to the app as an [`mdm_ipc::aria2::Ask`] through its command channel, and a
//! download added so is like any other of MDM's (its category, queue, list and notices).
//! Security: docs/aria2-rpc.md#security.

pub mod notify;
pub mod options;
pub mod rpc;

#[cfg(feature = "server")]
mod http;
#[cfg(feature = "server")]
pub use server::*;

#[cfg(feature = "server")]
mod server {
    use std::collections::HashMap;
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, Weak};
    use std::time::{Duration, Instant};

    use crate::rpc::Backend;

    /// aria2's own port: what its programs try first.
    pub const PORT: u16 = 6800;
    /// How long the app gets to answer a call.
    pub const ANSWER_WAIT: Duration = Duration::from_secs(5);

    /// Where and whether to listen, and the secret.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct Config {
        pub on: bool,
        /// 0: any free port (tests).
        pub port: u16,
        /// The local network addresses to listen on besides 127.0.0.1 (the user allowed the
        /// local network): the remote control's.
        pub network: Vec<IpAddr>,
        /// Names besides the addresses a request may be sent to (`Host`), as the remote
        /// control's.
        pub hosts: Vec<String>,
        /// The secret every call carries (`token:<secret>`); never empty while on.
        pub secret: String,
        /// Web pages of other sites may call it (AriaNg opened in a browser tab), as aria2's
        /// `--rpc-allow-origin-all`; without it only programs, browser add-ons and pages of
        /// the server itself may.
        pub pages: bool,
    }

    /// What the server is doing.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum Status {
        Off,
        Listening(Vec<SocketAddr>),
        /// The port is taken by another program (aria2 itself, often).
        PortInUse(u16),
        Failed(String),
        /// On, but no secret: nothing listens until one is set.
        NoSecret,
    }

    /// The app through its command channel.
    pub struct SinkBackend(pub mdm_ipc::Sink);

    impl Backend for SinkBackend {
        fn ask(&self, ask: mdm_ipc::aria2::Ask) -> Option<mdm_ipc::aria2::Answer> {
            let line = self.0.ask(
                mdm_ipc::Command {
                    aria2: Some(ask),
                    ..Default::default()
                },
                ANSWER_WAIT,
            )?;
            serde_json::from_str(&line).ok()
        }
    }

    /// The server: one per app, cheap to clone.
    #[derive(Clone)]
    pub struct Server {
        pub(crate) inner: Arc<Inner>,
    }

    pub(crate) struct Inner {
        pub(crate) rt: tokio::runtime::Handle,
        pub(crate) backend: Arc<dyn Backend + Send + Sync>,
        pub(crate) state: Mutex<State>,
        pub(crate) info: Mutex<crate::rpc::Info>,
        /// Callers that sent a wrong secret, by address and page: until when they are paced.
        pub(crate) paced: Mutex<HashMap<(IpAddr, String), Instant>>,
        /// The notifications, to every open WebSocket.
        pub(crate) notes: tokio::sync::broadcast::Sender<String>,
        /// Open WebSockets: the downloads are looked at only while there are some.
        pub(crate) sockets: AtomicUsize,
        /// Look now (a call changed something, a WebSocket opened).
        pub(crate) nudge: tokio::sync::Notify,
    }

    #[derive(Default)]
    pub(crate) struct State {
        pub(crate) config: Config,
        pub(crate) status: Option<Status>,
        tasks: Vec<tokio::task::JoinHandle<()>>,
        /// Counts the restarts: a connection (a WebSocket) still open from before one is closed.
        pub(crate) generation: u64,
    }

    /// The most callers paced at once; more are refused until some are past their pace.
    const PACED_MOST: usize = 256;
    /// How long a caller waits after a wrong secret before one is read again.
    pub const PACE: Duration = Duration::from_secs(1);
    /// The most WebSockets open at once.
    pub const MAX_SOCKETS: usize = 64;

    impl Server {
        /// A server for the app behind `backend` (`version`: MDM's), off until
        /// [`Server::apply`] turns it on.
        pub fn new(
            rt: tokio::runtime::Handle,
            backend: Arc<dyn Backend + Send + Sync>,
            version: &str,
        ) -> Server {
            let (notes, _) = tokio::sync::broadcast::channel(256);
            let session = {
                use std::hash::{BuildHasher, Hasher};
                let mut h = std::collections::hash_map::RandomState::new().build_hasher();
                h.write_u64(u64::from(std::process::id()));
                format!("{:016x}{:016x}", h.finish(), h.finish().rotate_left(17))
            };
            let inner = Arc::new(Inner {
                rt: rt.clone(),
                backend,
                state: Mutex::default(),
                info: Mutex::new(crate::rpc::Info {
                    session,
                    version: version.to_owned(),
                    ..Default::default()
                }),
                paced: Mutex::default(),
                notes,
                sockets: AtomicUsize::new(0),
                nudge: tokio::sync::Notify::new(),
            });
            rt.spawn(watch(Arc::downgrade(&inner)));
            Server { inner }
        }

        /// Listen as `config` says (started, stopped or moved when it changed).
        pub fn apply(&self, config: Config) {
            let mut st = self.inner.state.lock().unwrap();
            if st.config == config && st.status.is_some() {
                return;
            }
            st.config = config;
            Inner::restart(&self.inner, &mut st);
        }

        pub fn status(&self) -> Status {
            self.inner
                .state
                .lock()
                .unwrap()
                .status
                .clone()
                .unwrap_or(Status::Off)
        }

        /// The address programs are given (`http://127.0.0.1:6800/jsonrpc`) while it listens.
        pub fn url(&self) -> Option<String> {
            match self.status() {
                Status::Listening(addrs) => addrs
                    .iter()
                    .find(|a| a.ip().is_loopback())
                    .map(|a| format!("http://{a}/jsonrpc")),
                _ => None,
            }
        }

        /// Stop listening (the app quits).
        pub fn stop(&self) {
            let mut st = self.inner.state.lock().unwrap();
            st.config.on = false;
            Inner::restart(&self.inner, &mut st);
        }
    }

    impl Inner {
        fn restart(this: &Arc<Inner>, st: &mut State) {
            for t in st.tasks.drain(..) {
                t.abort();
            }
            st.generation += 1;
            this.paced.lock().unwrap().clear();
            if !st.config.on {
                st.status = Some(Status::Off);
                return;
            }
            if st.config.secret.trim().is_empty() {
                st.status = Some(Status::NoSecret);
                return;
            }
            let mut ips = vec![IpAddr::V4(Ipv4Addr::LOCALHOST)];
            for ip in &st.config.network {
                if !ip.is_unspecified() && !ips.contains(ip) && mdm_remote::may_bind(*ip) {
                    ips.push(*ip);
                }
            }
            let mut failure = None;
            let mut addrs = Vec::new();
            for ip in ips {
                if !mdm_remote::may_bind(ip) {
                    continue;
                }
                let l = match std::net::TcpListener::bind((ip, st.config.port)) {
                    Ok(l) => l,
                    Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                        failure = Some(Status::PortInUse(st.config.port));
                        continue;
                    }
                    Err(e) => {
                        failure.get_or_insert(Status::Failed(e.to_string()));
                        continue;
                    }
                };
                let Ok(addr) = l.local_addr() else { continue };
                if l.set_nonblocking(true).is_err() {
                    continue;
                }
                let state = crate::http::State {
                    inner: this.clone(),
                    generation: st.generation,
                    secret: st.config.secret.clone(),
                    hosts: st.config.hosts.clone(),
                    pages: st.config.pages,
                };
                st.tasks.push(this.rt.spawn(async move {
                    let Ok(tcp) = tokio::net::TcpListener::from_std(l) else {
                        return;
                    };
                    let app = crate::http::router(Arc::new(state))
                        .into_make_service_with_connect_info::<SocketAddr>();
                    if let Err(e) = axum::serve(tcp, app).await {
                        tracing::warn!("aria2 RPC stopped: {e}");
                    }
                }));
                addrs.push(addr);
            }
            {
                let mut info = this.info.lock().unwrap();
                info.port = addrs.first().map_or(st.config.port, SocketAddr::port);
                info.network = addrs.iter().any(|a| !a.ip().is_loopback());
                info.pages = st.config.pages;
            }
            // 127.0.0.1 is the one that must work: without it, nothing does.
            if !addrs.iter().any(|a| a.ip().is_loopback()) {
                for t in st.tasks.drain(..) {
                    t.abort();
                }
                tracing::warn!("aria2 RPC: not listening ({failure:?})");
                st.status = Some(failure.unwrap_or(Status::Failed("no address".into())));
                return;
            }
            tracing::info!("aria2 RPC: listening on {addrs:?}");
            st.status = Some(Status::Listening(addrs));
        }

        /// Whether `key` is paced now (and room to remember one more).
        pub(crate) fn is_paced(&self, key: &(IpAddr, String)) -> bool {
            let now = Instant::now();
            let mut p = self.paced.lock().unwrap();
            if p.len() >= PACED_MOST {
                p.retain(|_, until| *until > now);
                if p.len() >= PACED_MOST && !p.contains_key(key) {
                    // Hundreds of callers guessing at once: none more until they slow.
                    return true;
                }
            }
            p.get(key).is_some_and(|until| *until > now)
        }

        /// `key` sent a wrong secret: paced from now.
        pub(crate) fn pace(&self, key: (IpAddr, String)) {
            tracing::info!("aria2 RPC: a wrong or missing secret ({})", key.0);
            self.paced
                .lock()
                .unwrap()
                .insert(key, Instant::now() + PACE);
        }
    }

    /// While WebSockets are open: the downloads every second (or at once when nudged), and the
    /// notifications of what changed.
    async fn watch(weak: Weak<Inner>) {
        let mut seen: Option<crate::notify::Seen> = None;
        loop {
            let Some(this) = weak.upgrade() else { return };
            if this.sockets.load(Ordering::SeqCst) == 0 {
                seen = None;
                let _ = tokio::time::timeout(Duration::from_secs(5), this.nudge.notified()).await;
                continue;
            }
            let backend = this.backend.clone();
            let snap = tokio::task::spawn_blocking(move || backend.ask(mdm_ipc::aria2::Ask::List))
                .await
                .ok()
                .flatten();
            if let Some(mdm_ipc::aria2::Answer::Snapshot(s)) = snap {
                if let Some(before) = &seen {
                    for (method, gid) in crate::notify::diff(before, &s) {
                        let _ = this.notes.send(crate::rpc::notification(method, &gid));
                    }
                }
                seen = Some(crate::notify::Seen::of(&s));
            }
            let _ = tokio::time::timeout(Duration::from_secs(1), this.nudge.notified()).await;
        }
    }
}
