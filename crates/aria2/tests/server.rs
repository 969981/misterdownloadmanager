//! The aria2 RPC server over real sockets on this computer (127.0.0.1 only: any other bind fails
//! the test, `mdm_remote::loopback_only`): JSON-RPC over HTTP POST and GET, the secret and its
//! pacing, the Host and Origin checks, CORS for pages let in, the size limit, and a WebSocket
//! with its answers and notifications. The app is played by a list of rows.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::{SinkExt, StreamExt};
use mdm_aria2::{Config, Server, Status};
use mdm_ipc::aria2::{Acted, Answer, Ask, Global, Row, Snapshot};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

const SECRET: &str = "a-long-test-secret";

#[derive(Default)]
struct App {
    rows: Mutex<Vec<Row>>,
}

impl mdm_aria2::rpc::Backend for App {
    fn ask(&self, ask: Ask) -> Option<Answer> {
        let mut rows = self.rows.lock().unwrap();
        Some(match ask {
            Ask::List => Answer::Snapshot(Snapshot {
                rows: rows.clone(),
                global: Global::default(),
            }),
            Ask::Add(a) => {
                rows.push(Row {
                    gid: a.gid.clone(),
                    id: Some(1),
                    status: "waiting".into(),
                    uri: a.uri.clone().unwrap_or_default(),
                    ..Default::default()
                });
                Answer::Gid(a.gid)
            }
            Ask::Act { gids, .. } => Answer::Acted(Acted {
                done: gids,
                skipped: Vec::new(),
            }),
            Ask::Change { .. } => Answer::Ok,
        })
    }
}

struct Running {
    server: Server,
    app: Arc<App>,
    port: u16,
}

fn start(rt: &tokio::runtime::Handle, pages: bool) -> Running {
    mdm_remote::loopback_only(true);
    let app = Arc::new(App::default());
    let server = Server::new(rt.clone(), app.clone(), "0.0.0-test");
    server.apply(Config {
        on: true,
        port: 0,
        secret: SECRET.into(),
        pages,
        ..Default::default()
    });
    let Status::Listening(addrs) = server.status() else {
        panic!("not listening: {:?}", server.status());
    };
    assert!(addrs.iter().all(|a| a.ip().is_loopback()), "{addrs:?}");
    Running {
        port: addrs[0].port(),
        server,
        app,
    }
}

fn call(method: &str, token: &str, params: Value) -> Value {
    let mut p = vec![json!(format!("token:{token}"))];
    if let Value::Array(a) = params {
        p.extend(a);
    }
    json!({"jsonrpc": "2.0", "id": "t", "method": method, "params": p})
}

async fn post(port: u16, body: &Value, headers: &[(&str, &str)]) -> (u16, Value) {
    let mut r = reqwest::Client::new()
        .post(format!("http://127.0.0.1:{port}/jsonrpc"))
        .body(body.to_string());
    for (k, v) in headers {
        r = r.header(*k, *v);
    }
    let res = r.send().await.unwrap();
    let status = res.status().as_u16();
    (status, res.json().await.unwrap_or(Value::Null))
}

