use crate::types::Session;
use anyhow::Context;
use redis::AsyncTypedCommands;
use redis::aio::ConnectionManager;

const HOST: &str = "wasm-mail";
const SESSION: &str = "session";
const DAY_PERIOD: i64 = 24 * 3600;

fn get_key(part: &str, key: &str) -> String {
    format!("{HOST}:{part}:{key}")
}

pub fn get_redis_last(val: &str) -> String {
    val.split(':').next_back().unwrap().to_string()
}

pub async fn redis_keys(mut conn: ConnectionManager, pattern: &str) -> anyhow::Result<Vec<String>> {
    conn.keys(pattern)
        .await
        .context(format!("redis_keys: KEYS {pattern}"))
}

async fn redis_get(
    mut conn: ConnectionManager,
    prefix: &str,
    k: &str,
) -> anyhow::Result<Option<String>> {
    conn.get(get_key(prefix, k)).await.context("redis_get")
}

async fn redis_del(mut conn: ConnectionManager, prefix: &str, k: &str) -> anyhow::Result<usize> {
    conn.del(get_key(prefix, k)).await.context("redis_del")
}

async fn redis_expire_set(
    mut conn: ConnectionManager,
    prefix: &str,
    k: &str,
    value: &str,
    sec: i64,
) -> anyhow::Result<()> {
    let k = get_key(prefix, k);
    redis::pipe()
        .set(&k, value)
        .expire(&k, sec)
        .exec_async(&mut conn)
        .await
        .context(format!("redis_expire_set: SET+EXPIRE {k}"))
}

pub async fn redis_session_get(
    conn: ConnectionManager,
    k: &str,
) -> anyhow::Result<Option<Session>> {
    redis_get(conn, SESSION, k)
        .await?
        .map(|text| toml::from_str::<Session>(&text))
        .transpose()
        .context(format!("redis_session_get: {k}"))
}

pub async fn redis_session_set(
    conn: ConnectionManager,
    k: &str,
    session: &Session,
    days: i64,
) -> anyhow::Result<()> {
    let text = toml::to_string(session).context("session_set")?;
    redis_expire_set(conn, SESSION, k, &text, DAY_PERIOD * days).await
}

pub async fn redis_session_drop(conn: ConnectionManager, k: &str) -> anyhow::Result<usize> {
    redis_del(conn, SESSION, k).await
}

pub async fn redis_sessions_all(conn: ConnectionManager) -> anyhow::Result<Vec<String>> {
    redis_keys(conn, &get_key(SESSION, "*"))
        .await
        .context("session_all")
}
