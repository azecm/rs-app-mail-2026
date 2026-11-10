use anyhow::Context;
use axum::extract::FromRef;
use redis::Client;
use redis::aio::ConnectionManager;
use serde::Deserialize;
use sqlx::postgres::{PgPoolOptions, PgSslMode};
use sqlx::{PgPool, postgres::PgConnectOptions};
use std::time::Duration;

const DB_PARAMS: &str = include_str!("../env.toml");
#[derive(Debug, Deserialize)]
struct DBParams {
    db: String,
    user: String,
    password: String,
    host: String,
    port: u16,
}

#[derive(Clone, FromRef)]
pub struct AppState {
    pub db: PgPool,
    pub redis: ConnectionManager,
}

const REDIS_PARAM: &str = "redis://127.0.0.1/";

pub async fn state_init() -> anyhow::Result<AppState> {
    Ok(AppState {
        db: get_pg().await?,
        redis: get_redis().await?,
    })
}

async fn get_pg() -> anyhow::Result<PgPool> {
    let p: DBParams = toml::from_str(DB_PARAMS).context("get_pg: toml::from_str DB_PARAMS")?;

    let host = std::env::var("PG_HOST").unwrap_or(p.host);
    let port = std::env::var("PG_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(p.port);
    let user = std::env::var("PG_USER").unwrap_or(p.user);
    let password = std::env::var("PG_PASSWORD").unwrap_or(p.password);
    let db = std::env::var("PG_DB").unwrap_or(p.db);

    let connect_options = PgConnectOptions::new()
        .host(&host)
        .port(port)
        .username(&user)
        .password(&password)
        .database(&db)
        .ssl_mode(PgSslMode::Disable)
        .application_name("mail_app");

    PgPoolOptions::new()
        .max_connections(10)
        .min_connections(2)
        .acquire_timeout(Duration::from_secs(5))
        .connect_with(connect_options)
        .await
        .context(format!("get_pg: connect_with {}:{}/{}", host, port, db))
}

async fn get_redis() -> anyhow::Result<ConnectionManager> {
    let redis_url = std::env::var("REDIS_URL").unwrap_or_else(|_| REDIS_PARAM.to_string());
    Client::open(redis_url)
        .context("get_redis: Client::open")?
        .get_connection_manager()
        .await
        .context("get_redis: get_connection_manager")
}
