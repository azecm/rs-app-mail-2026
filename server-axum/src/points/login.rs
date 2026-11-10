use crate::channels::{sync_channel, update_channel};
use crate::db::t_user::{db_user_by_idu, db_user_login};
use crate::session::{drop_session, get_session, init_session};
use crate::state::AppState;
use anyhow::Context;
use shared::{DataLoginParams, DataResults, TransportParams};

pub async fn data_login(
    state: AppState,
    data: DataLoginParams,
    browser: &str,
    params: &TransportParams,
) -> anyhow::Result<DataResults> {
    let ctx = "data_login";
    let res = db_user_login(&state.db, &data.email, &data.login, &data.pass)
        .await
        .context(ctx)?;
    if let Some(res) = res {
        Ok(DataResults::Login(Ok(init_session(
            state.redis.clone(),
            res.idu,
            browser,
            &params.hardware,
        )
        .await
        .context(ctx)?)))
    } else {
        Ok(DataResults::Login(Err("что-то пошло не так".to_string())))
    }
}

pub async fn data_auth(
    state: AppState,
    (auth_id, email): (String, String),
    browser: &str,
    params: &TransportParams,
) -> anyhow::Result<DataResults> {
    let ctx = "data_auth";
    let mut result = DataResults::Auth(None);
    if let Some(session) = get_session(state.redis.clone(), &auth_id, browser, &params.hardware)
        .await
        .context(ctx)?
    {
        let user = db_user_by_idu(&state.db, session.idu).await.context(ctx)?;
        if user.email == email {
            result = DataResults::Auth(Some(
                init_session(state.redis.clone(), session.idu, browser, &params.hardware)
                    .await
                    .context(ctx)?,
            ));
        }
    }

    drop_session(state.redis.clone(), &auth_id)
        .await
        .context(ctx)?;

    Ok(result)
}

pub async fn data_join(
    state: AppState,
    session_id: String,
    session_sse: String,
) -> anyhow::Result<DataResults> {
    update_channel(session_id, session_sse).await?;
    sync_channel(state.redis.clone()).await?;
    Ok(DataResults::Skip)
}
