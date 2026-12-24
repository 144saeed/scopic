//! `scopic-server` — the live dev server for `scopic serve` (§10).
//!
//! The router serves the shell and the *current* snapshot; a watcher feeds the
//! scheduler, which recompiles (latest wins) and pushes updates over the dev
//! `WebSocket` (§4.7, §10.7).

mod live;
mod watch;
mod ws;

pub use live::{AUTO_BASELINE_QUIET, COMPILING_HINT_AFTER, DevHost, Live, Snapshot, diff};
pub use watch::{DEBOUNCE, WatchGuard, WatchRoots, start as start_watching};

use axum::Router;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use scopic_engine::CompileOutput;
use scopic_shell::{
    JS_RUNTIMES, KATEX_FONTS, KATEX_JS, SHELL_CSS, SHELL_JS, js_runtime, katex_css_with_font_urls,
};
use std::fmt::Write as _;
use std::hash::{BuildHasher, Hasher};
use std::net::SocketAddr;
use std::sync::Arc;
use thiserror::Error;
use tokio::net::TcpListener;

#[derive(Error, Debug)]
pub enum ServerError {
    #[error("failed to bind TCP listener on `{addr}`: {source}")]
    Bind {
        addr: String,
        #[source]
        source: std::io::Error,
    },

    #[error("HTTP server error: {0}")]
    Serve(#[from] std::io::Error),

    #[error("cannot watch for changes: {0}")]
    Watch(String),
}

/// `scopic serve` settings.
pub struct DevOptions {
    pub port: u16,
    /// `None`: serve the initial compile without watching (tests, `--no-watch`).
    pub watch: Option<WatchRoots>,
    /// Compiles, writes the lock, opens the editor.
    pub host: Arc<dyn DevHost>,
}

/// Build the router over live state.
pub fn router(live: Arc<Live>) -> Router {
    Router::new()
        .route("/", get(serve_index))
        .route("/app.js", get(serve_js))
        .route("/app.css", get(serve_css))
        .route("/manifest.json", get(serve_manifest))
        .route("/__scop/manifest", get(serve_manifest))
        .route("/ports/{file}", get(serve_port))
        .route("/__scop/port/{file}", get(serve_port))
        .route("/__scop/ws", get(serve_ws))
        .route("/assets/{file}", get(serve_asset))
        .route("/rt/katex.min.css", get(serve_katex_css))
        .route("/rt/katex.min.js", get(serve_katex_js))
        .route("/rt/fonts/{file}", get(serve_katex_font))
        .route("/rt/{file}", get(serve_js_runtime))
        .layer(middleware::from_fn(loopback_host_only))
        .with_state(live)
}

/// DNS rebinding (§14.2): a page on another site may resolve its own name to
/// 127.0.0.1 and reach this server; its requests still carry that name in `Host`.
/// Only loopback names are served (HTTP 421 otherwise).
async fn loopback_host_only(req: Request<axum::body::Body>, next: Next) -> Response {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    if is_loopback_authority(host) {
        next.run(req).await
    } else {
        (
            StatusCode::MISDIRECTED_REQUEST,
            "scopic serve answers only on localhost",
        )
            .into_response()
    }
}

/// `localhost`, `127.0.0.1` or `[::1]`, with or without a port.
fn is_loopback_authority(authority: &str) -> bool {
    let host = if let Some(rest) = authority.strip_prefix('[') {
        match rest.split_once(']') {
            Some((h, port)) if port.is_empty() || port.starts_with(':') => h,
            _ => return false,
        }
    } else {
        authority.split(':').next().unwrap_or_default()
    };
    matches!(
        host.to_ascii_lowercase().as_str(),
        "localhost" | "127.0.0.1" | "::1"
    )
}

/// A browser sends `Origin` on every `WebSocket` upgrade; it must be this server's
/// own (loopback) origin. A client without `Origin` is not a web page (§14.2).
fn loopback_origin(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };
    origin
        .to_str()
        .ok()
        .and_then(|o| o.strip_prefix("http://"))
        .is_some_and(is_loopback_authority)
}

/// Start the live state (scheduler) on the current runtime.
#[must_use]
pub fn start_live(initial: CompileOutput, host: Arc<dyn DevHost>) -> Arc<Live> {
    live::start(initial, host, new_session())
}

