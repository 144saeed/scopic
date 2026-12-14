//! `scopic-server` — Local HTTP server for `scopic serve` (§11.3, §18.1).

use axum::Router;
use axum::extract::{Path as AxumPath, State};
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use scopic_engine::CompileOutput;
use scopic_ir::RuntimeKindIR;
use scopic_shell::{KATEX_FONTS, KATEX_JS, SHELL_CSS, SHELL_JS, katex_css_with_font_urls};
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
}

struct AppState {
    compiled: CompileOutput,
}

/// Build the Axum router serving the Web Shell and compiled IR shards.
pub fn build_router(compiled: CompileOutput) -> Router {
    let state = Arc::new(AppState { compiled });
    Router::new()
        .route("/", get(serve_index))
        .route("/app.js", get(serve_js))
        .route("/app.css", get(serve_css))
        .route("/manifest.json", get(serve_manifest))
        .route("/ports/{file}", get(serve_port))
        .route("/assets/{file}", get(serve_asset))
        .route("/rt/katex.min.css", get(serve_katex_css))
        .route("/rt/katex.min.js", get(serve_katex_js))
        .route("/rt/fonts/{file}", get(serve_katex_font))
        .with_state(state)
}

/// Start serving the compiled map synchronously on `127.0.0.1:<port>` (encapsulates Tokio runtime, B-3).
///
/// # Errors
/// Returns [`ServerError`] if building the runtime, binding, or serving fails.
pub fn serve_map_blocking(compiled: CompileOutput, port: u16) -> Result<(), ServerError> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    rt.block_on(serve_map(compiled, port))
}

/// Start serving the compiled map on `127.0.0.1:<port>`.
///
/// # Errors
/// Returns [`ServerError`] if binding or serving fails.
pub async fn serve_map(compiled: CompileOutput, port: u16) -> Result<(), ServerError> {
    let bind_addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&bind_addr)
        .await
        .map_err(|source| ServerError::Bind {
            addr: bind_addr.clone(),
            source,
        })?;

    let local_addr: SocketAddr = listener.local_addr()?;
    println!("ScOpic serving map at http://{local_addr}");

    let router = build_router(compiled);
    axum::serve(listener, router).await?;
    Ok(())
}

async fn serve_index(State(state): State<Arc<AppState>>) -> Html<String> {
    let title = escape_html(&state.compiled.manifest.map.title);
    let katex_head = if state
        .compiled
        .manifest
        .runtimes
        .iter()
        .any(|r| r.kind == RuntimeKindIR::Katex)
    {
        "  <link rel=\"stylesheet\" href=\"/rt/katex.min.css\">\n  <script type=\"text/plain\" id=\"scopic-rt-katex\" data-src=\"/rt/katex.min.js\"></script>\n"
    } else {
        ""
    };
    Html(format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <link rel="icon" href="data:,">
  <title>{title} — ScOpic</title>
  <link rel="stylesheet" href="/app.css">
{katex_head}</head>
<body>
  <div id="scopic-app"></div>
  <script src="/app.js" defer></script>
</body>
</html>
"#
    ))
}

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

async fn serve_manifest(State(state): State<Arc<AppState>>) -> Response {
    match serde_json::to_vec_pretty(&state.compiled.manifest) {
        Ok(bytes) => ([(header::CONTENT_TYPE, "application/json")], bytes).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn serve_port(
    State(state): State<Arc<AppState>>,
    AxumPath(file): AxumPath<String>,
) -> Response {
    let id = file.strip_suffix(".json").unwrap_or(&file);
    let Some(shard) = state.compiled.ports.get(id) else {
        return (StatusCode::NOT_FOUND, format!("unknown port `{id}`")).into_response();
    };
    match serde_json::to_vec_pretty(shard) {
        Ok(bytes) => ([(header::CONTENT_TYPE, "application/json")], bytes).into_response(),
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

async fn serve_katex_font(AxumPath(file): AxumPath<String>) -> Response {
    match KATEX_FONTS.iter().find(|(name, _)| *name == file) {
        Some((_, bytes)) => ([(header::CONTENT_TYPE, "font/woff2")], *bytes).into_response(),
        None => (StatusCode::NOT_FOUND, "unknown font").into_response(),
    }
}

/// Content-addressed assets only (`<hash>.<ext>`); no path-based file serving (§14.2).
async fn serve_asset(
    State(state): State<Arc<AppState>>,
    AxumPath(file): AxumPath<String>,
) -> Response {
    let hash = file.split_once('.').map_or(file.as_str(), |(h, _)| h);
    match state.compiled.assets.entries.get(hash) {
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
