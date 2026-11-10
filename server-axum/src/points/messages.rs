use crate::{
    channels::send_by_idu,
    db::{
        t_boxes::{
            DBMailAddress, DBMailAttachmentItem, DBMailAttachments, db_message, db_message_add,
            db_message_move,
        },
        t_user::db_user_by_idu,
    },
    mail_send::send_message,
    paths::{attach_temp_file, file_rename, path_to_attachment_k_id},
    points::common::transport_messages,
    state::AppState,
};
use anyhow::Context;
use shared::{
    DataEBox, DataFileItem, DataMessageParams, DataMessageResults, DataResults, SSEMessage,
    ServerEvent,
};
use sqlx::PgPool;
use uuid::Uuid;

pub async fn data_messages(
    state: AppState,
    idu: i32,
    data: DataMessageParams,
) -> anyhow::Result<DataResults> {
    match data {
        DataMessageParams::Move(idb, box_from, box_to) => {
            move_message(state, idu, idb, box_from, box_to).await
        }
        DataMessageParams::Load(idb, ebox) => load_message(&state.db, idu, idb, ebox).await,
        DataMessageParams::Send(recipient, subject, content, attachment) => {
            send_email(state, recipient, subject, content, attachment, idu).await
        }
    }
}

async fn move_message(
    state: AppState,
    idu: i32,
    idb: i64,
    ebox_from: DataEBox,
    ebox_to: DataEBox,
) -> anyhow::Result<DataResults> {
    if db_message_move(&state.db, idu, idb, ebox_to).await? {
        send_by_idu(
            state.redis,
            idu,
            ServerEvent::Message(SSEMessage::Moved(idb, ebox_from, ebox_to)),
        )
        .await
        .context("move_message")?;
        Ok(DataResults::Skip)
    } else {
        Ok(DataResults::Error("Ошибка при перемещении".to_string()))
    }
}

async fn load_message(
    pool: &PgPool,
    idu: i32,
    idb: i64,
    ebox: DataEBox,
) -> anyhow::Result<DataResults> {
    if let Some(data) = db_message(pool, idu, idb).await? {
        Ok(DataResults::Message(DataMessageResults::Loaded(
            transport_messages(&data),
            ebox,
        )))
    } else {
        Ok(DataResults::Skip)
    }
}

async fn send_email(
    state: AppState,
    recipient: String,
    subject: String,
    content: String,
    attachments: Vec<DataFileItem>,
    idu: i32,
) -> anyhow::Result<DataResults> {
    let user = db_user_by_idu(&state.db, idu).await?;
    let sender = format!("{} <{}>", user.name, user.email);
    let send_result =
        send_message(&sender, &recipient, &subject, &content, &attachments, idu).await;

    if send_result {
        let (name, address) = email_struct(&sender);
        let sender: DBMailAddress = DBMailAddress { name, address };

        let (name, address) = email_struct(&recipient);
        let recipient: DBMailAddress = DBMailAddress { name, address };

        let mut res_attachments: Option<DBMailAttachments> = None;
        if !attachments.is_empty() {
            let key = Uuid::new_v4().to_string();
            let mut list: Vec<DBMailAttachmentItem> = Vec::new();
            for (index, item) in attachments.iter().enumerate() {
                let id = index + 1;
                let target_file = path_to_attachment_k_id(&sender.address, &key, id);
                let source_file = attach_temp_file(idu, &item.temp_file());

                match file_rename(&source_file, &target_file).await {
                    Ok(_) => {
                        list.push(DBMailAttachmentItem {
                            id,
                            size: item.size,
                            file_name: item.file_name.to_string(),
                        });
                    }
                    Err(e) => {
                        tracing::error!("send_email::file_rename {e:?}")
                    }
                }
            }
            res_attachments = Some(DBMailAttachments { key, list })
        }

        db_message_add(
            &state.db,
            state.redis.clone(),
            idu,
            DataEBox::Sent,
            String::new(),
            sender,
            recipient,
            subject,
            content,
            res_attachments,
        )
        .await?;
    }
    Ok(DataResults::Message(DataMessageResults::Send(send_result)))
}

fn email_struct(text: &str) -> (Option<String>, String) {
    if let Ok(data) = mailparse::addrparse(text)
        && let Some(email) = data.first()
    {
        match email {
            mailparse::MailAddr::Group(info) => {
                if let Some(info) = info.addrs.first() {
                    return (info.display_name.clone(), info.addr.clone());
                }
            }
            mailparse::MailAddr::Single(info) => {
                return (info.display_name.clone(), info.addr.clone());
            }
        }
    }
    (None, "".to_string())
}
