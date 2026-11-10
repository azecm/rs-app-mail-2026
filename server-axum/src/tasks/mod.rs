mod init;
mod main;
mod receive;
mod store;

use init::{run_tasks, task_init};
pub use main::task_start;
use receive::mail_watcher;
