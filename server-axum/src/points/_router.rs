use crate::points::box_data::data_box;
use crate::points::files::data_files;
use crate::points::init::data_init;
use crate::points::login::{data_auth, data_join, data_login};
use crate::points::messages::data_messages;
use crate::points::notes::{data_note_content, data_notes};
use crate::points::version::data_version;
use crate::session::get_session;
use crate::state::AppState;
use crate::utils::data_to_bytes;
use anyhow::Context;
use bytes::Bytes;
use shared::decrypt_data;
use shared::{DataConnParams, DataParams, DataResults, TEST_KEY};

pub async fn data_router(state: AppState, bytes: &[u8], browser: &str) -> anyhow::Result<Bytes> {
    let (data, params) = decrypt_data::<DataParams>(bytes, &TEST_KEY)?;

    let result = match data {
        DataParams::Login(data) => data_login(state, data, browser, &params).await,
        DataParams::Auth(session, email) => {
            data_auth(state, (session, email), browser, &params).await
        }
        DataParams::Conn(data) => {
            let session = if let Some(session) = params.session.clone() {
                get_session(state.redis.clone(), &session, browser, &params.hardware)
                    .await
                    .context("data_router")?
            } else {
                None
            };
            match session {
                Some(session) => match data {
                    DataConnParams::Version(sse_key) => {
                        data_version(state, session.idu, sse_key).await
                    }
                    DataConnParams::Init => data_init(state, session.idu).await,
                    DataConnParams::Notes(data) => data_notes(state, session.idu, data).await,
                    DataConnParams::NoteContent(id) => {
                        data_note_content(state, session.idu, id).await
                    }
                    DataConnParams::Join(session_id, session_sse) => {
                        data_join(state, session_id, session_sse).await
                    }
                    DataConnParams::Box(data) => data_box(state, session.idu, data).await,
                    DataConnParams::Message(data) => data_messages(state, session.idu, data).await,
                    DataConnParams::Files(data) => data_files(state, session.idu, data).await,
                },
                None => Ok(DataResults::Skip),
            }
        }
    }?;

    data_to_bytes(&result)
}