#[tokio::test(flavor = "multi_thread")]
async fn calls_need_the_secret_and_a_wrong_one_is_paced() {
    let s = start(&tokio::runtime::Handle::current(), false);
    let (code, r) = post(s.port, &call("aria2.getVersion", SECRET, json!([])), &[]).await;
    assert_eq!(code, 200);
    assert_eq!(r["result"]["version"], mdm_aria2::rpc::ARIA2_VERSION, "{r}");
    let (_, r) = post(s.port, &call("aria2.getVersion", "wrong", json!([])), &[]).await;
    assert_eq!(r["error"]["message"], "Unauthorized");
    // Right after a wrong one, even the right secret isn't read.
    let (_, r) = post(s.port, &call("aria2.getVersion", SECRET, json!([])), &[]).await;
    assert_eq!(r["error"]["message"], "Unauthorized");
    // A browser add-on is another caller: not paced by what a script guessed.
    let ext = [("origin", "chrome-extension://abcdefghijklmnop")];
    let (_, r) = post(s.port, &call("aria2.getVersion", SECRET, json!([])), &ext).await;
    assert!(r["result"].is_object(), "{r}");
    // Its pace over, the script's right secret is taken again.
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let (_, r) = post(s.port, &call("aria2.getVersion", SECRET, json!([])), &[]).await;
        if r["result"].is_object() {
            break;
        }
        assert!(Instant::now() < until, "still paced: {r}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // The lists need no secret.
    let (_, r) = post(
        s.port,
        &json!({"jsonrpc":"2.0","id":1,"method":"system.listMethods"}),
        &[],
    )
    .await;
    assert!(r["result"].as_array().unwrap().len() > 20);
    s.server.stop();
}

#[tokio::test(flavor = "multi_thread")]
async fn hosts_and_pages_are_checked() {
    let s = start(&tokio::runtime::Handle::current(), false);
    let v = call("aria2.getGlobalStat", SECRET, json!([]));
    // DNS rebinding: a page's own name pointed at 127.0.0.1.
    let (code, _) = post(s.port, &v, &[("host", "rebind.example:6800")]).await;
    assert_eq!(code, 421);
    let (code, _) = post(s.port, &v, &[("host", "localhost:6800")]).await;
    assert_eq!(code, 200);
    // Another site's page: refused unless pages are let in, whatever it sends.
    let (code, r) = post(s.port, &v, &[("origin", "https://evil.example")]).await;
    assert_eq!((code, r["error"]["code"].clone()), (403, json!(1)));
    let (code, _) = post(s.port, &v, &[("sec-fetch-site", "cross-site")]).await;
    assert_eq!(code, 403);
    let (code, _) = post(s.port, &v, &[("origin", "null")]).await;
    assert_eq!(code, 403);
    // Its preflight too: no CORS headers, so its scripts can't read anything.
    let pre = reqwest::Client::new()
        .request(
            reqwest::Method::OPTIONS,
            format!("http://127.0.0.1:{}/jsonrpc", s.port),
        )
        .header("origin", "https://evil.example")
        .header("access-control-request-method", "POST")
        .send()
        .await
        .unwrap();
    assert_eq!(pre.status().as_u16(), 403);
    assert!(pre.headers().get("access-control-allow-origin").is_none());
    // A page of the server itself is its own.
    let (code, _) = post(
        s.port,
        &v,
        &[("origin", &format!("http://127.0.0.1:{}", s.port))],
    )
    .await;
    assert_eq!(code, 200);
    s.server.stop();

    // Pages let in (AriaNg in a tab): CORS for their origin, Chrome's private network asked.
    let s = start(&tokio::runtime::Handle::current(), true);
    let res = reqwest::Client::new()
        .post(format!("http://127.0.0.1:{}/jsonrpc", s.port))
        .header("origin", "http://127.0.0.1:6880")
        .body(v.to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(
        res.headers().get("access-control-allow-origin").unwrap(),
        "http://127.0.0.1:6880"
    );
    let pre = reqwest::Client::new()
        .request(
            reqwest::Method::OPTIONS,
            format!("http://127.0.0.1:{}/jsonrpc", s.port),
        )
        .header("origin", "https://ariang.example")
        .header("access-control-request-method", "POST")
        .header("access-control-request-private-network", "true")
        .send()
        .await
        .unwrap();
    assert_eq!(pre.status().as_u16(), 204);
    assert_eq!(
        pre.headers()
            .get("access-control-allow-private-network")
            .unwrap(),
        "true"
    );
    // Still with the secret only.
    let (_, r) = post(
        s.port,
        &call("aria2.getGlobalStat", "guess", json!([])),
        &[("origin", "https://ariang.example")],
    )
    .await;
    assert_eq!(r["error"]["message"], "Unauthorized");
    s.server.stop();
}

#[tokio::test(flavor = "multi_thread")]
async fn get_requests_and_limits() {
    use base64::Engine;
    let s = start(&tokio::runtime::Handle::current(), false);
    let params = base64::engine::general_purpose::STANDARD
        .encode(json!([format!("token:{SECRET}")]).to_string());
    let base = format!("http://127.0.0.1:{}/jsonrpc", s.port);
    let r: Value = reqwest::get(format!(
        "{base}?method=aria2.getVersion&id=foo&params={}",
        params.replace('=', "%3D")
    ))
    .await
    .unwrap()
    .json()
    .await
    .unwrap();
    assert_eq!(r["id"], "foo");
    assert!(r["result"]["enabledFeatures"].is_array(), "{r}");
    // JSONP would hand any page the answer through a script tag.
    let jsonp = reqwest::get(format!(
        "{base}?method=aria2.getVersion&id=foo&params={params}&jsoncallback=cb"
    ))
    .await
    .unwrap();
    assert_eq!(jsonp.status().as_u16(), 400);
    // Too large a request is refused by its length, before any of it is read: only the headers
    // are sent (a client still writing a large body may see the connection close instead of
    // the answer, as macOS's does).
    {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut tcp = tokio::net::TcpStream::connect(("127.0.0.1", s.port))
            .await
            .unwrap();
        let head = format!(
            "POST /jsonrpc HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\n\
             Content-Length: {}\r\n\r\n",
            s.port,
            mdm_aria2::rpc::MAX_TORRENT * 2
        );
        tcp.write_all(head.as_bytes()).await.unwrap();
        let mut answer = vec![0u8; 512];
        let n = tokio::time::timeout(Duration::from_secs(10), tcp.read(&mut answer))
            .await
            .expect("an answer before the body")
            .unwrap();
        let answer = String::from_utf8_lossy(&answer[..n]);
        assert!(answer.starts_with("HTTP/1.1 413"), "{answer}");
    }
    // Only /jsonrpc is served.
    let other = reqwest::get(format!("http://127.0.0.1:{}/rpc", s.port))
        .await
        .unwrap();
    assert_eq!(other.status().as_u16(), 404);
    s.server.stop();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_websocket_answers_and_is_told() {
    let s = start(&tokio::runtime::Handle::current(), false);
    let (mut ws, _) =
        tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{}/jsonrpc", s.port))
            .await
            .unwrap();
    ws.send(Message::text(
        call("aria2.addUri", SECRET, json!([["https://a.example/f.bin"]])).to_string(),
    ))
    .await
    .unwrap();
    let mut gid = None;
    let mut started = false;
    let until = Instant::now() + Duration::from_secs(20);
    while !(gid.is_some() && started) {
        assert!(Instant::now() < until, "no answer or notification");
        // The app starts the download it was given.
        if let Some(g) = &gid {
            for r in s.app.rows.lock().unwrap().iter_mut() {
                if &r.gid == g {
                    r.status = "active".into();
                }
            }
        }
        let next = tokio::time::timeout(Duration::from_secs(2), ws.next()).await;
        let Ok(Some(Ok(Message::Text(t)))) = next else {
            continue;
        };
        let v: Value = serde_json::from_str(t.as_str()).unwrap();
        if v["id"] == "t" {
            gid = Some(v["result"].as_str().unwrap().to_owned());
        } else if v["method"] == "aria2.onDownloadStart" {
            assert_eq!(
                Some(v["params"][0]["gid"].as_str().unwrap()),
                gid.as_deref()
            );
            assert!(v.get("id").is_none());
            started = true;
        }
    }
    // A new secret ends the open WebSocket: its old secret is no good.
    s.server.apply(Config {
        on: true,
        port: s.port,
        secret: "another-long-secret".into(),
        ..Default::default()
    });
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        assert!(Instant::now() < until, "the WebSocket stayed open");
        if let Ok(None | Some(Err(_)) | Some(Ok(Message::Close(_)))) =
            tokio::time::timeout(Duration::from_secs(3), ws.next()).await
        {
            break;
        }
    }
    s.server.stop();
}

#[test]
fn a_taken_port_says_so() {
    mdm_remote::loopback_only(true);
    let rt = tokio::runtime::Runtime::new().unwrap();
    let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = held.local_addr().unwrap().port();
    let server = Server::new(rt.handle().clone(), Arc::new(App::default()), "0");
    server.apply(Config {
        on: true,
        port,
        secret: SECRET.into(),
        ..Default::default()
    });
    assert_eq!(server.status(), Status::PortInUse(port));
    // Without a secret nothing listens.
    server.apply(Config {
        on: true,
        port: 0,
        ..Default::default()
    });
    assert_eq!(server.status(), Status::NoSecret);
    server.stop();
    assert_eq!(server.status(), Status::Off);
}
