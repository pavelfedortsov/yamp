//! Background worker: owns the async Yandex Music client and never blocks Rune's UI thread.
//!
//! Unofficial API used: [`yamu`](https://github.com/okhsunrog/yamu), an async Rust client for
//! `api.music.yandex.net` with OAuth Device Flow and signed `get-file-info` downloads.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use aes::{Aes128, Aes192, Aes256};
use ctr::{
    Ctr128BE,
    cipher::{KeyIvInit, StreamCipher},
};
use directories::ProjectDirs;
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};
use yamu::auth::DeviceAuth;
use yamu::credentials::{CredentialStore, Credentials, DEFAULT_PROFILE, RefreshPolicy};
use yamu::models::{
    AudioCodec, DownloadOptions, DownloadQuality, Id, StationId, StationTracks,
};
use yamu::{Client, SearchOptions, SearchType};

use crate::model::{AccountInfo, TrackItem};
use rune::Waker;

const LIKED_LIMIT: usize = 150;
const COVER_LIMIT: usize = 48;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub enum Command {
    Init,
    Search { seq: u64, query: String },
    FetchVibe { seq: u64, kind: String, tag: String, queue: Option<String>, append: bool },
    StartLogin { login_id: u64 },
    CancelLogin,
    FetchLiked { seq: u64 },
    FetchAudio { seq: u64, track: TrackItem },
    FetchCover { url: String },
    Logout,
}

#[derive(Debug)]
pub struct AudioReady {
    pub path: PathBuf,
    pub preview: bool,
    pub quality: String,
    pub codec: String,
    pub bitrate: u32,
}

/// One Rotor station portion. `first_track_id` is the first sequence track — Rotor's `queue`
/// parameter for requesting the next portion (the `batchId` is only used for playback feedback
/// and cannot be used for continuation).
#[derive(Debug)]
pub struct VibeBatch {
    pub first_track_id: Option<String>,
    pub tracks: Vec<TrackItem>,
}

#[derive(Debug)]
pub enum Event {
    Session { account: Option<AccountInfo>, error: Option<String> },
    SearchDone { seq: u64, query: String, result: Result<Vec<TrackItem>, String> },
    VibeDone {
        seq: u64,
        append: bool,
        kind: String,
        tag: String,
        result: Result<VibeBatch, String>,
    },
    LoginCode { login_id: u64, code: String, url: String, expires_in: u64 },
    LoginDone { login_id: u64, result: Result<AccountInfo, String> },
    LikedDone { seq: u64, result: Result<Vec<TrackItem>, String> },
    AudioDone { seq: u64, track_id: String, result: Result<AudioReady, String> },
    CoverDone { url: String, width: u32, height: u32, rgba: Vec<u8> },
}

pub type EventReceiver = mpsc::Receiver<Event>;

#[derive(Clone)]
struct Sink {
    tx: mpsc::Sender<Event>,
    waker: Waker,
}

impl Sink {
    fn send(&self, event: Event) {
        let _ = self.tx.send(event);
        (self.waker)();
    }
}

struct SessionInner {
    client: Client,
    uid: Option<String>,
    epoch: u64,
}

#[derive(Clone)]
struct SharedSession {
    inner: Arc<Mutex<SessionInner>>,
    /// Serialises "check epoch → write credential file → install client" against
    /// Logout / CancelLogin / a newer StartLogin, so a cancelled OAuth flow can never
    /// leave credentials on disk or revive a signed-out session.
    commit: Arc<AsyncMutex<()>>,
}

impl SharedSession {
    fn anonymous() -> Self {
        let client = Client::builder()
            .language("ru")
            .build()
            .expect("the default Yandex Music client configuration is valid");
        Self {
            inner: Arc::new(Mutex::new(SessionInner { client, uid: None, epoch: 0 })),
            commit: Arc::new(AsyncMutex::new(())),
        }
    }

    fn snapshot(&self) -> (Client, Option<String>, u64) {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        (g.client.clone(), g.uid.clone(), g.epoch)
    }

