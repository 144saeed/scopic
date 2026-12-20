//! Live server over a real socket (§4.7, §10.6, §10.7): hello → map, subscribe →
//! port, edit → `compiling` + `map_updated` + `port_updated` (changed ∩ subscribed),
//! failures and panics keep the last good map.

use futures_util::{SinkExt, StreamExt};
use scopic_config::MapConfig;
use scopic_engine::{CompileInputs, CompileMode, CompileOutput, compile};
use scopic_ir::ServerMsg;
use scopic_plugin_api::Registry;
use scopic_server::{CompileFn, Live, router, start_live};
use scopic_source::MemoryFiles;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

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

async fn recv(ws: &mut Ws) -> ServerMsg {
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

type Next2 = Arc<Mutex<Next>>;

/// A live server whose compile function follows `next`, and a connected client.
async fn setup() -> (Next2, Arc<Live>, std::net::SocketAddr, Ws) {
    let next = Arc::new(Mutex::new(Next::Ok(INDEX, OTHER)));
    let compile_fn: CompileFn = {
        let next = Arc::clone(&next);
        Arc::new(move || {
            // Copy out first: a panic must not poison the lock.
            let mode = *next.lock().expect("lock");
            match mode {
                Next::Ok(i, o) => Ok(build(i, o)),
                Next::Fail => Err("scop.toml: bad".to_owned()),
                Next::Panic => panic!("boom"),
            }
        })
    };
    let live = start_live(build(INDEX, OTHER), compile_fn);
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
    (next, live, addr, ws)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hello_subscribe_and_updates() {
    let (next, live, addr, mut ws) = setup().await;

    // A wrong session is refused; the index page inlines the right one.
    let bad = tokio_tungstenite::connect_async(format!("ws://{addr}/__scop/ws?session=nope")).await;
    assert!(bad.is_err());
    let page = reqwest_get(addr, "/").await;
    assert!(page.contains(&format!("/__scop/ws?session={}", live.session)));

    send(&mut ws, r#"{"type":"subscribe","ports":["index"]}"#).await;
    let ServerMsg::PortUpdated { port, .. } = recv(&mut ws).await else {
        panic!("subscribed port");
    };
    assert_eq!(port.id, "index");

    // Edit only `other`: map_updated lists it, but no port_updated (not subscribed).
    let edited = "---\nid: other\nparent: index\n---\n# Other\n\nEdited.\n";
    *next.lock().expect("lock") = Next::Ok(INDEX, edited);
    live.request_compile();
    assert!(matches!(
        recv(&mut ws).await,
        ServerMsg::Compiling { rev: 1 }
    ));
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
    *next.lock().expect("lock") = Next::Ok("---\nid: index\n---\n# Root\n\nHello again.\n", edited);
    live.request_compile();
    assert!(matches!(
        recv(&mut ws).await,
        ServerMsg::Compiling { rev: 2 }
    ));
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
    let (next, live, addr, mut ws) = setup().await;
    for (mode, code) in [(Next::Fail, "SCOP-C001"), (Next::Panic, "SCOP-X900")] {
        *next.lock().expect("lock") = mode;
        live.request_compile();
        assert!(matches!(recv(&mut ws).await, ServerMsg::Compiling { .. }));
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
    *next.lock().expect("lock") = Next::Ok(INDEX, OTHER);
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
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut s = tokio::net::TcpStream::connect(addr).await.expect("connect");
    s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").as_bytes())
        .await
        .expect("write");
    let mut out = String::new();
    s.read_to_string(&mut out).await.expect("read");
    out
}

/// §10.2: a saved Port file triggers one compile; ignored paths do not.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn watcher_recompiles_on_relevant_changes_only() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().to_path_buf();
    let map_dir = root.join(".scopic");
    std::fs::create_dir_all(&map_dir).expect("map dir");
    std::fs::create_dir_all(root.join("target")).expect("target dir");
    let calls = Arc::new(Mutex::new(0u32));
    let compile_fn: CompileFn = {
        let calls = Arc::clone(&calls);
        Arc::new(move || {
            *calls.lock().expect("lock") += 1;
            Ok(build(INDEX, OTHER))
        })
    };
    let live = start_live(build(INDEX, OTHER), compile_fn);
    let roots = scopic_server::WatchRoots {
        map_dir: map_dir.clone(),
        target_root: root.clone(),
    };
    let _guard = scopic_server::start_watching(&roots, &live).expect("watch");
    tokio::time::sleep(Duration::from_millis(200)).await;

    std::fs::write(root.join("target/noise.o"), "x").expect("noise");
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(*calls.lock().expect("lock"), 0, "build output is ignored");

    std::fs::write(map_dir.join("index.md"), INDEX).expect("save");
    let mut waited = 0;
    while *calls.lock().expect("lock") == 0 && waited < 50 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        waited += 1;
    }
    // Platforms may split one save into several debounce windows; at least one compile.
    assert!(
        *calls.lock().expect("lock") >= 1,
        "a save triggers a compile"
    );
}
