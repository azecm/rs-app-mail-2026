use crate::channels::send_by_idu;
use anyhow::Context;
use const_format::formatcp;
use redis::aio::ConnectionManager;
use serde::Deserialize;
use shared::ServerEvent;
use shared::{DataNoteParams, DataNoteResults, SSENote};
use sqlx::prelude::FromRow;
use sqlx::types::Json;
use sqlx::{PgPool, Postgres, QueryBuilder};
use std::collections::HashSet;

const IDN: &str = "idn";
const IDP: &str = "idp";
const IDU: &str = "idu";
const POSITION: &str = "position";
const LABEL: &str = "label";
const EMAIL: &str = "email";
const CONTENT: &str = "content";
const EVENT: &str = "event";
const TABLE: &str = "emails.notes";

#[derive(Debug, Clone, FromRow)]
pub struct DBNotes {
    pub idn: i32,
    pub idp: i32,
    pub position: i32,
    pub label: String,
    pub email: String,
    pub content: String,
    pub event: Option<Json<DBNotesEvent>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DBNotesEvent {
    pub date: String,
    pub delta: i32,
    pub period: i32,
}

#[derive(Debug, Clone, FromRow, Default)]
pub struct DBNotesMini {
    pub idn: i32,
    pub idp: i32,
    pub position: i32,
}

const QUERY_NOTES_SELECT: &str = formatcp!(
    "select {IDN},{IDP},{POSITION},{LABEL},{EMAIL},{CONTENT},{EVENT} from {TABLE} where {IDU}=$1 order by {IDP},{POSITION};"
);

pub async fn db_notes_select(pool: &PgPool, idu: i32) -> anyhow::Result<Vec<DBNotes>> {
    sqlx::query_as::<_, DBNotes>(QUERY_NOTES_SELECT)
        .bind(idu)
        .fetch_all(pool)
        .await
        .context("db_notes_select")
}

const QUERY_NOTES_INSERT: &str = formatcp!(
    "insert into {TABLE} ({IDU},{IDP},{POSITION},{LABEL},{EMAIL}) values ($1,$2,$3,$4,$5) returning {IDN};"
);

pub async fn table_notes_insert(
    pool: &PgPool,
    redis: ConnectionManager,
    idu: i32,
    data: DataNoteParams,
) -> anyhow::Result<()> {
    let mut fields: Vec<String> = Vec::new();
    let mut linked: Vec<String> = Vec::new();
    let mut values: Vec<String> = Vec::new();

    if let Some(label) = &data.label {
        fields.push("label".to_string());
        linked.push(label.clone());
        values.push(format!("${}", linked.len()));
    }
    if let Some(email) = &data.email {
        fields.push("email".to_string());
        linked.push(email.clone());
        values.push(format!("${}", linked.len()));
    }

    let idp = data.idp.unwrap_or(0);
    fields.push("idp".to_string());
    values.push(idp.to_string());

    let mut prev = db_notes_position_prev(pool, idu, idp).await?;

    let position = data.position.unwrap_or((prev.len() + 1) as i32);

    fields.push("idu".to_string());
    values.push(idu.to_string());

    // {IDU},{IDP},{POSITION},{LABEL},{EMAIL}
    let idn = sqlx::query_scalar::<_, i32>(QUERY_NOTES_INSERT)
        .bind(idu)
        .bind(data.idp.unwrap_or_default())
        .bind(position)
        .bind(data.label.clone().unwrap_or_default())
        .bind(data.email.clone().unwrap_or_default())
        .fetch_one(pool)
        .await
        .context("table_notes_insert")?;

    send_by_idu(
        redis.clone(),
        idu,
        ServerEvent::NoteUpdated(SSENote::Inserted(DataNoteResults {
            idn,
            idp: data.idp,
            email: data.email,
            label: data.label,
            position: data.position,
            content: None,
            event: None,
            to: None,
        })),
    )
    .await
    .context("table_notes_insert::send_by_idu")?;

    prev.insert((position - 1) as usize, DBNotesMini { idp, position, idn });
    db_notes_test_position(pool, redis.clone(), idu, prev).await?;

    Ok(())
}

const QUERY_NOTES_REMOVE: &str =
    formatcp!("delete from {TABLE} where {IDU}=$1 and {IDN}=$2 returning {IDN};");

pub async fn table_notes_remove(
    pool: &PgPool,
    redis: ConnectionManager,
    idu: i32,
    idn: i32,
) -> anyhow::Result<()> {
    let mut prev = db_notes_position_prev(pool, idu, db_notes_idp(pool, idu, idn).await?).await?;

    let idn_removed = sqlx::query_scalar::<_, i32>(QUERY_NOTES_REMOVE)
        .bind(idu)
        .bind(idn)
        .fetch_one(pool)
        .await
        .context("table_notes_remove")?;

    if idn_removed == idn {
        send_by_idu(
            redis.clone(),
            idu,
            ServerEvent::NoteUpdated(SSENote::Remove(idn)),
        )
        .await
        .context("table_notes_remove")?;

        prev.retain(|row| row.idn != idn);
        db_notes_test_position(pool, redis.clone(), idu, prev).await?;
    }

    Ok(())
}

pub async fn table_notes_update(
    pool: &PgPool,
    redis: ConnectionManager,
    idu: i32,
    data: DataNoteParams,
) -> anyhow::Result<()> {
    let mut query: QueryBuilder<Postgres> = QueryBuilder::new(format!("UPDATE {TABLE} SET "));
    let mut separated = query.separated(", ");

    let mut has_updates = false;
    if let Some(label) = data.label.clone() {
        separated.push(format!("{LABEL} = "));
        separated.push_bind_unseparated(label);
        has_updates = true;
    }
    if let Some(email) = data.email.clone() {
        separated.push(format!("{EMAIL} = "));
        separated.push_bind_unseparated(email);
        has_updates = true;
    }
    if let Some(content) = data.content.clone() {
        separated.push(format!("{CONTENT} = "));
        separated.push_bind_unseparated(content);
        has_updates = true;
    }
    if let Some(event) = data.event.clone() {
        separated.push(format!("{EVENT} = "));
        separated.push_bind_unseparated(if event.date.is_empty() {
            None
        } else {
            Some(Json(event))
        });
        has_updates = true;
    }

    let position = if let Some(idp) = data.idp {
        Some((db_notes_position_prev(pool, idu, idp).await?.len() + 1) as i32)
    } else {
        data.position
    };
    if let Some(position) = &position {
        separated.push(format!("{POSITION} = "));
        separated.push_bind_unseparated(position);
        has_updates = true;
    }

    if let Some(idp) = &data.idp {
        separated.push(format!("{IDP} = "));
        separated.push_bind_unseparated(idp);
        has_updates = true;
    }

    if has_updates {
        let idn = data.idn;
        query.push(format!(" WHERE {IDU}= "));
        query.push_bind(idu);
        query.push(format!(" and {IDN}= "));
        query.push_bind(idn);
        // let sql = query.sql();
        query
            .build()
            .execute(pool)
            .await
            .context("table_notes_update")?;
        // .with_context(|| format!("Ошибка выполнения SQL: {:?}", sql))?;

        let label = data.label;
        let email = data.email;
        let idp = data.idp;
        let event = data.event;

        send_by_idu(
            redis.clone(),
            idu,
            ServerEvent::NoteUpdated(SSENote::Updated(DataNoteResults {
                idn,
                label,
                email,
                content: None,
                event: Some(event),
                idp,
                position,
                to: None,
            })),
        )
        .await
        .context("table_notes_update::send_by_idu[1]")?;

        if data.content.is_some() {
            send_by_idu(
                redis.clone(),
                idu,
                ServerEvent::NoteUpdated(SSENote::Content(idn)),
            )
            .await
            .context("table_notes_update::send_by_idu[2]")?;
        }

        let mut prev = match position.is_some() || data.idp.is_some() {
            true => db_notes_position_prev(pool, idu, db_notes_idp(pool, idu, idn).await?).await?,
            false => vec![],
        };
        if data.idp.is_some() {
            let current = prev.iter().position(|row| row.idn == idn);
            if let Some(current) = current {
                prev.remove(current);
            }
            db_notes_test_position(pool, redis.clone(), idu, prev).await?;
        } else if let Some(position) = position {
            let current = prev.iter().position(|row| row.idn == idn);
            if let Some(current) = current {
                let item = prev.remove(current);
                prev.insert((position - 1) as usize, item);
            }
            db_notes_test_position(pool, redis.clone(), idu, prev).await?;
        }
    }

    Ok(())
}

#[derive(Debug, Clone, FromRow)]
pub struct DBContent {
    pub content: String,
}

const QUERY_NOTES_CONTEN: &str =
    formatcp!("select {CONTENT} from {TABLE} where {IDU}=$1 and {IDN}=$2;");

pub async fn db_notes_content(pool: &PgPool, idu: i32, idn: i32) -> anyhow::Result<Option<String>> {
    let result = sqlx::query_as::<_, DBContent>(QUERY_NOTES_CONTEN)
        .bind(idu)
        .bind(idn)
        .fetch_optional(pool)
        .await
        .context("db_notes_content")?
        .map(|row| row.content.clone());
    Ok(result)
}

const QUERY_NOTES_IDP: &str =
    formatcp!("select {IDN}, {IDP}, {POSITION} from {TABLE} where {IDU}=$1 and {IDN}=$2;");

async fn db_notes_idp(pool: &PgPool, idu: i32, idn: i32) -> anyhow::Result<i32> {
    let result = sqlx::query_as::<_, DBNotesMini>(QUERY_NOTES_IDP)
        .bind(idu)
        .bind(idn)
        .fetch_optional(pool)
        .await
        .context("db_notes_idp")?;

    Ok(result.unwrap_or_default().idp)
}

const QUERY_NOTES_POSITION_PREV: &str = formatcp!(
    "select {IDN}, {IDP}, {POSITION} from {TABLE} where {IDU}=$1 and {IDP}=$2 order by {POSITION}"
);

async fn db_notes_position_prev(
    pool: &PgPool,
    idu: i32,
    idp: i32,
) -> anyhow::Result<Vec<DBNotesMini>> {
    sqlx::query_as::<_, DBNotesMini>(QUERY_NOTES_POSITION_PREV)
        .bind(idu)
        .bind(idp)
        .fetch_all(pool)
        .await
        .context("db_notes_position_prev")
}

const QUERY_UPDATE_POSITION: &str = formatcp!("update {TABLE} set {POSITION}=$1 where {IDN}=$2");

async fn db_notes_test_position(
    pool: &PgPool,
    conn: ConnectionManager,
    idu: i32,
    prev: Vec<DBNotesMini>,
) -> anyhow::Result<()> {
    let context = "db_notes_test_position";
    for (ind, item) in prev.iter().enumerate() {
        let position = (ind + 1) as i32;
        if item.position != position {
            let idn = item.idn;
            let _ = sqlx::query(QUERY_UPDATE_POSITION)
                .bind(position)
                .bind(idn)
                .execute(pool)
                .await
                .context(context)?;
            send_by_idu(
                conn.clone(),
                idu,
                ServerEvent::NoteUpdated(SSENote::Position(idn, position)),
            )
            .await
            .context(context)?;
        }
    }

    Ok(())
}

#[derive(Debug, Clone, FromRow)]
pub struct DBEmail {
    pub email: String,
}

const QUERY_TRUSTED_DOMAIN: &str = formatcp!("select {EMAIL} from {TABLE} where {EMAIL} <> '';");

pub async fn db_trusted_domains(pool: &PgPool) -> anyhow::Result<HashSet<String>> {
    let rows = sqlx::query_as::<_, DBEmail>(QUERY_TRUSTED_DOMAIN)
        .fetch_all(pool)
        .await
        .context("db_notes_position_prev")?;
    Ok(rows
        .iter()
        .filter_map(|row| email_host(&row.email))
        .collect::<HashSet<_>>())
}

fn email_host(src: &str) -> Option<String> {
    src.split('@')
        .map(|v| v.to_lowercase())
        .collect::<Vec<_>>()
        .get(1)
        .map(|v| v.to_string())
}
