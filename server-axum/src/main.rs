mod channels;
mod constants;
mod db;
mod mail_send;
mod paths;
mod points;
mod redis;
mod router;
mod session;
mod state;
mod tasks;
mod types;
mod utils;

use crate::{
    paths::get_frontend_path,
    router::{sse_handler, transport_handler},
    state::state_init,
    tasks::task_start,
    utils::is_docker,
};
use anyhow::Context;
use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderName, HeaderValue},
    routing::{get, post},
};
use shared::{URL_SSE, URL_TRANSPORT};
use tower_http::{
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
};

#[tokio::main(worker_threads = 2)]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let state = state_init().await.context("main: state_init")?;

    task_start(state.db.clone(), state.redis.clone());

    let frontend_path = get_frontend_path();
    let spa_service = ServeDir::new(&frontend_path)
        .fallback(ServeFile::new(format!("{frontend_path}/index.html")));

    let mut app = Router::new()
        .route(format!("/{URL_SSE}").as_str(), get(sse_handler))
        .route(
            format!("/{URL_TRANSPORT}").as_str(),
            post(transport_handler).layer(DefaultBodyLimit::max(50 * 1024 * 1024)),
        )
        .fallback_service(spa_service)
        .layer(DefaultBodyLimit::max(2 * 1024 * 1024))
        .with_state(state);

    if is_docker() {
        let csp_source = std::fs::read_to_string("/app/static/csp.txt")
            .map(|s| s.trim().to_string())
            .unwrap_or_default();

        let csp_policy = if csp_source.is_empty() {
            "default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self' 'wasm-unsafe-eval';".to_string()
        } else {
            format!(
                "default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self' 'wasm-unsafe-eval' '{csp_source}';"
            )
        };

        if let Ok(csp_header) = HeaderValue::from_str(&csp_policy) {
            app = app.layer(SetResponseHeaderLayer::overriding(
                HeaderName::from_static("content-security-policy"),
                csp_header,
            ));
        }

        app = app.layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static("x-frame-options"),
            HeaderValue::from_static("DENY"),
        ));
    }

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3035")
        .await
        .context("main: bind 0.0.0.0:3035")?;
    axum::serve(listener, app).await.context("main: serve")?;

    Ok(())
}
