//! The server's one address, `/jsonrpc`: POST (a request or a batch), GET (aria2's Base64
//! `params`; no JSONP) and the WebSocket upgrade, which also carries the notifications.
//!
//! Each request is checked before any call is read:
//!
//! * `Host` must name this computer (an address, `localhost`, its name, or a name the user
//!   added): a web page's own name pointed at 127.0.0.1 (DNS rebinding) is refused, as the
//!   remote control refuses it.
//! * Who sends it: a program (no `Origin`), a browser add-on (its extension origin), or a page
//!   of this server itself are taken; a web page of another site (its `Origin`, or a request the
//!   browser marks `Sec-Fetch-Site: cross-site`) only while the user lets pages in, and only
//!   with the secret like any other. Pages let in get CORS headers (and Chrome's private network
//!   preflight answered); others get none, so their scripts can't read an answer either.
//! * A caller that sent a wrong secret is paced: nothing it sends is read for a second.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use axum::Router;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, DefaultBodyLimit, FromRequestParts, Query, Request};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use futures::{SinkExt, StreamExt};

use crate::rpc::{Auth, Calls};
use crate::server::Inner;

/// The largest request: a .torrent file of 10 MB in Base64, and room around it.
pub const MAX_BODY: usize = 16 << 20;

pub(crate) struct State {
    pub(crate) inner: Arc<Inner>,
    pub(crate) generation: u64,
    pub(crate) secret: String,
    pub(crate) hosts: Vec<String>,
    pub(crate) pages: bool,
}

type S = axum::extract::State<Arc<State>>;

pub(crate) fn router(state: Arc<State>) -> Router {
    Router::new()
        .route("/jsonrpc", any(jsonrpc))
        .fallback(|| async { StatusCode::NOT_FOUND })
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(axum::middleware::from_fn_with_state(state.clone(), guard))
        .with_state(state)
}

/// Who sends a request, by what the browser says (programs say nothing).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Caller {
    Program,
    /// A browser add-on: its origin (`chrome-extension://…`), which no web page can send.
    Extension(String),
    /// A page of this server itself.
    Same(String),
    /// A web page of another site: its origin ("" when the browser named none).
    Page(String),
}

impl Caller {
    fn of(headers: &HeaderMap, host: &str) -> Caller {
        let origin = headers
            .get(header::ORIGIN)
            .and_then(|o| o.to_str().ok())
            .map(str::to_owned);
        let cross = headers
            .get("sec-fetch-site")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.eq_ignore_ascii_case("cross-site"));
        match origin {
            None if cross => Caller::Page(String::new()),
            None => Caller::Program,
            Some(o)
                if [
                    "chrome-extension://",
                    "moz-extension://",
                    "safari-web-extension://",
                ]
                .iter()
                .any(|p| o.starts_with(p)) =>
            {
                Caller::Extension(o)
            }
            Some(o) if o.eq_ignore_ascii_case(&format!("http://{host}")) && !cross => {
                Caller::Same(o)
            }
            Some(o) => Caller::Page(o),
        }
    }

    /// The origin to name in CORS headers.
    fn origin(&self) -> Option<&str> {
        match self {
            Caller::Extension(o) | Caller::Same(o) => Some(o),
            Caller::Page(o) if !o.is_empty() => Some(o),
            _ => None,
        }
    }

    /// Who is paced as one caller: the page or add-on (a page that guesses paces only itself).
    fn key(&self) -> String {
        self.origin().unwrap_or("").to_owned()
    }
}