    fn epoch(&self) -> u64 {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).epoch
    }

    fn epoch_matches(&self, epoch: u64) -> bool {
        self.epoch() == epoch
    }

    async fn commit_guard(&self) -> OwnedMutexGuard<()> {
        self.commit.clone().lock_owned().await
    }

    fn begin_epoch(&self) -> u64 {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.epoch = g.epoch.wrapping_add(1);
        g.epoch
    }

    /// Installs a signed-in client unless another sign-in started after `epoch` was issued.
    fn set_if_epoch(&self, client: Client, info: &AccountInfo, epoch: u64) -> bool {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if g.epoch != epoch {
            return false;
        }
        g.client = client;
        g.uid = Some(info.uid.clone());
        true
    }

    fn clear_if_epoch(&self, epoch: u64) -> bool {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if g.epoch != epoch {
            return false;
        }
        let client = Client::builder()
            .language("ru")
            .build()
            .expect("the default Yandex Music client configuration is valid");
        g.client = client;
        g.uid = None;
        true
    }
}

/// Starts the worker thread and returns the command channel + event receiver.
pub fn spawn(waker: Waker) -> (UnboundedSender<Command>, EventReceiver) {
    let (cmd_tx, mut cmd_rx) = unbounded_channel::<Command>();
    let (evt_tx, evt_rx) = mpsc::channel::<Event>();
    let sink = Sink { tx: evt_tx, waker };

    let spawned = std::thread::Builder::new()
        .name("yamp-worker".to_owned())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(error) => {
                    sink.send(Event::Session {
                        account: None,
                        error: Some(format!("could not start async runtime: {error}")),
                    });
                    return;
                }
            };

            runtime.block_on(async move {
                let session = SharedSession::anonymous();
                let http = reqwest::Client::builder()
                    .user_agent(concat!("yamp/", env!("CARGO_PKG_VERSION")))
                    .timeout(Duration::from_secs(20))
                    .build()
                    .unwrap_or_else(|_| reqwest::Client::new());

                while let Some(command) = cmd_rx.recv().await {
                    match command {
                        Command::Init => {
                            tokio::spawn(init_task(session.clone(), sink.clone()));
                        }
                        Command::Logout => {
                            let guard = session.commit_guard().await;
                            let epoch = session.begin_epoch();
                            delete_profile().await;
                            session.clear_if_epoch(epoch);
                            drop(guard);
                            sink.send(Event::Session { account: None, error: None });
                        }
                        Command::CancelLogin => {
                            let guard = session.commit_guard().await;
                            let epoch = session.begin_epoch();
                            // A concurrent login task may have committed just before we got the
                            // lock; remove whatever is on disk so Cancel really cancels.
                            delete_profile().await;
                            session.clear_if_epoch(epoch);
                            drop(guard);
                            sink.send(Event::Session { account: None, error: None });
                        }
                        Command::Search { seq, query } => {
                            let (client, _, _) = session.snapshot();
                            let sink = sink.clone();
                            tokio::spawn(async move {
                                let result = search_tracks(&client, &query).await;
                                sink.send(Event::SearchDone { seq, query, result });
                            });
                        }
                        Command::FetchVibe { seq, kind, tag, queue, append } => {
                            let (client, uid, _) = session.snapshot();
                            let sink = sink.clone();
                            tokio::spawn(async move {
                                let result = match uid {
                                    Some(_) => fetch_vibe(&client, &kind, &tag, queue).await,
                                    None => Err("Войдите в Яндекс Музыку, чтобы включить My Vibe".to_owned()),
                                };
                                sink.send(Event::VibeDone { seq, append, kind, tag, result });
                            });
                        }
                        Command::StartLogin { login_id } => {
                            let guard = session.commit_guard().await;
                            let epoch = session.begin_epoch();
                            drop(guard);
                            tokio::spawn(login_task(session.clone(), sink.clone(), login_id, epoch));
                        }
                        Command::FetchLiked { seq } => {
                            let (client, uid, _) = session.snapshot();
                            let sink = sink.clone();
                            // yamu 0.1.2's `Client::tracks` future is `!Send` (a form-urlencoded
                            // serializer lives across an await), so run this read on a blocking
                            // thread with its own current-thread runtime instead of `tokio::spawn`.
                            tokio::task::spawn_blocking(move || {
                                let result = match uid {
                                    Some(uid) => match tokio::runtime::Builder::new_current_thread()
                                        .enable_all()
                                        .build()
                                    {
                                        Ok(rt) => rt.block_on(liked_tracks(&client, &uid)),
                                        Err(error) => Err(format!(
                                            "Could not start library runtime: {error}"
                                        )),
                                    },
                                    None => Err("Sign in to load Liked tracks".to_owned()),
                                };
                                sink.send(Event::LikedDone { seq, result });
                            });
                        }
                        Command::FetchAudio { seq, track } => {
                            let (client, uid, _) = session.snapshot();
                            let sink = sink.clone();
                            tokio::spawn(async move {
                                let track_id = track.id.clone();
                                let result = fetch_audio(client, uid, &track).await;
                                sink.send(Event::AudioDone { seq, track_id, result });
                            });
                        }
                        Command::FetchCover { url } => {
                            let http = http.clone();
                            let sink = sink.clone();
                            tokio::spawn(async move {
                                if let Some((width, height, rgba)) = fetch_cover(&http, &url).await {
                                    sink.send(Event::CoverDone { url, width, height, rgba });
                                }
                            });
                        }
                    }
                }
            });
        });

    if let Err(error) = spawned {
        eprintln!("yamp: failed to spawn worker thread: {error}");
    }

    (cmd_tx, evt_rx)
}

