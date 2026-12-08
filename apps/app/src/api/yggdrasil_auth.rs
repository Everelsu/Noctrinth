use crate::api::Result;
use theseus::yggdrasil_auth::{
    self, Account, LoginResult, ProfileTextures, Server,
};
use uuid::Uuid;

pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("noctrinth-yggdrasil-auth")
        .invoke_handler(tauri::generate_handler![
            inspect_server,
            login,
            select_profile,
            cancel_login,
            users,
            profile_textures,
            upload_skin,
            reset_skin,
            set_default_user,
            remove,
        ])
        .build()
}

#[tauri::command]
async fn inspect_server(address: &str) -> Result<Server> {
    Ok(yggdrasil_auth::inspect(address).await?)
}

#[tauri::command]
async fn login(
    api_root: &str,
    username: &str,
    password: &str,
) -> Result<LoginResult> {
    Ok(yggdrasil_auth::login(api_root, username, password).await?)
}

#[tauri::command]
async fn select_profile(request_id: Uuid, profile_id: Uuid) -> Result<Account> {
    Ok(yggdrasil_auth::select_profile(request_id, profile_id).await?)
}

#[tauri::command]
async fn cancel_login(request_id: Uuid) {
    yggdrasil_auth::cancel_login(request_id).await;
}

#[tauri::command]
async fn users() -> Result<Vec<Account>> {
    Ok(yggdrasil_auth::users().await?)
}

#[tauri::command]
async fn profile_textures(account_id: Uuid) -> Result<ProfileTextures> {
    Ok(yggdrasil_auth::profile_textures(account_id).await?)
}

#[tauri::command]
async fn upload_skin(
    account_id: Uuid,
    texture_png: Vec<u8>,
    slim: bool,
) -> Result<ProfileTextures> {
    Ok(yggdrasil_auth::upload_skin(account_id, texture_png, slim).await?)
}

#[tauri::command]
async fn reset_skin(account_id: Uuid) -> Result<ProfileTextures> {
    Ok(yggdrasil_auth::reset_skin(account_id).await?)
}

#[tauri::command]
async fn set_default_user(account_id: Uuid) -> Result<()> {
    Ok(yggdrasil_auth::set_default_user(account_id).await?)
}

#[tauri::command]
async fn remove(account_id: Uuid) -> Result<()> {
    Ok(yggdrasil_auth::remove(account_id).await?)
}
