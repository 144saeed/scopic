//! Live server over a real socket (§4.7, §10.6, §10.7): hello → map, subscribe →
//! port, edit → `compiling` + `map_updated` + `port_updated` (changed ∩ subscribed),
//! failures and panics keep the last good map; "Mark reviewed", auto-baseline,
//! self-write suppression and open-in-editor go through the host.

use futures_util::{SinkExt, StreamExt};
use scopic_config::MapConfig;
use scopic_engine::{CompileInputs, CompileMode, CompileOutput, compile};
use scopic_ir::{ServerMsg, SpanOriginIR};
use scopic_plugin_api::Registry;
use scopic_server::{DevHost, Live, router, start_live};
use scopic_source::MemoryFiles;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

fn build(index: &str, other: &str) -> CompileOutput {
    let cfg = MapConfig::from_toml_str("format_version = 1\n[map]\ntitle = \"T\"\n").expect("cfg");
    let mut map = MemoryFiles::new();
    map.insert("index.md", index).expect("index");
    map.insert("other.md", other).expect("other");
    compile(&CompileInputs {
        config: &cfg,
        map_files: &map,
        source: &MemoryFiles::new(),
        registry: &Registry::builder().build(),
        mode: CompileMode::Dev,
        lock: None,
        cache: None,
    })
    .expect("compile")
}

const INDEX: &str = "---\nid: index\n---\n# Root\n\nHello.\n";
const OTHER: &str = "---\nid: other\nparent: index\n---\n# Other\n\nText.\n";

#[derive(Clone, Copy)]
enum Next {
    Ok(&'static str, &'static str),
    Fail,
    Panic,
}

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// Next message, skipping `Compiling` hints: whether one is sent depends on how
/// long a compile takes (> 150 ms), which varies with the machine (slow CI runners,
/// Windows panic handling). Tests of the hint itself use [`recv_any`].
async fn recv(ws: &mut Ws) -> ServerMsg {
    loop {
        let msg = recv_any(ws).await;
        if !matches!(msg, ServerMsg::Compiling { .. }) {
            return msg;
        }
    }
}

async fn recv_any(ws: &mut Ws) -> ServerMsg {
    loop {
        let msg = tokio::time::timeout(Duration::from_secs(10), ws.next())
            .await
            .expect("timely message")
            .expect("open")
            .expect("frame");
        if let Message::Text(t) = msg {
            return serde_json::from_str(&t).expect("server message");
        }
    }
}

async fn send(ws: &mut Ws, json: &str) {
    ws.send(Message::Text(json.into())).await.expect("send");
}

/// Records what the server asks of its host.
struct TestHost {
    next: Mutex<Next>,
    compiles: AtomicU32,
    locks: Mutex<Vec<Vec<String>>>,
    lock_file: Option<std::path::PathBuf>,
    opened: Mutex<Vec<(SpanOriginIR, String, u32)>>,
    delay_ms: std::sync::atomic::AtomicU64,
}

impl TestHost {
    fn new(lock_file: Option<std::path::PathBuf>) -> Arc<Self> {
        Arc::new(Self {
            next: Mutex::new(Next::Ok(INDEX, OTHER)),
            compiles: AtomicU32::new(0),
            locks: Mutex::new(Vec::new()),
            lock_file,
            opened: Mutex::new(Vec::new()),
            delay_ms: std::sync::atomic::AtomicU64::new(0),
        })
    }

    fn set(&self, next: Next) {
        *self.next.lock().expect("lock") = next;
    }
}

impl DevHost for TestHost {
    fn compile(&self) -> Result<CompileOutput, String> {
        self.compiles.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(self.delay_ms.load(Ordering::SeqCst)));
        // Copy out first: a panic must not poison the lock.
        let mode = *self.next.lock().expect("lock");
        match mode {
            Next::Ok(i, o) => Ok(build(i, o)),
            Next::Fail => Err("scop.toml: bad".to_owned()),
            Next::Panic => panic!("boom"),
        }
    }

    fn write_lock(&self, keys: &[String], _: &CompileOutput) -> Result<Option<String>, String> {
        self.locks.lock().expect("lock").push(keys.to_vec());
        let text = format!("lock_version = 1\n# {keys:?}\n");
        if let Some(path) = &self.lock_file {
            std::fs::write(path, &text).map_err(|e| e.to_string())?;
        }
        Ok(Some(text))
    }

    fn open_in_editor(&self, origin: SpanOriginIR, file: &str, line: u32) -> Result<(), String> {
        self.opened
            .lock()
            .expect("lock")
            .push((origin, file.to_owned(), line));
        Ok(())
    }
}

