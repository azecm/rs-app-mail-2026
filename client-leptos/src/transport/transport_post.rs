use shared::{DataParams, DataResults, TEST_KEY, URL_TRANSPORT, decrypt_data, encrypt_data};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Request, RequestInit, RequestMode, Response, js_sys::Uint8Array};

pub async fn transport_post(data: DataParams, session_id: Option<String>) -> DataResults {
    let hardware: [u8; 32] = device_data();

    match encrypt_data(&data, hardware, session_id, &TEST_KEY) {
        Ok(data) => match fetch_post(data).await {
            Ok(bytes) => match decrypt_data::<DataResults>(&bytes, &TEST_KEY) {
                Ok((results, _params)) => results,
                Err(err) => {
                    let error = format!("send_data::decrypt {err}");
                    log::error!("{error}");
                    DataResults::Error(error)
                }
            },
            Err(err) => {
                let error = format!("send_data::post {:?}", err);
                log::error!("{error}");
                DataResults::Error(error)
            }
        },
        Err(err) => {
            let error = format!("send_data::encrypt {err}");
            log::error!("{error}");
            DataResults::Error(error)
        }
    }
}

async fn fetch_post(bytes: Vec<u8>) -> Result<Vec<u8>, JsValue> {
    let opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);

    let js_array = Uint8Array::new_with_length(bytes.len() as u32);
    js_array.copy_from(&bytes);

    opts.set_body(&JsValue::from(js_array));

    let request = Request::new_with_str_and_init(URL_TRANSPORT, &opts)?;
    request
        .headers()
        .set("Content-Type", "application/octet-stream")?;

    let window = web_sys::window().expect("transport_post::window");
    let resp_value = JsFuture::from(window.fetch_with_request(&request)).await?;
    let response: Response = resp_value.dyn_into()?;

    let array_buffer = JsFuture::from(response.array_buffer()?).await?;
    let uint8_array = Uint8Array::new(&array_buffer);
    let mut bytes = vec![0; uint8_array.length() as usize];
    uint8_array.copy_to(&mut bytes);

    Ok(bytes)
}

fn device_data() -> [u8; 32] {
    use std::cmp;
    let mut data_dig: Vec<usize> = Vec::new();
    let mut data_str: Vec<String> = Vec::new();
    if let Some(w) = crate::dom::get_window() {
        data_dig.push(w.device_pixel_ratio() as usize);
        if let Ok(screen) = w.screen() {
            let width = screen.width().unwrap_or_default() as usize;
            let height = screen.height().unwrap_or_default() as usize;
            data_dig.push(cmp::max(width, height));
            data_dig.push(cmp::min(width, height));
            data_dig.push(screen.pixel_depth().unwrap_or_default() as usize);
            data_dig.push(screen.color_depth().unwrap_or_default() as usize);
        }
        let navigator = w.navigator();
        data_dig.push(navigator.hardware_concurrency() as usize);
        data_dig.push(navigator.max_touch_points() as usize);
        data_str.push(navigator.app_code_name().unwrap_or_default());
        data_str.push(navigator.app_name());
        data_str.push(navigator.app_version().unwrap_or_default());
        data_str.push(navigator.language().unwrap_or_default());
        data_str.push(navigator.platform().unwrap_or_default());
        data_str.push(navigator.product());
        //data_str.push(navigator.user_agent().unwrap_or_default());
    }
    let mut hash = hmac_sha256::HMAC::new([]);
    hash.update(data_to_bytes(&data_dig));
    hash.update(data_to_bytes(&data_str));
    hash.finalize()
}

fn data_to_bytes<T>(data: &T) -> Vec<u8>
where
    T: bitcode::Encode,
{
    bitcode::encode(data)
}