/// JSON-RPC's error answer, for a request refused before it was read.
fn refused(status: StatusCode, message: &str) -> Response {
    let body = serde_json::json!({
        "id": null, "jsonrpc": "2.0", "error": { "code": 1, "message": message },
    });
    (
        status,
        [(header::CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}

/// Checks every request before it is handled, and hardens every answer.
async fn guard(s: S, req: Request, next: Next) -> Response {
    // A connection opened before the server was turned off, moved or given a new secret.
    if s.inner.state.lock().unwrap().generation != s.generation {
        return refused(StatusCode::SERVICE_UNAVAILABLE, "stopped");
    }
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    // DNS rebinding: a web page's own name pointed at this computer.
    if !mdm_remote::addrs::host_allowed(mdm_remote::addrs::host_of(&host), &s.hosts) {
        return refused(StatusCode::MISDIRECTED_REQUEST, "unknown host");
    }
    let from = Caller::of(req.headers(), &host);
    if matches!(from, Caller::Page(_)) && !s.pages {
        return refused(
            StatusCode::FORBIDDEN,
            "web pages may not call MDM (Options → Remote → aria2 RPC)",
        );
    }
    let preflight = req.method() == Method::OPTIONS;
    let mut res = if preflight {
        StatusCode::NO_CONTENT.into_response()
    } else {
        let mut req = req;
        req.extensions_mut().insert(from.clone());
        next.run(req).await
    };
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    if let Some(o) = from.origin().and_then(|o| HeaderValue::from_str(o).ok()) {
        h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, o);
        h.insert(header::VARY, HeaderValue::from_static("Origin"));
        if preflight {
            h.insert(
                header::ACCESS_CONTROL_ALLOW_METHODS,
                HeaderValue::from_static("POST, GET, OPTIONS"),
            );
            h.insert(
                header::ACCESS_CONTROL_ALLOW_HEADERS,
                HeaderValue::from_static("content-type, authorization"),
            );
            h.insert(
                header::ACCESS_CONTROL_MAX_AGE,
                HeaderValue::from_static("600"),
            );
            h.insert(
                "access-control-allow-private-network",
                HeaderValue::from_static("true"),
            );
        }
    }
    res
}

#[derive(serde::Deserialize)]
struct GetQuery {
    method: Option<String>,
    id: Option<String>,
    params: Option<String>,
    jsoncallback: Option<String>,
}

async fn jsonrpc(s: S, ConnectInfo(peer): ConnectInfo<SocketAddr>, req: Request) -> Response {
    let from = req
        .extensions()
        .get::<Caller>()
        .cloned()
        .unwrap_or(Caller::Program);
    let key = (peer.ip(), from.key());
    let wants_socket = req
        .headers()
        .get(header::UPGRADE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("websocket"));
    match *req.method() {
        Method::GET if wants_socket => {
            let (mut parts, _) = req.into_parts();
            let ws = match WebSocketUpgrade::from_request_parts(&mut parts, &()).await {
                Ok(ws) => ws,
                Err(e) => return e.into_response(),
            };
            if s.inner.sockets.load(Ordering::SeqCst) >= crate::server::MAX_SOCKETS {
                return refused(StatusCode::TOO_MANY_REQUESTS, "too many WebSockets");
            }
            let s = s.0.clone();
            ws.max_message_size(MAX_BODY)
                .max_frame_size(MAX_BODY)
                .on_upgrade(move |socket| socket_loop(socket, s, key))
                .into_response()
        }
        Method::GET => {
            let q = Query::<GetQuery>::try_from_uri(req.uri());
            let Ok(Query(q)) = q else {
                return refused(StatusCode::BAD_REQUEST, "bad query");
            };
            // JSONP would let any page read an answer through a script tag.
            if q.jsoncallback.is_some() {
                return refused(StatusCode::BAD_REQUEST, "JSONP isn't answered");
            }
            let answer = run(s.0.clone(), key, move |c| {
                c.handle_get(q.method.as_deref(), q.id.as_deref(), q.params.as_deref())
            })
            .await;
            json(answer)
        }
        Method::POST => {
            // Refused by its declared length before any of it is read.
            let declared = req
                .headers()
                .get(header::CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse::<u64>().ok());
            if declared.is_some_and(|n| n > MAX_BODY as u64) {
                return refused(StatusCode::PAYLOAD_TOO_LARGE, "too large");
            }
            let body = match axum::body::to_bytes(req.into_body(), MAX_BODY).await {
                Ok(b) => b,
                Err(_) => return refused(StatusCode::PAYLOAD_TOO_LARGE, "too large"),
            };
            let answer = run(s.0.clone(), key, move |c| c.handle(&body)).await;
            json(answer)
        }
        _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
    }
}

fn json(body: String) -> Response {
    ([(header::CONTENT_TYPE, "application/json")], body).into_response()
}

/// Run one request's calls off the async threads (the app's answers are waited for), pacing
/// the caller after a wrong secret and looking for notifications after a change.
async fn run<F>(s: Arc<State>, key: (IpAddr, String), f: F) -> String
where
    F: FnOnce(&Calls) -> String + Send + 'static,
{
    let local = key.0.is_loopback();
    tokio::task::spawn_blocking(move || {
        let paced = s.inner.is_paced(&key);
        let auth = Auth::new(&s.secret, paced);
        let info = s.inner.info.lock().unwrap().clone();
        let calls = Calls::new(s.inner.backend.as_ref(), &auth, &info, local);
        let answer = f(&calls);
        if auth.wrong.get() && !paced {
            s.inner.pace(key);
        }
        if calls.changed.get() {
            s.inner.nudge.notify_one();
        }
        answer
    })
    .await
    .unwrap_or_default()
}

/// One WebSocket: each text frame a request (or batch), answered in a text frame; the
/// notifications sent as they come. Closed when the server restarts (turned off, moved, a new
/// secret).
async fn socket_loop(socket: WebSocket, s: Arc<State>, key: (IpAddr, String)) {
    struct Open<'a>(&'a Inner);
    impl Drop for Open<'_> {
        fn drop(&mut self) {
            self.0.sockets.fetch_sub(1, Ordering::SeqCst);
        }
    }
    s.inner.sockets.fetch_add(1, Ordering::SeqCst);
    let _open = Open(&s.inner);
    s.inner.nudge.notify_one();
    let mut notes = s.inner.notes.subscribe();
    let (mut tx, mut rx) = socket.split();
    let current = || s.inner.state.lock().unwrap().generation == s.generation;
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(2));
    loop {
        tokio::select! {
            msg = rx.next() => {
                let body: Bytes = match msg {
                    Some(Ok(Message::Text(t))) => Bytes::from(t.as_str().to_owned()),
                    Some(Ok(Message::Binary(b))) => b,
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                    _ => break,
                };
                if !current() {
                    break;
                }
                let answer = run(s.clone(), key.clone(), move |c| c.handle(&body)).await;
                if tx.send(Message::Text(answer.into())).await.is_err() {
                    break;
                }
            }
            note = notes.recv() => match note {
                Ok(n) => {
                    if !current() || tx.send(Message::Text(n.into())).await.is_err() {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            },
            _ = tick.tick() => {
                if !current() {
                    break;
                }
            }
        }
    }
    let _ = tx.send(Message::Close(None)).await;
}
