use crate::{
    db::{
        t_boxes::{db_message, db_message_source},
        t_user::db_user_by_idu,
    },
    paths::{
        attach_temp_file, file_remove, file_write, path_to_attachment, path_to_attachment_k_id,
        path_to_source,
    },
    state::AppState,
};
use shared::{DataFileItem, DataFileParam, DataFileResults, DataFileType, DataResults, FileUpload};

pub async fn data_files(
    state: AppState,
    idu: i32,
    data: DataFileParam,
) -> anyhow::Result<DataResults> {
    match data {
        DataFileParam::Upload(list) => file_upload(idu, list).await,
        DataFileParam::Remove(temp_file) => file_remove_(idu, temp_file).await,
        DataFileParam::Download(file_key, file_name) => {
            file_download_init(state, idu, file_key, file_name).await
        }
        DataFileParam::Letter(idb) => file_letter(state, idu, idb).await,
        DataFileParam::Forward(idb) => file_forward(state, idu, idb).await,
    }
}

async fn file_download_init(
    state: AppState,
    idu: i32,
    file_key: String,
    file_name: String,
) -> anyhow::Result<DataResults> {
    let user = db_user_by_idu(&state.db, idu).await?;
    let path_to_file = path_to_attachment(&user.email, &file_key);
    download_file(&path_to_file, &file_name, "Файл не найден").await
}

async fn file_remove_(idu: i32, temp_file: String) -> anyhow::Result<DataResults> {
    match file_remove(&attach_temp_file(idu, &temp_file)).await {
        Ok(_) => Ok(DataResults::Files(DataFileResults::Remove(temp_file))),
        Err(e) => {
            tracing::error!("file_remove_ {e:?}");
            Ok(DataResults::Error("Ошибка при удалении файла".to_string()))
        }
    }
}

async fn file_upload(idu: i32, list: FileUpload) -> anyhow::Result<DataResults> {
    let mut results: Vec<DataFileItem> = Vec::new();
    for (file_name, file_data) in list {
        push_uploaded(idu, file_name, file_data, &mut results).await;
    }
    Ok(DataResults::Files(DataFileResults::Uploaded(results)))
}

async fn push_uploaded(
    idu: i32,
    file_name: String,
    file_data: Vec<u8>,
    results: &mut Vec<DataFileItem>,
) {
    let size = file_data.len() as u64;
    let temp_name = uuid::Uuid::new_v4().to_string();
    let temp_file = attach_temp_file(idu, &temp_name);
    if file_write(&temp_file, file_data).await {
        results.push(DataFileItem {
            type_: DataFileType::Temp(temp_name),
            file_name,
            size,
        });
    }
}

async fn file_letter(state: AppState, idu: i32, idb: i64) -> anyhow::Result<DataResults> {
    let user = db_user_by_idu(&state.db, idu).await?;
    if let Some(file_name) = db_message_source(&state.db, idu, idb).await? {
        let path_to_file = path_to_source(&user.email, &file_name.source_file);
        download_file(
            &path_to_file,
            &file_name.source_file,
            "Ошибка[1] при поиске оригинала",
        )
        .await
    } else {
        Ok(DataResults::Error(
            "Ошибка[2] при поиске оригинала".to_string(),
        ))
    }
}

async fn download_file(
    path_to_file: &str,
    file_name: &str,
    error: &str,
) -> anyhow::Result<DataResults> {
    if tokio::fs::metadata(path_to_file).await.is_ok()
        && let Some(data) = tokio::fs::read(path_to_file).await.ok()
    {
        Ok(DataResults::Files(DataFileResults::Download((
            file_name.to_string(),
            data,
        ))))
    } else {
        Ok(DataResults::Error(error.to_string()))
    }
}

async fn file_forward(state: AppState, idu: i32, idb: i64) -> anyhow::Result<DataResults> {
    if let Some(data) = db_message(&state.db, idu, idb).await? {
        let mut results: Vec<DataFileItem> = Vec::new();
        if let Some(attach) = data.attachments.clone() {
            let user = db_user_by_idu(&state.db, idu).await?;
            for item in attach.0.list.iter() {
                let path_to_file = path_to_attachment_k_id(&user.email, &attach.0.key, item.id);
                if let Ok(file_data) = tokio::fs::read(path_to_file).await {
                    push_uploaded(idu, item.file_name.clone(), file_data, &mut results).await;
                }
            }
        }
        Ok(DataResults::Files(DataFileResults::Uploaded(results)))
    } else {
        Ok(DataResults::Skip)
    }
}
