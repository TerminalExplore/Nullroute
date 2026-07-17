use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use grammers_client::client::{LoginToken, PasswordToken};
use grammers_client::{Client, SenderPool, SignInError};
use grammers_session::storages::SqliteSession;
use tokio::task::JoinHandle;

/// A one-shot handoff slot: written once by an async `Task`'s future, read
/// once (via `.take()`) by a later message handler. Used for `LoginToken`/
/// `PasswordToken`, which grammers doesn't make `Clone` — iced's `Message`
/// type must be `Clone` (button widgets require it), so these can't travel
/// through a `Message` payload directly; instead both the future and
/// `TelegramState` hold a clone of the same `Arc<Mutex<..>>` cell.
pub type Slot<T> = Arc<Mutex<Option<T>>>;

/// Everything needed to keep a logged-in (or logging-in) Telegram session
/// alive across the GUI's own message loop. Plain fields (not the earlier
/// `tokio::sync::Mutex`-wrapped ones from the Tauri version) since only
/// `App::update` ever touches this now — iced gives it exclusive `&mut self`
/// access on a single logic thread, so there's no concurrent-access concern
/// left to guard against.
#[derive(Default)]
pub struct TelegramState {
    pub client: Option<Client>,
    pub runner: Option<Arc<JoinHandle<()>>>,
    pub login_token_slot: Option<Slot<LoginToken>>,
    pub password_token_slot: Option<Slot<PasswordToken>>,
}

pub enum SignInOutcome {
    LoggedIn,
    NeedPassword(PasswordToken),
}

fn session_path() -> PathBuf {
    crate::paths::resolve_path("telegram.session")
}

pub fn session_file_exists() -> bool {
    session_path().exists()
}

/// Opens (or creates) the on-disk session and spins up the sender pool's
/// background I/O task. Takes no `TelegramState` — the caller (a GUI
/// `Task::perform` closure) owns the connecting step and folds the result
/// back into state synchronously afterward.
pub async fn connect(api_id: i32) -> anyhow::Result<(Client, JoinHandle<()>)> {
    let session = Arc::new(
        SqliteSession::open(session_path())
            .await
            .map_err(|e| anyhow::anyhow!("opening telegram session: {e}"))?,
    );
    let pool = SenderPool::new(session, api_id);
    let client = Client::new(pool.handle);
    let handle = tokio::spawn(pool.runner.run());
    Ok((client, handle))
}

pub async fn request_code(client: Client, phone: String, api_hash: String) -> anyhow::Result<LoginToken> {
    client.request_login_code(&phone, &api_hash).await.map_err(|e| anyhow::anyhow!(e.to_string()))
}

pub async fn sign_in(client: Client, token: LoginToken, code: String) -> anyhow::Result<SignInOutcome> {
    match client.sign_in(&token, &code).await {
        Ok(_user) => Ok(SignInOutcome::LoggedIn),
        Err(SignInError::PasswordRequired(password_token)) => Ok(SignInOutcome::NeedPassword(password_token)),
        Err(e) => Err(anyhow::anyhow!(e.to_string())),
    }
}

pub async fn check_password(client: Client, token: PasswordToken, password: String) -> anyhow::Result<()> {
    client.check_password(token, password).await.map_err(|e| anyhow::anyhow!(e.to_string()))?;
    Ok(())
}

pub async fn logout(client: Option<Client>, runner: Option<Arc<JoinHandle<()>>>) -> anyhow::Result<()> {
    if let Some(client) = client {
        let _ = client.sign_out().await;
    }
    if let Some(handle) = runner {
        handle.abort();
    }
    let path = session_path();
    if path.exists() {
        std::fs::remove_file(&path)?;
    }
    Ok(())
}