/// A live server over `host`, and a connected client past the handshake.
async fn setup() -> (Arc<TestHost>, Arc<Live>, std::net::SocketAddr, Ws) {
    let host = TestHost::new(None);
    let live = start_live(build(INDEX, OTHER), Arc::clone(&host) as Arc<dyn DevHost>);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(axum::serve(listener, router(Arc::clone(&live))).into_future());
    let url = format!("ws://{addr}/__scop/ws?session={}", live.session);
    let (mut ws, _) = tokio_tungstenite::connect_async(url)
        .await
        .expect("connect");
    send(
        &mut ws,
        r#"{"type":"hello","shell_ir_version":"1","have_manifest":null}"#,
    )
    .await;
    assert!(matches!(recv(&mut ws).await, ServerMsg::Hello { .. }));
    let ServerMsg::MapUpdated {
        rev: 0, manifest, ..
    } = recv(&mut ws).await
    else {
        panic!("map first");
    };
    assert_eq!(manifest.ports.len(), 2);
    (host, live, addr, ws)
}

/// Read until a message matches (other traffic may interleave).
async fn recv_until(ws: &mut Ws, want: impl Fn(&ServerMsg) -> bool) -> ServerMsg {
    loop {
        let msg = recv(ws).await;
        if want(&msg) {
            return msg;
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hello_subscribe_and_updates() {
    let (host, live, addr, mut ws) = setup().await;

    // A wrong session is refused; the index page inlines the right one.
    let bad = tokio_tungstenite::connect_async(format!("ws://{addr}/__scop/ws?session=nope")).await;
    assert!(bad.is_err());
    let page = reqwest_get(addr, "/").await;
    assert!(page.contains(&format!("/__scop/ws?session={}", live.session)));
    // Every runtime holder is present in dev (an edit may add the first diagram), and
    // each runtime is served; unknown names are not.
    assert!(page.contains(r#"id="scopic-rt-mermaid" data-src="/rt/mermaid.js""#));
    let csp = page
        .lines()
        .find(|l| {
            l.to_ascii_lowercase()
                .starts_with("content-security-policy:")
        })
        .expect("CSP header");
    assert!(csp.contains("connect-src 'self'") && csp.contains("default-src 'none'"));
    let rt = reqwest_get(addr, "/rt/mermaid.js").await;
    assert!(rt.starts_with("HTTP/1.1 200") && rt.contains("javascript"));
    assert!(
        reqwest_get(addr, "/rt/nope.js")
            .await
            .starts_with("HTTP/1.1 404")
    );

    send(&mut ws, r#"{"type":"subscribe","ports":["index"]}"#).await;
    let ServerMsg::PortUpdated { port, .. } = recv(&mut ws).await else {
        panic!("subscribed port");
    };
    assert_eq!(port.id, "index");

    // Edit only `other`: map_updated lists it, but no port_updated (not subscribed).
    let edited = "---\nid: other\nparent: index\n---\n# Other\n\nEdited.\n";
    host.set(Next::Ok(INDEX, edited));
    live.request_compile();
    let ServerMsg::MapUpdated {
        rev: 1,
        changed,
        removed,
        manifest,
    } = recv(&mut ws).await
    else {
        panic!("update");
    };
    assert_eq!((changed, removed), (vec!["other".to_owned()], vec![]));
    assert_eq!(manifest.dev_rev, Some(1));

    // Edit `index`: subscribed, so its new shard follows.
    host.set(Next::Ok(
        "---\nid: index\n---\n# Root\n\nHello again.\n",
        edited,
    ));
    live.request_compile();
    assert!(matches!(
        recv(&mut ws).await,
        ServerMsg::MapUpdated { rev: 2, .. }
    ));
    let ServerMsg::PortUpdated { rev: 2, port } = recv(&mut ws).await else {
        panic!("port update");
    };
    assert_eq!(port.id, "index");
    assert!(
        reqwest_get(addr, "/__scop/port/index")
            .await
            .contains("Hello again.")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn failures_keep_the_last_good_map_and_bursts_coalesce() {
    let (host, live, addr, mut ws) = setup().await;
    for (mode, code) in [(Next::Fail, "SCOP-C001"), (Next::Panic, "SCOP-X900")] {
        host.set(mode);
        live.request_compile();
        let ServerMsg::Fatal { diagnostic, .. } = recv(&mut ws).await else {
            panic!("fatal");
        };
        assert_eq!(diagnostic.code, code);
        assert_eq!(live.snapshot().rev, 0);
    }
    assert!(
        reqwest_get(addr, "/__scop/port/index")
            .await
            .contains("Hello.")
    );

    // Latest wins: a burst of requests is coalesced.
    host.set(Next::Ok(INDEX, OTHER));
    for _ in 0..20 {
        live.request_compile();
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(
        live.snapshot().rev <= 5,
        "burst coalesced (rev {})",
        live.snapshot().rev
    );
}

/// Minimal HTTP/1.1 GET without an HTTP client dependency.
async fn reqwest_get(addr: std::net::SocketAddr, path: &str) -> String {
    get_with_host(addr, path, &addr.to_string()).await
}

async fn get_with_host(addr: std::net::SocketAddr, path: &str, host: &str) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut s = tokio::net::TcpStream::connect(addr).await.expect("connect");
    s.write_all(
        format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").as_bytes(),
    )
    .await
    .expect("write");
    let mut out = String::new();
    s.read_to_string(&mut out).await.expect("read");
    out
}

/// §14.2 DNS rebinding: another site's name (in `Host`) is refused, and so is a
/// `WebSocket` opened by a page of another origin, even with the right session.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn other_hosts_and_origins_are_refused() {
    let (_host, live, addr, _ws) = setup().await;
    let page = get_with_host(addr, "/", "evil.example").await;
    assert!(page.starts_with("HTTP/1.1 421"), "{page}");
    assert!(!page.contains(&live.session), "the session must not leak");
    assert!(
        get_with_host(addr, "/__scop/port/index", "evil.example:4747")
            .await
            .starts_with("HTTP/1.1 421")
    );
    assert!(
        get_with_host(addr, "/", &format!("localhost:{}", addr.port()))
            .await
            .starts_with("HTTP/1.1 200")
    );

    let url = format!("ws://{addr}/__scop/ws?session={}", live.session);
    let mut req = url.as_str().into_client_request().expect("request");
    req.headers_mut()
        .insert("Origin", "http://evil.example".parse().expect("origin"));
    assert!(tokio_tungstenite::connect_async(req).await.is_err());
    let mut req = url.as_str().into_client_request().expect("request");
    req.headers_mut()
        .insert("Origin", format!("http://{addr}").parse().expect("origin"));
    assert!(tokio_tungstenite::connect_async(req).await.is_ok());
}

/// A change that leaves the map as it was (a log file, an unrelated file) is not
/// broadcast — no chrome redraw, no spinner; only slow compiles send `Compiling`,
/// and then always end with an update.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unchanged_maps_are_not_broadcast_and_only_slow_compiles_hint() {
    let (host, live, _addr, mut ws) = setup().await;
    let before = host.compiles.load(Ordering::SeqCst);
    for _ in 0..5 {
        live.request_compile();
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    let quiet = tokio::time::timeout(Duration::from_millis(500), ws.next()).await;
    assert!(quiet.is_err(), "nothing sent for unchanged maps: {quiet:?}");
    assert!(
        host.compiles.load(Ordering::SeqCst) > before,
        "compiles did run"
    );

    host.delay_ms.store(400, Ordering::SeqCst);
    live.request_compile();
    assert!(matches!(
        recv_any(&mut ws).await,
        ServerMsg::Compiling { .. }
    ));
    assert!(matches!(
        recv_any(&mut ws).await,
        ServerMsg::MapUpdated { .. }
    ));
}

/// §7.7 "Mark reviewed" and §10.8 open-in-editor over the socket.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ack_and_open_in_editor_reach_the_host() {
    let (host, _live, _addr, mut ws) = setup().await;
    let before = host.compiles.load(Ordering::SeqCst);
    send(&mut ws, r#"{"type":"ack","keys":["index/step"]}"#).await;
    let ServerMsg::AckResult { keys, ok, message } =
        recv_until(&mut ws, |m| matches!(m, ServerMsg::AckResult { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(
        (keys, ok, message),
        (vec!["index/step".to_owned()], true, None)
    );
    assert_eq!(
        *host.locks.lock().expect("lock"),
        vec![vec!["index/step".to_owned()]]
    );
    // The write triggers a recompile (here the map is unchanged, so nothing is sent).
    for _ in 0..50 {
        if host.compiles.load(Ordering::SeqCst) > before {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(host.compiles.load(Ordering::SeqCst) > before);

    send(
        &mut ws,
        r#"{"type":"open_in_editor","origin":"target","file":"src/a.rs","line":12}"#,
    )
    .await;
    for _ in 0..50 {
        if !host.opened.lock().expect("lock").is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        *host.opened.lock().expect("lock"),
        vec![(SpanOriginIR::Target, "src/a.rs".to_owned(), 12)]
    );
}

/// §7.7: unbaselined anchors are written after a quiet second, once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unbaselined_anchors_are_auto_baselined_after_quiet() {
    let host = TestHost::new(None);
    let mut initial = build(INDEX, OTHER);
    initial.unbaselined = vec!["index/new".to_owned()];
    let _live = start_live(initial, Arc::clone(&host) as Arc<dyn DevHost>);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        host.locks.lock().expect("lock").is_empty(),
        "waits for quiet"
    );
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!(
        *host.locks.lock().expect("lock"),
        vec![vec!["index/new".to_owned()]]
    );
    // The recompiled map (no unbaselined anchors) writes nothing more.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(host.locks.lock().expect("lock").len(), 1);
}

/// §10.2 with `[target] path = ".."`: the target root is given as `<map>/..`, and a
/// saved source file must still trigger a compile (regression: it never did).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn watcher_sees_target_files_when_the_root_is_given_with_dotdot() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().to_path_buf();
    let map_dir = root.join(".scopic");
    std::fs::create_dir_all(&map_dir).expect("map dir");
    std::fs::create_dir_all(root.join("src")).expect("src dir");
    std::fs::write(root.join("src/heat.rs"), "fn a() {}\n").expect("src");
    let host = TestHost::new(None);
    let live = start_live(build(INDEX, OTHER), Arc::clone(&host) as Arc<dyn DevHost>);
    let roots = scopic_server::WatchRoots {
        map_dir: map_dir.clone(),
        target_root: map_dir.join(".."),
    };
    let _guard = scopic_server::start_watching(&roots, &live).expect("watch");
    tokio::time::sleep(Duration::from_millis(200)).await;
    std::fs::write(root.join("src/heat.rs"), "fn a() { 1; }\n").expect("edit");
    for _ in 0..50 {
        if host.compiles.load(Ordering::SeqCst) > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(
        host.compiles.load(Ordering::SeqCst) >= 1,
        "a source edit triggers a compile"
    );
}

/// §10.2: a saved Port file triggers one compile; ignored paths do not.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn watcher_recompiles_on_relevant_changes_only() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().to_path_buf();
    let map_dir = root.join(".scopic");
    std::fs::create_dir_all(&map_dir).expect("map dir");
    std::fs::create_dir_all(root.join("target")).expect("target dir");
    let host = TestHost::new(Some(map_dir.join("scop.lock")));
    let live = start_live(build(INDEX, OTHER), Arc::clone(&host) as Arc<dyn DevHost>);
    let calls = || host.compiles.load(Ordering::SeqCst);
    let roots = scopic_server::WatchRoots {
        map_dir: map_dir.clone(),
        target_root: root.clone(),
    };
    let _guard = scopic_server::start_watching(&roots, &live).expect("watch");
    tokio::time::sleep(Duration::from_millis(200)).await;

    std::fs::write(root.join("target/noise.o"), "x").expect("noise");
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(calls(), 0, "build output is ignored");

    std::fs::write(map_dir.join("index.md"), INDEX).expect("save");
    let mut waited = 0;
    while calls() == 0 && waited < 50 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        waited += 1;
    }
    // Platforms may split one save into several debounce windows; at least one compile.
    assert!(calls() >= 1, "a save triggers a compile");

    // The server's own lock write: the watcher recognises it, and the map settles
    // instead of looping. (Exact counts are platform-dependent: Windows can split one
    // write into several notifications.)
    tokio::time::sleep(Duration::from_millis(400)).await;
    let before = calls();
    assert!(
        live.write_lock(vec!["index/x".to_owned()])
            .await
            .expect("write")
    );
    let written = std::fs::read(map_dir.join("scop.lock")).expect("lock");
    assert!(live.is_self_write(&written));
    assert!(!live.is_self_write(b"lock_version = 1\n# edited by git pull\n"));
    tokio::time::sleep(Duration::from_millis(800)).await;
    let settled = calls();
    assert!(
        (before + 1..=before + 2).contains(&settled),
        "{before} → {settled}"
    );
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert_eq!(calls(), settled, "no feedback loop from self-writes");
}
