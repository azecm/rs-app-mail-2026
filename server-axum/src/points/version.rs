use base64::Engine;
use sha2::{Digest, Sha256};
use shared::DataResults;

use crate::{channels::send_by_idu, state::AppState};

pub async fn data_version(
    state: AppState,
    idu: i32,
    sse_key: String,
) -> anyhow::Result<DataResults> {
    // игнорируем ошибку (после обновлении страницы - уже некому отправлять)
    let _ = send_by_idu(
        state.redis.clone(),
        idu,
        shared::ServerEvent::Checker(sse_key),
    )
    .await;

    let data = tokio::fs::read("client-leptos/release/index.html")
        .await
        .unwrap_or_default();

    let mut hasher = Sha256::new();
    hasher.update(data);
    let hash = hasher.finalize();

    Ok(DataResults::Version(
        base64::engine::general_purpose::STANDARD.encode(hash),
    ))
}
