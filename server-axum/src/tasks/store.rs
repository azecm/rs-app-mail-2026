use std::{
    collections::{HashMap, HashSet},
    sync::{LazyLock, Mutex},
};

pub static USER_BY_EMAIL: LazyLock<Mutex<HashMap<String, i32>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub static TRUSTED_DOMAINS: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));