/// Run `scopic serve` until interrupted (encapsulates the Tokio runtime, B-3).
///
/// # Errors
/// Returns [`ServerError`] if building the runtime, binding, watching or serving fails.
pub fn serve_dev_blocking(initial: CompileOutput, opts: DevOptions) -> Result<(), ServerError> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    rt.block_on(serve_dev(initial, opts))
}

/// Run `scopic serve` on `127.0.0.1:<port>`.
///
/// # Errors
/// Returns [`ServerError`] if binding, watching or serving fails.
pub async fn serve_dev(initial: CompileOutput, opts: DevOptions) -> Result<(), ServerError> {
    let bind_addr = format!("127.0.0.1:{}", opts.port);
    let listener = TcpListener::bind(&bind_addr)
        .await
        .map_err(|source| ServerError::Bind {
            addr: bind_addr.clone(),
            source,
        })?;
    let local_addr: SocketAddr = listener.local_addr()?;

    let live = start_live(initial, opts.host);
    let _guard = match opts.watch {
        Some(roots) => {
            Some(watch::start(&roots, &live).map_err(|e| ServerError::Watch(e.to_string()))?)
        }
        None => None,
    };
    println!("ScOpic serving map at http://{local_addr} (live reload on)");
    axum::serve(listener, router(live)).await?;
    Ok(())
}

/// 128 random bits from the process-seeded std hasher (no extra dependency).
fn new_session() -> String {
    let mut out = String::new();
    for salt in [0x5c0b_u64, 0x1c_u64] {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(salt);
        if let Ok(t) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            h.write_u128(t.as_nanos());
        }
        h.write_u32(std::process::id());
        let _ = write!(out, "{:016x}", h.finish());
    }
    out
}

#[derive(serde::Deserialize)]
struct WsQuery {
    #[serde(default)]
    session: String,
}

/// The session token keeps other origins' pages from opening the socket.
async fn serve_ws(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    Query(q): Query<WsQuery>,
    State(live): State<Arc<Live>>,
) -> Response {
    if !loopback_origin(&headers) {
        return (StatusCode::FORBIDDEN, "cross-origin WebSocket refused").into_response();
    }
    if q.session != live.session {
        return (StatusCode::FORBIDDEN, "invalid session").into_response();
    }
    ws.on_upgrade(move |socket| ws::client(socket, live))
}

const NO_STORE: (header::HeaderName, &str) = (header::CACHE_CONTROL, "no-store");

async fn serve_index(State(live): State<Arc<Live>>) -> Response {
    let snap = live.snapshot();
    let manifest = &snap.output.manifest;
    let title = escape_html(&manifest.map.title);
    let dev = format!(
        "  <script>window.__SCOPIC_DEV__ = {{ ws: \"/__scop/ws?session={}\" }};</script>\n",
        live.session
    );
    // Every runtime holder is always present in dev: holders are inert, runtimes load
    // only when a block needs them, and an edit may add the first formula or diagram.
    let mut runtime_head = String::from(
        "  <link rel=\"stylesheet\" href=\"/rt/katex.min.css\">\n  <script type=\"text/plain\" id=\"scopic-rt-katex\" data-src=\"/rt/katex.min.js\"></script>\n",
    );
    for rt in JS_RUNTIMES {
        let _ = writeln!(
            runtime_head,
            "  <script type=\"text/plain\" id=\"scopic-rt-{0}\" data-src=\"/rt/{0}.js\"></script>",
            rt.name
        );
    }
    let html = Html(format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <link rel="icon" href="data:,">
  <title>{title} — ScOpic</title>
  <link rel="stylesheet" href="/app.css">
{dev}{runtime_head}</head>
<body>
  <div id="scopic-app"></div>
  <script src="/app.js" defer></script>
</body>
</html>
"#
    ));
    ([NO_STORE, (header::CONTENT_SECURITY_POLICY, DEV_CSP)], html).into_response()
}

