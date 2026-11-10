use anyhow::Context;
use const_format::formatcp;
use sqlx::{PgPool, prelude::FromRow};

const IDU: &str = "idu";
const NAME: &str = "name";
const PASSWORD: &str = "password";
const EMAIL: &str = "email";
const SIGNATURE: &str = "signature";
const TABLE: &str = "emails.users";

#[derive(Debug, Clone, Default, FromRow)]
pub struct DBUserById {
    pub name: String,
    pub email: String,
    pub signature: String,
}

const QUERY_USER_BY_IDU: &str =
    formatcp!("select {NAME},{EMAIL},{SIGNATURE} from {TABLE} where {IDU}=$1;");

pub async fn db_user_by_idu(pool: &PgPool, idu: i32) -> anyhow::Result<DBUserById> {
    sqlx::query_as::<_, DBUserById>(QUERY_USER_BY_IDU)
        .bind(idu)
        .fetch_one(pool)
        .await
        .context("db_user_by_idu")
}

#[derive(Debug, Clone, Default, FromRow)]
pub struct DBUserRow {
    pub idu: i32,
    pub email: String,
}

const QUERY_ALL_USERS: &str = formatcp!("select {IDU},{EMAIL}, from {TABLE};");

pub async fn db_all_users(pool: &PgPool) -> anyhow::Result<Vec<DBUserRow>> {
    sqlx::query_as::<_, DBUserRow>(QUERY_ALL_USERS)
        .fetch_all(pool)
        .await
        .context("db_all_users")
}

#[derive(Debug, Clone, Default, FromRow)]
pub struct DBUserLogin {
    pub idu: i32,
}

const QUERY_USER_LOGIN: &str =
    formatcp!("select {IDU} from {TABLE} where {EMAIL}=$1 and {NAME}=$2 and {PASSWORD}=$3;");

pub async fn db_user_login(
    pool: &PgPool,
    mail_box: &str,
    user_name: &str,
    user_pass: &str,
) -> anyhow::Result<Option<DBUserLogin>> {
    sqlx::query_as::<_, DBUserLogin>(QUERY_USER_LOGIN)
        .bind(mail_box)
        .bind(user_name)
        .bind(user_pass)
        .fetch_optional(pool)
        .await
        .context("db_user_login")
}
