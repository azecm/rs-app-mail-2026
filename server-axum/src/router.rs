use crate::{channels::set_channel, points::_router::data_router, state::AppState};
use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use futures_util::stream::Stream;
use shared::{SSE_CHANNEL, ServerEvent};
use std::{convert::Infallible, time::Duration};
use tokio::sync::mpsc;
use tokio_stream::{StreamExt as _, wrappers::ReceiverStream};

pub struct AppError(anyhow::Error);

impl<E> From<E> for AppError
where
    E: Into<anyhow::Error>,
{
    fn from(err: E) -> Self {
        Self(err.into())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        tracing::error!("{:?}", self.0);
        (StatusCode::OK, "error").into_response()
    }
}

pub async fn transport_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let get_header = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("unknown")
    };
    let browser = get_header("user-agent");
    let data = data_router(state, &body, browser).await?;

    Ok(([(header::CONTENT_TYPE, "application/octet-stream")], data))
}

pub async fn sse_handler() -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let id = uuid::Uuid::new_v4().to_string();

    let (tx, rx) = mpsc::channel::<ServerEvent>(32);

    tx.send(ServerEvent::Initialized(id.clone())).await.ok();

    set_channel(&id, tx);

    let stream = ReceiverStream::new(rx).map(|msg| {
        Ok(Event::default()
            .event(SSE_CHANNEL)
            .data(toml::to_string(&msg).unwrap_or_default()))
    });

    Sse::new(stream).keep_alive(
        KeepAlive::default()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    )
}