// ─────────────────────────────────────────────────────────────────────────────
// Session / OAuth Device Flow
// ─────────────────────────────────────────────────────────────────────────────

async fn delete_profile() {
    let _ = tokio::task::spawn_blocking(|| {
        if let Ok(store) = CredentialStore::open_default() {
            let _ = store.delete(DEFAULT_PROFILE);
        }
    })
    .await;
}

async fn init_task(session: SharedSession, sink: Sink) {
    // Hold the commit lock while restoring the profile: yamu may refresh and rewrite the token
    // pair here, and that must not race with Logout / CancelLogin / a fresh StartLogin.
    let guard = session.commit_guard().await;
    let epoch = session.epoch();
    let has_env = std::env::var("YANDEX_MUSIC_TOKEN")
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false);

    let store = match CredentialStore::open_default() {
        Ok(store) => store,
        Err(error) => {
            sink.send(Event::Session {
                account: None,
                error: has_env.then(|| format!("credential store unavailable: {error}")),
            });
            return;
        }
    };
    let auth = match DeviceAuth::new() {
        Ok(auth) => auth,
        Err(error) => {
            sink.send(Event::Session { account: None, error: Some(error.to_string()) });
            return;
        }
    };

    let resolved = store.resolve(DEFAULT_PROFILE, &auth, RefreshPolicy::default()).await;
    let credentials = match resolved {
        Ok(resolved) => resolved.credentials,
        Err(error) => {
            let has_profile = store.exists(DEFAULT_PROFILE).unwrap_or(false);
            let message = if has_profile || has_env {
                Some(format!("Could not restore session: {}", short_error(&error)))
            } else {
                None
            };
            sink.send(Event::Session { account: None, error: message });
            return;
        }
    };

    match sign_in_with_token(credentials.access_token()).await {
        Ok((client, info)) => {
            if session.epoch_matches(epoch) && session.set_if_epoch(client, &info, epoch) {
                sink.send(Event::Session { account: Some(info), error: None });
            }
        }
        Err(error) => {
            sink.send(Event::Session {
                account: None,
                error: Some(format!("Saved session was rejected — sign in again ({})", short_error(&error))),
            });
        }
    }
    drop(guard);
}

