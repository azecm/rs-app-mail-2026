use crate::utils::is_docker;

use super::{mail_watcher, run_tasks, task_init};
use redis::aio::ConnectionManager;
use sqlx::PgPool;

pub fn task_start(pool: PgPool, redis: ConnectionManager) {
    if !is_docker() {
        tokio::task::spawn(async move {
            task_init(&pool).await;
            mail_watcher(&pool, redis.clone()).await;
        });
    }

    tokio::task::spawn(async {
        run_tasks().await;
    });
}
