use anyhow::Context;
use bytes::Bytes;
use shared::{DataEBox, DataResults, TEST_KEY, encrypt_data};

pub fn data_to_bytes(data: &DataResults) -> anyhow::Result<Bytes> {
    encrypt_data(data, [0; 32], None, &TEST_KEY)
        .map(Bytes::from)
        .context("data_to_bytes")
}

pub fn ebox_box(ebox: DataEBox) -> i32 {
    match ebox {
        DataEBox::Incoming => 0,
        DataEBox::Saved => 1,
        DataEBox::Sent => 2,
        DataEBox::Deleted => 3,
    }
}

pub fn is_docker() -> bool {
    std::env::var("DOCKER_ENV")
        .map(|v| v == "true" || v == "1")
        .unwrap_or(false)
        || std::path::Path::new("/.dockerenv").exists()
}
