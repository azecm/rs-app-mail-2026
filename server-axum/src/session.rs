use redis::aio::ConnectionManager;

use crate::redis::{redis_session_drop, redis_session_get, redis_session_set};
use crate::types::Session;
use std::cmp;

pub async fn init_session(
    conn: ConnectionManager,
    idu: i32,
    browser: &str,
    hardware: &[u8; 32],
) -> anyhow::Result<(String, String)> {
    let auth_id = uuid::Uuid::new_v4().to_string();
    let session_id = uuid::Uuid::new_v4().to_string();

    let session = Session::new(idu, browser, *hardware);

    redis_session_set(conn.clone(), &session_id, &session.active(), 1).await?;
    redis_session_set(conn, &auth_id, &session.auth(), 30).await?;

    Ok((session_id, auth_id))
}

pub async fn drop_session(conn: ConnectionManager, id: &str) -> anyhow::Result<()> {
    redis_session_drop(conn, id).await?;
    Ok(())
}

pub async fn get_session(
    conn: ConnectionManager,
    session: &str,
    browser: &str,
    hardware: &[u8; 32],
) -> anyhow::Result<Option<Session>> {
    if let Some(session) = redis_session_get(conn, session).await?
        && session.device == *hardware
        && diff_browser(&session.browser, browser) < 5
    {
        Ok(Some(session))
    } else {
        Ok(None)
    }
}

fn diff_browser(b1: &str, b2: &str) -> usize {
    let min = cmp::min(b1.len(), b2.len());
    let max = cmp::max(b1.len(), b2.len());
    let mut result = max - min;

    for i in 0..min {
        if b1.chars().nth(i) != b2.chars().nth(i) {
            result += 1;
        }
    }

    result
}