/// The dev page's policy (§11.9): like a Bundle's, but inline scripts may run (the
/// session bootstrap, and embeds edited live, whose hashes change on every save), and
/// the web socket may connect back to this server. Still no other network access.
const DEV_CSP: &str = "default-src 'none'; script-src 'self' 'unsafe-inline' blob:; \
     style-src 'self' 'unsafe-inline' blob:; img-src 'self' data: blob:; \
     font-src 'self' data: blob:; media-src 'self' data: blob:; frame-src blob: data: about:; \
     connect-src 'self'; base-uri 'none'; form-action 'none'; object-src 'none'";

async fn serve_js() -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        SHELL_JS,
    )
}

async fn serve_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        SHELL_CSS,
    )
}

async fn serve_manifest(State(live): State<Arc<Live>>) -> Response {
    match serde_json::to_vec(&live.snapshot().output.manifest) {
        Ok(bytes) => (
            [(header::CONTENT_TYPE, "application/json"), NO_STORE],
            bytes,
        )
            .into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn serve_port(State(live): State<Arc<Live>>, AxumPath(file): AxumPath<String>) -> Response {
    let id = file.strip_suffix(".json").unwrap_or(&file);
    let snap = live.snapshot();
    let Some(shard) = snap.output.ports.get(id) else {
        return (StatusCode::NOT_FOUND, format!("unknown port `{id}`")).into_response();
    };
    match serde_json::to_vec(shard) {
        Ok(bytes) => (
            [(header::CONTENT_TYPE, "application/json"), NO_STORE],
            bytes,
        )
            .into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn serve_katex_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        katex_css_with_font_urls(|f| format!("fonts/{f}")),
    )
}

async fn serve_katex_js() -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        KATEX_JS,
    )
}

/// Script-only runtimes (`/rt/{name}.js`), immutable for a given `scopic` build.
async fn serve_js_runtime(AxumPath(file): AxumPath<String>) -> Response {
    let rt = file.strip_suffix(".js").and_then(js_runtime);
    match rt {
        Some(rt) => (
            [(
                header::CONTENT_TYPE,
                "application/javascript; charset=utf-8",
            )],
            rt.js(),
        )
            .into_response(),
        None => (StatusCode::NOT_FOUND, "unknown runtime").into_response(),
    }
}

async fn serve_katex_font(AxumPath(file): AxumPath<String>) -> Response {
    match KATEX_FONTS.iter().find(|(name, _)| *name == file) {
        Some((_, bytes)) => ([(header::CONTENT_TYPE, "font/woff2")], *bytes).into_response(),
        None => (StatusCode::NOT_FOUND, "unknown font").into_response(),
    }
}

/// Content-addressed assets only (`<hash>.<ext>`); no path-based file serving (§14.2).
async fn serve_asset(State(live): State<Arc<Live>>, AxumPath(file): AxumPath<String>) -> Response {
    let hash = file.split_once('.').map_or(file.as_str(), |(h, _)| h);
    let snap = live.snapshot();
    match snap.output.assets.entries.get(hash) {
        Some(entry) => (
            [(header::CONTENT_TYPE, entry.mime.clone())],
            entry.bytes.to_vec(),
        )
            .into_response(),
        None => (StatusCode::NOT_FOUND, "unknown asset").into_response(),
    }
}

fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::{is_loopback_authority, loopback_origin};
    use axum::http::{HeaderMap, HeaderValue, header};

    #[test]
    fn only_loopback_hosts_and_origins_are_accepted() {
        for ok in [
            "localhost",
            "localhost:4747",
            "LOCALHOST:1",
            "127.0.0.1:4747",
            "[::1]:4747",
            "[::1]",
        ] {
            assert!(is_loopback_authority(ok), "{ok}");
        }
        for bad in [
            "",
            "evil.example",
            "evil.example:4747",
            "127.0.0.1.evil.example",
            "localhost.evil.example:4747",
            "[::1]x",
            "10.0.0.2:4747",
        ] {
            assert!(!is_loopback_authority(bad), "{bad}");
        }
        let mut h = HeaderMap::new();
        assert!(loopback_origin(&h), "no Origin: not a browser page");
        h.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://127.0.0.1:4747"),
        );
        assert!(loopback_origin(&h));
        h.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://evil.example"),
        );
        assert!(!loopback_origin(&h));
        h.insert(header::ORIGIN, HeaderValue::from_static("null"));
        assert!(!loopback_origin(&h));
    }
}
