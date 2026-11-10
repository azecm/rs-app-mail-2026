use crate::channels::send_by_idu;
use crate::utils::ebox_box;
use anyhow::Context;
use bitcode::Encode;
use chrono::{DateTime, Utc};
use const_format::formatcp;
use redis::aio::ConnectionManager;
use serde::{Deserialize, Serialize};
use shared::{DataEBox, SSEMessage, ServerEvent};
use sqlx::PgPool;
use sqlx::prelude::FromRow;
use sqlx::types::Json;

const IDB: &str = "idb";
const IDU: &str = "idu";
const BOX: &str = "box";
const DATE: &str = "created_at";
const SOURCE_FILE: &str = "source_file";
const SENDER: &str = "sender";
const RECIPIENT: &str = "recipient";
const SUBJECT: &str = "subject";
const CONTENT: &str = "content";
const ATTACHMENTS: &str = "attachments";
const TABLE: &str = "emails.boxes";

const BY_PAGE: i64 = 30;

#[derive(Clone, FromRow)]
pub struct DBBox {
    pub idb: i64,
    pub created_at: DateTime<Utc>,
    pub source_file: String,
    pub sender: Json<DBMailAddress>,
    pub recipient: Json<DBMailAddress>,
    pub subject: String,
    pub content: String,
    pub attachments: Option<Json<DBMailAttachments>>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct DBMailAddress {
    pub name: Option<String>,
    pub address: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct DBMailAttachments {
    pub key: String,
    pub list: Vec<DBMailAttachmentItem>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct DBMailAttachmentItem {
    pub id: usize,
    #[serde(alias = "fileName")]
    pub file_name: String,
    pub size: u64,
}

const SELECT_BOX_ROW: &str = formatcp!(
    "select {IDB},{DATE},{SENDER},{RECIPIENT},{SUBJECT},{CONTENT},{ATTACHMENTS},{SOURCE_FILE} from {TABLE}"
);

const QUERY_BOX_PAGE: &str = formatcp!(
    "{SELECT_BOX_ROW} where {IDU}=$1 and {BOX}=$2 order by {DATE} desc offset $3 limit {BY_PAGE};"
);

pub async fn db_box_page(
    pool: &PgPool,
    idu: i32,
    ebox: DataEBox,
    page: usize,
) -> anyhow::Result<Vec<DBBox>> {
    let email_box = ebox_box(ebox);
    let offset: i64 = (page as i64) * BY_PAGE;
    sqlx::query_as::<_, DBBox>(QUERY_BOX_PAGE)
        .bind(idu)
        .bind(email_box)
        .bind(offset)
        .fetch_all(pool)
        .await
        .context("db_box_page")
}

const QUERY_BOX_NEWS: &str =
    formatcp!("{SELECT_BOX_ROW} where {IDU}=$1 and {BOX}=$2 order by {DATE} desc;");

pub async fn db_box_news(pool: &PgPool, idu: i32) -> anyhow::Result<Vec<DBBox>> {
    let email_box = 0;
    sqlx::query_as::<_, DBBox>(QUERY_BOX_NEWS)
        .bind(idu)
        .bind(email_box)
        .fetch_all(pool)
        .await
        .context("db_box_news")
}

const QUERY_MESSAGE: &str = formatcp!("{SELECT_BOX_ROW} where {IDU}=$1 and {IDB}=$2;");

pub async fn db_message(pool: &PgPool, idu: i32, idb: i64) -> anyhow::Result<Option<DBBox>> {
    sqlx::query_as::<_, DBBox>(QUERY_MESSAGE)
        .bind(idu)
        .bind(idb)
        .fetch_optional(pool)
        .await
        .context("db_message")
}

#[derive(Debug, Clone, FromRow, Encode)]
pub struct DBSourceFile {
    pub source_file: String,
}

const QUERY_SOURCE_FILE: &str =
    formatcp!("select {SOURCE_FILE} from {TABLE} where {IDU}=$1 and {IDB}=$2;");

pub async fn db_message_source(
    pool: &PgPool,
    idu: i32,
    idb: i64,
) -> anyhow::Result<Option<DBSourceFile>> {
    sqlx::query_as::<_, DBSourceFile>(QUERY_SOURCE_FILE)
        .bind(idu)
        .bind(idb)
        .fetch_optional(pool)
        .await
        .context("db_message_source")
}

const QUERY_MESSAGE_MOVE: &str =
    formatcp!("update {TABLE} set {BOX}=$1 where {IDU}=$2 and {IDB}=$3;");

pub async fn db_message_move(
    pool: &PgPool,
    idu: i32,
    idb: i64,
    ebox: DataEBox,
) -> anyhow::Result<bool> {
    let box_target = ebox_box(ebox);
    let result = sqlx::query(QUERY_MESSAGE_MOVE)
        .bind(box_target)
        .bind(idu)
        .bind(idb)
        .execute(pool)
        .await
        .context("db_message_move")?;
    Ok(result.rows_affected() == 1)
}

const QUERY_INSERT: &str = formatcp!(
    "insert into {TABLE} ({SOURCE_FILE}, {SENDER}, {RECIPIENT}, {SUBJECT}, {CONTENT}, {ATTACHMENTS}) values ($1,$2,$3,$4,$5,$6) returning {IDB};"
);

#[allow(clippy::too_many_arguments)]
pub async fn db_message_add(
    pool: &PgPool,
    redis: ConnectionManager,
    idu: i32,
    ebox: DataEBox,
    source_file: String,
    sender: DBMailAddress,
    recipient: DBMailAddress,
    subject: String,
    content: String,
    attachments: Option<DBMailAttachments>,
) -> anyhow::Result<()> {
    // {SOURCE_FILE}, {SENDER}, {RECIPIENT}, {SUBJECT}, {CONTENT}, {ATTACHMENTS}
    let idb = sqlx::query_scalar::<_, i64>(QUERY_INSERT)
        .bind(source_file)
        .bind(Json(sender))
        .bind(Json(recipient))
        .bind(subject)
        .bind(content)
        .bind(Json(attachments))
        .fetch_one(pool)
        .await?;

    send_by_idu(
        redis,
        idu,
        ServerEvent::Message(SSEMessage::Load(idb, ebox)),
    )
    .await?;

    Ok(())
}
