use crate::redis::{get_redis_last, redis_session_get, redis_sessions_all};
use crate::session::drop_session;
use anyhow::Context;
use redis::aio::ConnectionManager;
use shared::ServerEvent;
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, RwLock};
use tokio::sync::mpsc;

type Clients = RwLock<HashMap<String, mpsc::Sender<ServerEvent>>>;

static CHANNEL_MAP: LazyLock<Clients> = LazyLock::new(|| RwLock::new(HashMap::new()));

pub fn set_channel(session: impl Into<String>, sender: mpsc::Sender<ServerEvent>) {
    match CHANNEL_MAP.write() {
        Ok(mut map) => {
            map.insert(session.into(), sender);
        }
        Err(err) => {
            tracing::error!("set_channel::err {:?}", err);
        }
    }
}

pub async fn update_channel(session_id: String, session_sse: String) -> anyhow::Result<()> {
    let mut map = CHANNEL_MAP
        .write()
        .map_err(|e| anyhow::anyhow!("update_channel::write {e:?}"))?;

    let sender = map
        .remove(&session_sse)
        .ok_or_else(|| anyhow::anyhow!("update_channel::sender not found {session_sse:?}"))?;

    map.insert(session_id, sender);

    Ok(())
}

async fn drop_channels() {
    if let Ok(mut map) = CHANNEL_MAP.write() {
        map.retain(|_, channel| !channel.is_closed());
    }
}

async fn send_channel(session: impl Into<String>, data: ServerEvent) -> anyhow::Result<()> {
    let session: String = session.into();

    let sender = {
        let map = CHANNEL_MAP
            .read()
            .map_err(|e| anyhow::anyhow!("send_channel::read {e:?}"))?;

        map.get(&session)
            .ok_or_else(|| anyhow::anyhow!("send_channel::sender not found {session:?}"))?
            .clone()
    };

    sender
        .send(data)
        .await
        .map_err(|e| anyhow::anyhow!("send_channel::send {e:?}"))?;

    Ok(())
}

pub async fn send_by_idu(
    conn: ConnectionManager,
    idu: i32,
    data: ServerEvent,
) -> anyhow::Result<()> {
    if idu == 0 {
        return Ok(());
    }
    for k in redis_sessions_all(conn.clone())
        .await
        .context("send_by_idu")?
    {
        let session_id = get_redis_last(&k);
        if let Some(session) = redis_session_get(conn.clone(), &session_id)
            .await
            .context("send_by_idu")?
            && session.idu == idu
            && session.active
        {
            send_channel(session_id, data.clone())
                .await
                .context("send_by_idu")?;
        }
    }

    Ok(())
}

pub async fn sync_channel(conn: ConnectionManager) -> anyhow::Result<()> {
    drop_channels().await;

    let active_sessions = CHANNEL_MAP
        .read()
        .map_err(|e| anyhow::anyhow!("sync_channel::read {e:?}"))?
        .keys()
        .cloned()
        .collect::<HashSet<_>>();

    for k in redis_sessions_all(conn.clone())
        .await
        .context("sync_channel")?
    {
        let session_id = get_redis_last(&k);
        if let Some(session) = redis_session_get(conn.clone(), &session_id)
            .await
            .context("sync_channel")?
            && session.active
            && !active_sessions.contains(&session_id)
        {
            drop_session(conn.clone(), &session_id)
                .await
                .context("sync_channel")?;
        }
    }

    Ok(())
}
