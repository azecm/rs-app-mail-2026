use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, Generate, Key, KeyInit},
};
use anyhow::{Result, anyhow};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use x25519_dalek::{EphemeralSecret, PublicKey, StaticSecret};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct EncryptedRequest {
    pub client_public: [u8; 32],
    pub nonce: [u8; 12],
    pub ciphertext: Vec<u8>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct EncryptedResponse {
    pub nonce: [u8; 12],
    pub ciphertext: Vec<u8>,
}

/// Деривация ключа AES-256 через HKDF-SHA256
fn derive_cipher(shared_secret: &[u8; 32]) -> Result<Aes256Gcm> {
    let hk = Hkdf::<Sha256>::new(None, shared_secret);
    let mut key_bytes = [0u8; 32];

    hk.expand(b"rust-wasm-rest-v1", &mut key_bytes)
        .map_err(|e| anyhow!("Ошибка деривации ключа HKDF: {e}"))?;

    let key: Key<Aes256Gcm> = key_bytes.into();
    Ok(Aes256Gcm::new(&key))
}

/// ФРОНТЕНД (WASM): Шифрует исходящий REST-запрос
pub fn encrypt_request(
    server_public_bytes: [u8; 32],
    plaintext: &[u8],
) -> Result<(EncryptedRequest, Aes256Gcm)> {
    let client_secret = EphemeralSecret::random();
    let client_public = PublicKey::from(&client_secret).to_bytes();

    let server_public = PublicKey::from(server_public_bytes);
    let shared_secret = client_secret.diffie_hellman(&server_public);
    let cipher = derive_cipher(shared_secret.as_bytes())?;

    let nonce = Nonce::generate();
    let ciphertext = cipher
        .encrypt(&nonce, plaintext)
        .map_err(|e| anyhow!("Ошибка шифрования запроса AES-GCM: {e}"))?;

    let req = EncryptedRequest {
        client_public,
        nonce: nonce.into(),
        ciphertext,
    };

    Ok((req, cipher))
}

/// ФРОНТЕНД (WASM): Расшифровывает входящий ответ от сервера
pub fn decrypt_response(cipher: &Aes256Gcm, res: EncryptedResponse) -> Result<Vec<u8>> {
    let nonce: Nonce<_> = res.nonce.into();

    cipher
        .decrypt(&nonce, res.ciphertext.as_ref())
        .map_err(|e| anyhow!("Ошибка расшифровки ответа сервера: {e}"))
}

/// БЭКЕНД: Расшифровывает запрос, выполняет обработчик и шифрует ответ
pub fn handle_encrypted_on_server<F>(
    server_secret: &StaticSecret,
    req: EncryptedRequest,
    handler: F,
) -> Result<EncryptedResponse>
where
    F: FnOnce(&[u8]) -> Result<Vec<u8>>,
{
    let client_public = PublicKey::from(req.client_public);
    let shared_secret = server_secret.diffie_hellman(&client_public);
    let cipher = derive_cipher(shared_secret.as_bytes())?;

    let req_nonce: Nonce<_> = req.nonce.into();
    let plaintext = cipher
        .decrypt(&req_nonce, req.ciphertext.as_ref())
        .map_err(|e| anyhow!("Не удалось расшифровать запрос клиента: {e}"))?;

    // Бизнес-логика тоже возвращает anyhow::Result<Vec<u8>>
    let response_plain = handler(&plaintext)?;

    let res_nonce = Nonce::generate();
    let res_ciphertext = cipher
        .encrypt(&res_nonce, response_plain.as_ref())
        .map_err(|e| anyhow!("Ошибка шифрования ответа сервера: {e}"))?;

    Ok(EncryptedResponse {
        nonce: res_nonce.into(),
        ciphertext: res_ciphertext,
    })
}

// Фронт дергает POST /api/handshake, отправляя свой client_public