/// Validates an access token against `account/status` and builds a client for it.
async fn sign_in_with_token(token: &str) -> Result<(Client, AccountInfo), String> {
    let client = Client::new(token.to_owned()).map_err(|e| short_error(&e))?;
    let status = client.account_status().await.map_err(|e| short_error(&e))?;
    let account = status.account.unwrap_or_default();
    let uid = account
        .uid
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_default();
    if uid.is_empty() {
        return Err("account response contained no uid".to_owned());
    }
    let name = account
        .display_name
        .or(account.full_name)
        .or(account.login)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Yandex user".to_owned());
    Ok((client, AccountInfo { name, uid }))
}

async fn login_task(session: SharedSession, sink: Sink, login_id: u64, epoch: u64) {
    let auth = match DeviceAuth::new() {
        Ok(auth) => auth,
        Err(error) => {
            sink.send(Event::LoginDone {
                login_id,
                result: Err(format!("Could not start sign-in: {}", short_error(&error))),
            });
            return;
        }
    };

    let code_sink = sink.clone();
    let token = auth
        .authorize(move |code| {
            code_sink.send(Event::LoginCode {
                login_id,
                code: code.user_code.clone(),
                url: code.verification_url.clone(),
                expires_in: code.expires_in,
            });
        })
        .await;

    let token = match token {
        Ok(token) => token,
        Err(error) => {
            let message = match &error {
                yamu::Error::DeviceAuthorizationTimedOut { .. } => {
                    "The sign-in code expired. Press Sign in to get a new one.".to_owned()
                }
                other => format!("Sign-in failed: {}", short_error(other)),
            };
            sink.send(Event::LoginDone { login_id, result: Err(message) });
            return;
        }
    };

    // The user may have cancelled (or signed out) while the browser confirmation was pending;
    // never validate, persist or announce credentials for an abandoned sign-in.
    if !session.epoch_matches(epoch) {
        return;
    }

    let (client, info) = match sign_in_with_token(token.access_token()).await {
        Ok(pair) => pair,
        Err(error) => {
            if session.epoch_matches(epoch) {
                sink.send(Event::LoginDone {
                    login_id,
                    result: Err(format!("Token was issued but validation failed: {error}")),
                });
            }
            return;
        }
    };

    if !session.epoch_matches(epoch) {
        return;
    }

    // Serialise the commit with Logout / CancelLogin / a newer StartLogin: epoch is re-checked
    // under the lock, credentials are written (0600 on Unix), then the client is installed.
    let guard = session.commit_guard().await;
    if !session.epoch_matches(epoch) {
        return;
    }
    let saved = tokio::task::spawn_blocking(move || -> Result<(), String> {
        let store = CredentialStore::open_default().map_err(|e| e.to_string())?;
        let credentials = Credentials::from_oauth_token(&token).map_err(|e| e.to_string())?;
        store.save(DEFAULT_PROFILE, &credentials).map_err(|e| e.to_string())?;
        Ok(())
    })
    .await;

    match saved {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            drop(guard);
            sink.send(Event::LoginDone {
                login_id,
                result: Err(format!("Signed in, but could not save credentials: {error}")),
            });
            return;
        }
        Err(error) => {
            drop(guard);
            sink.send(Event::LoginDone {
                login_id,
                result: Err(format!("Credential save task failed: {error}")),
            });
            return;
        }
    }

    let installed = session.set_if_epoch(client, &info, epoch);
    drop(guard);
    if installed {
        sink.send(Event::LoginDone { login_id, result: Ok(info) });
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Library & search
// ─────────────────────────────────────────────────────────────────────────────

async fn search_tracks(client: &Client, query: &str) -> Result<Vec<TrackItem>, String> {
    let options = SearchOptions { kind: SearchType::Track, ..SearchOptions::default() };
    let result = client
        .search_with_options(query, &options)
        .await
        .map_err(|e| short_error(&e))?;
    let mut tracks: Vec<TrackItem> = result
        .tracks
        .map(|page| page.results)
        .unwrap_or_default()
        .iter()
        .filter(|track| track.available != Some(false))
        .map(TrackItem::from_yamu)
        .collect();
    tracks.truncate(24);
    if tracks.is_empty() {
        return Err(format!("Nothing found for “{query}”"));
    }
    Ok(tracks)
}

/// Requests one portion of a Yandex Rotor station (Моя волна / mood / activity).
/// `queue` is the ID of the first track of the previous portion; Rotor shifts the chain
/// forward from that track (overlapping a few tracks, so callers deduplicate by ID).
async fn fetch_vibe(
    client: &Client,
    kind: &str,
    tag: &str,
    queue: Option<String>,
) -> Result<VibeBatch, String> {
    let station = StationId { kind: kind.to_owned(), tag: tag.to_owned() };
    let result: StationTracks = client
        .station_tracks(&station, queue.as_deref().map(Id::from))
        .await
        .map_err(|e| format!("Rotor station error: {}", short_error(&e)))?;
    let mut first_track_id = None;
    let mut tracks = Vec::new();
    for item in result.sequence {
        let Some(track) = item.track else { continue };
        if first_track_id.is_none() {
            first_track_id = Some(track.id.to_string());
        }
        if track.available == Some(false) {
            continue;
        }
        tracks.push(TrackItem::from_yamu(&track));
    }
    Ok(VibeBatch { first_track_id, tracks })
}

async fn liked_tracks(client: &Client, uid: &str) -> Result<Vec<TrackItem>, String> {
    let list = client
        .liked_tracks(uid, 0)
        .await
        .map_err(|e| format!("Could not load Liked tracks: {}", short_error(&e)))?;
    let Some(list) = list else {
        return Ok(Vec::new());
    };
    let ids: Vec<String> = list.track_ids().take(LIKED_LIMIT).collect();
    let mut tracks = Vec::new();
    for chunk in ids.chunks(50) {
        let page = client
            .tracks(chunk.iter().map(String::as_str))
            .await
            .map_err(|e| format!("Could not load Liked tracks: {}", short_error(&e)))?;
        tracks.extend(page.iter().map(TrackItem::from_yamu));
    }
    Ok(tracks.into_iter().take(LIKED_LIMIT).collect())
}

// ─────────────────────────────────────────────────────────────────────────────
// Audio: get-file-info → short-lived CDN URL → local cache (AES-CTR if needed)
// ─────────────────────────────────────────────────────────────────────────────

fn cache_root() -> PathBuf {
    if let Some(dirs) = ProjectDirs::from("dev", "yamp", "YAMP") {
        return dirs.cache_dir().to_path_buf();
    }
    std::env::temp_dir().join("yamp-cache")
}

fn audio_cache_dir() -> PathBuf {
    cache_root().join("audio")
}

fn safe_component(value: &str) -> String {
    value
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(48)
        .collect()
}

async fn fetch_audio(
    client: Client,
    uid: Option<String>,
    track: &TrackItem,
) -> Result<AudioReady, String> {
    // Request normal quality (AAC/MP3) for fast start and small cached files. The server may
    // downgrade to a smart preview for guests or tracks outside the subscription.
    let options = DownloadOptions {
        quality: DownloadQuality::Normal,
        codecs: vec![
            AudioCodec::AacMp4,
            AudioCodec::HeAacMp4,
            AudioCodec::Aac,
            AudioCodec::HeAac,
            AudioCodec::Mp3,
        ],
    };
    let user_id = uid.clone().unwrap_or_else(|| "0".to_owned());
    let info = client
        .download_info(user_id, track.id.as_str(), &options)
        .await
        .map_err(|e| match e {
            yamu::Error::DownloadUnavailable { message, .. } => message,
            other => short_error(&other),
        })?;
    if info.urls.is_empty() {
        return Err("Yandex Music returned no audio URL for this track".to_owned());
    }

    let quality = info.quality.clone();
    let preview = quality == "smart_preview";
    let codec = info.codec.to_string();
    let bitrate = info.bitrate;
    let extension = info.codec.file_extension();
    let dir = audio_cache_dir();
    let _ = tokio::fs::create_dir_all(&dir).await;

    // The cache key includes the negotiated quality so a preview cached as a guest is not reused
    // after the same track becomes available in full quality (and vice versa).
    let file_name = format!(
        "{}-{}-{}.{}",
        safe_component(&track.id),
        safe_component(&quality),
        safe_component(&codec),
        extension
    );
    let destination = dir.join(&file_name);

    if tokio::fs::metadata(&destination)
        .await
        .map(|m| m.len() > 1024)
        .unwrap_or(false)
    {
        return Ok(AudioReady {
            path: destination,
            preview,
            quality,
            codec,
            bitrate,
        });
    }

    // Unique per request: rapid A → B → A clicks may download the same track concurrently.
    let temp = dir.join(format!(
        ".{}.{}.{}.part",
        file_name,
        std::process::id(),
        TEMP_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = tokio::fs::remove_file(&temp).await;

    let mut last_error = String::from("all CDN sources failed");
    let mut wrote = false;
    for url in &info.urls {
        match stream_to_file(&client, &info, url, &temp).await {
            Ok(true) => {
                wrote = true;
                break;
            }
            Ok(false) => {
                last_error = "server returned an empty audio stream".to_owned();
            }
            Err(error) => last_error = error,
        }
        let _ = tokio::fs::remove_file(&temp).await;
    }
    if !wrote {
        return Err(format!("Could not download audio: {last_error}"));
    }
    tokio::fs::rename(&temp, &destination)
        .await
        .map_err(|e| format!("Could not store cached audio: {e}"))?;

    Ok(AudioReady { path: destination, preview, quality, codec, bitrate })
}

/// Streams one CDN source into `destination`, decrypting AES-CTR-encrypted legacy sources.
/// Returns `Ok(true)` when bytes were written.
async fn stream_to_file(
    client: &Client,
    info: &yamu::models::DownloadInfo,
    url: &url::Url,
    destination: &std::path::Path,
) -> Result<bool, String> {
    let mut response = client
        .open_audio_stream(url)
        .await
        .map_err(|e| short_error(&e))?;
    let mut decryptor = match info.decryption_key.as_deref() {
        Some(key) => Some(Decryptor::new(key)?),
        None => None,
    };
    let mut file = tokio::fs::File::create(destination)
        .await
        .map_err(|e| format!("cache write failed: {e}"))?;
    let mut total = 0usize;
    while let Some(chunk) = response.chunk().await.map_err(|e| short_error(&e))? {
        total += chunk.len();
        if let Some(decryptor) = decryptor.as_mut() {
            let mut plain = chunk.to_vec();
            decryptor.apply(&mut plain);
            file.write_all(&plain).await.map_err(|e| format!("cache write failed: {e}"))?;
        } else {
            file.write_all(&chunk).await.map_err(|e| format!("cache write failed: {e}"))?;
        }
    }
    file.flush().await.map_err(|e| format!("cache write failed: {e}"))?;
    Ok(total > 0)
}

enum Decryptor {
    Aes128(Ctr128BE<Aes128>),
    Aes192(Ctr128BE<Aes192>),
    Aes256(Ctr128BE<Aes256>),
}

impl Decryptor {
    fn new(encoded_key: &str) -> Result<Self, String> {
        let key = hex::decode(encoded_key.trim()).map_err(|_| "invalid audio key".to_owned())?;
        let iv = [0u8; 16];
        match key.len() {
            16 => Ctr128BE::<Aes128>::new_from_slices(&key, &iv)
                .map(Self::Aes128)
                .map_err(|_| "invalid audio key".to_owned()),
            24 => Ctr128BE::<Aes192>::new_from_slices(&key, &iv)
                .map(Self::Aes192)
                .map_err(|_| "invalid audio key".to_owned()),
            32 => Ctr128BE::<Aes256>::new_from_slices(&key, &iv)
                .map(Self::Aes256)
                .map_err(|_| "invalid audio key".to_owned()),
            _ => Err("unsupported audio key length".to_owned()),
        }
    }

    fn apply(&mut self, bytes: &mut [u8]) {
        match self {
            Self::Aes128(cipher) => cipher.apply_keystream(bytes),
            Self::Aes192(cipher) => cipher.apply_keystream(bytes),
            Self::Aes256(cipher) => cipher.apply_keystream(bytes),
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Cover art
// ─────────────────────────────────────────────────────────────────────────────

async fn fetch_cover(http: &reqwest::Client, url: &str) -> Option<(u32, u32, Vec<u8>)> {
    let bytes = http
        .get(url)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .bytes()
        .await
        .ok()?;
    let decoded = tokio::task::spawn_blocking(move || -> Option<(u32, u32, Vec<u8>)> {
        let image = image::load_from_memory(&bytes).ok()?.to_rgba8();
        let image = if image.width() > 256 || image.height() > 256 {
            let resized = image::imageops::resize(&image, 256, 256, image::imageops::FilterType::Triangle);
            resized
        } else {
            image
        };
        Some((image.width(), image.height(), image.into_raw()))
    })
    .await
    .ok()?;
    decoded
}

fn short_error(error: &dyn std::fmt::Display) -> String {
    let text = error.to_string();
    let text = text.strip_prefix("HTTP request failed: ").unwrap_or(&text);
    if text.chars().count() > 140 {
        let mut short: String = text.chars().take(137).collect();
        short.push('…');
        short
    } else {
        text.to_owned()
    }
}

/// How many covers the UI may prefetch for one list.
pub const PREFETCH_COVER_LIMIT: usize = COVER_LIMIT;

#[cfg(test)]
mod tests {
    use super::*;

    /// Live check against Yandex Music (guest mode): search, signed get-file-info, preview bytes.
    /// Run with: `cargo test --bin yamp -- --ignored live_guest`
    #[tokio::test]
    #[ignore = "hits the real Yandex Music API"]
    async fn live_guest_search_and_preview() {
        let client = Client::builder()
            .language("ru")
            .build()
            .expect("anonymous client");
        let tracks = search_tracks(&client, "Daft Punk").await.expect("guest search works");
        assert!(!tracks.is_empty(), "search returns tracks");
        assert!(tracks[0].cover_url.is_some(), "tracks carry cover art URLs");

        let mut downloaded = None;
        for track in tracks.iter().take(3) {
            match fetch_audio(client.clone(), None, track).await {
                Ok(audio) => {
                    downloaded = Some((track.clone(), audio));
                    break;
                }
                Err(error) => eprintln!("track {} skipped: {error}", track.id),
            }
        }
        let (track, audio) = downloaded.expect("at least one guest preview downloads");
        let size = std::fs::metadata(&audio.path).expect("cached file exists").len();
        assert!(size > 4096, "preview has audio bytes: {}", audio.path.display());
        assert!(audio.preview, "guest negotiation yields a preview: {}", audio.quality);
        eprintln!(
            "guest preview OK: {} — {} ({}, {} bytes, {} {} kbps)",
            track.artist, track.title, audio.quality, size, audio.codec, audio.bitrate
        );

        // The cover artwork of the first result decodes to RGBA for the LCD.
        let http = reqwest::Client::builder()
            .user_agent("yamp-test")
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap();
        let url = tracks[0].cover_url.clone().unwrap();
        let (w, h, rgba) = fetch_cover(&http, &url).await.expect("cover downloads and decodes");
        assert!(w >= 100 && h >= 100 && rgba.len() == (w * h * 4) as usize);
    }

    /// Live check of every My Vibe preset (Моя волна, moods, activities) plus endless
    /// continuation through the opaque `batchId`. Needs a signed-in profile or token.
    /// Run with: `cargo test --bin yamp -- --ignored live_vibe --nocapture`
    #[tokio::test]
    #[ignore = "hits the real Yandex Music API with a signed-in account"]
    async fn live_vibe_station_presets_and_continuation() {
        use crate::model::{VIBE_ACTIVITIES, VIBE_HERO, VIBE_MOODS};

        let store = CredentialStore::open_default().expect("credential store");
        let auth = DeviceAuth::new().expect("device auth client");
        let resolved = store
            .resolve(DEFAULT_PROFILE, &auth, RefreshPolicy::default())
            .await
            .expect("a saved yamu profile or YANDEX_MUSIC_TOKEN is required");
        let (client, info) = sign_in_with_token(resolved.credentials.access_token())
            .await
            .expect("stored token signs in");
        eprintln!("vibe live check as {} (uid {})", info.name, info.uid);

        let mut presets = vec![VIBE_HERO];
        presets.extend(VIBE_ACTIVITIES);
        presets.extend(VIBE_MOODS);
        let mut hero_first_track = None;
        for preset in presets {
            let batch = fetch_vibe(&client, preset.kind, preset.tag, None)
                .await
                .unwrap_or_else(|error| {
                    panic!("{} ({}:{}) failed: {error}", preset.label, preset.kind, preset.tag)
                });
            assert!(!batch.tracks.is_empty(), "{} returned no tracks", preset.label);
            assert!(
                batch.tracks.iter().all(|track| !track.id.is_empty() && !track.title.is_empty()),
                "{} returned an incomplete track",
                preset.label
            );
            if preset.key == VIBE_HERO.key {
                hero_first_track = batch.first_track_id.clone();
            }
            eprintln!(
                "vibe OK: {:<14} {}:{} -> {} tracks, queue seed: {}",
                preset.label,
                preset.kind,
                preset.tag,
                batch.tracks.len(),
                batch.first_track_id.is_some()
            );
        }

        // Continuation: pass the first track of the previous portion as `queue` and verify the
        // chain moves on (Rotor overlaps a few tracks, so new IDs must appear across two steps).
        let first_id = hero_first_track.expect("Моя волна returns a first sequence track");
        let mut seen: std::collections::HashSet<String> = Default::default();
        let first = fetch_vibe(&client, VIBE_HERO.kind, VIBE_HERO.tag, None).await.expect("seed batch");
        seen.extend(first.tracks.iter().map(|track| track.id.clone()));
        let mut queue = Some(first_id);
        let mut fresh = 0usize;
        for step in 0..3 {
            let next = fetch_vibe(&client, VIBE_HERO.kind, VIBE_HERO.tag, queue.take())
                .await
                .unwrap_or_else(|error| panic!("continuation step {step}: {error}"));
            assert!(!next.tracks.is_empty(), "continuation step {step} returned no tracks");
            fresh += next.tracks.iter().filter(|track| seen.insert(track.id.clone())).count();
            queue = next.first_track_id;
            eprintln!("vibe continuation step {step}: {} tracks", next.tracks.len());
        }
        assert!(fresh >= 3, "continuations should add fresh tracks, got {fresh}");
        eprintln!("vibe continuation OK: {fresh} fresh tracks across 3 steps");
    }

    /// Live check that the OAuth Device Flow endpoint hands out a device code for our client.
    /// Run with: `cargo test --bin yamp -- --ignored live_device_code`
    #[tokio::test]
    #[ignore = "hits the real Yandex OAuth API"]
    async fn live_device_code() {
        let auth = DeviceAuth::new().expect("device auth client");
        let code = auth.request_device_code().await.expect("device code issued");
        assert!(!code.user_code.is_empty());
        assert!(!code.device_code.is_empty());
        assert!(code.expires_in > 60);
        eprintln!("device code OK: {} at {} (ttl {}s)", code.user_code, code.verification_url, code.expires_in);
    }
}
