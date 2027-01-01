//! Application state and every state transition (search, auth, transport, playlist).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use rune::{
    Drag, Key, KeyEvent, MediaKey, Phase, Player, PlayerState, Pixels, TextEdit, Tx, Waker,
};
use tokio::sync::mpsc::UnboundedSender;

use crate::analyzer::Analyzer;
use crate::graphics;
use crate::model::{
    AccountInfo, AccountState, ActiveVibe, LoadState, LoginState, PlayStatus, RepeatMode, Tab,
    TrackItem, VIBE_HERO, VibePreset, VibeState, demo_liked, demo_tracks, vibe_meta,
};
use crate::settings::{self, Prefs};
use crate::theme::{HEIGHT, SEEK_W, VOL_W, WIDTH};
use crate::visualizer::{self, Effect};
use crate::worker::{self, AudioReady, Command, Event, PREFETCH_COVER_LIMIT};

pub const DEFAULT_QUERY: &str = "Daft Punk Discovery";

pub struct State {
    // ── Library tabs ─────────────────────────────────────────────────────────
    pub tab: Tab,
    pub query: TextEdit,
    pub search_results: Vec<TrackItem>,
    pub liked: Vec<TrackItem>,
    pub search_state: LoadState,
    pub liked_state: LoadState,
    pub search_seq: u64,
    pub liked_seq: u64,
    pub last_query: String,
    pub debounce_query: String,
    pub debounce_due: Option<f64>,

    // ── My Vibe (Yandex Rotor stations) ─────────────────────────────────────
    pub vibe: VibeState,
    pub vibe_tracks: Vec<TrackItem>,
    pub vibe_seq: u64,

    // ── Account ──────────────────────────────────────────────────────────────
    pub account: AccountState,
    pub account_menu: bool,
    pub account_error: Option<String>,
    pub login: LoginState,
    pub login_seq: u64,
    pub active_login_seq: Option<u64>,

    // ── Deck / transport ─────────────────────────────────────────────────────
    pub queue: Vec<TrackItem>,
    pub queue_source: Tab,
    pub current: Option<usize>,
    pub player: Option<Player>,
    pub analyzer: Option<Analyzer>,
    pub spectrum_pixels: Pixels,
    pub effect: Effect,
    pub expanded: bool,
    // Mirror native transitions (including the green window button) for keyboard routing.
    pub fullscreen: std::cell::Cell<bool>,
    pub playlist_collapsed: bool,
    window_size: std::cell::Cell<(f32, f32)>,
    applied_compact_height: Option<f32>,
    pub play_seq: u64,
    pub ended_seq: Option<u64>,
    pub play_state: PlayStatus,
    pub scrub_target: Option<f64>,
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub history: Vec<usize>,
    pub rng: u64,
    pub is_preview: bool,
    pub quality_label: String,

    // ── Cover art ────────────────────────────────────────────────────────────
    pub covers: HashMap<String, Pixels>,
    pub cover_requested: HashSet<String>,

    // ── Async plumbing / animation ───────────────────────────────────────────
    pub waker: Option<Waker>,
    pub cmd_tx: Option<UnboundedSender<Command>>,
    pub evt_rx: Option<Receiver<Event>>,
    pub anim_time: f32,
    pub spin_phase: u32,

    // ── Offline fixture mode (`--demo` / `--scene demo`) ─────────────────────
    pub demo: bool,
    pub demo_pos: f64,

    // ── Preferences ──────────────────────────────────────────────────────────
    /// Where playback and display preferences are saved. `None` disables persistence
    /// (offline fixtures, tests, headless `--snap` runs).
    pub prefs_path: Option<PathBuf>,
}

impl State {
    fn blank() -> Self {
        State {
            tab: Tab::Search,
            query: TextEdit::default(),
            search_results: Vec::new(),
            liked: Vec::new(),
            search_state: LoadState::Idle,
            liked_state: LoadState::Idle,
            search_seq: 0,
            liked_seq: 0,
            last_query: String::new(),
            debounce_query: String::new(),
            debounce_due: None,
            vibe: VibeState::lobby(),
            vibe_tracks: Vec::new(),
            vibe_seq: 0,
            account: AccountState::Checking,
            account_menu: false,
            account_error: None,
            login: LoginState::Idle,
            login_seq: 0,
            active_login_seq: None,
            queue: Vec::new(),
            queue_source: Tab::Search,
            current: None,
            player: None,
            analyzer: None,
            spectrum_pixels: Pixels::new(),
            effect: Effect::default(),
            expanded: false,
            fullscreen: std::cell::Cell::new(false),
            playlist_collapsed: false,
            window_size: std::cell::Cell::new((WIDTH, HEIGHT)),
            applied_compact_height: None,
            play_seq: 0,
            ended_seq: None,
            play_state: PlayStatus::Idle,
            scrub_target: None,
            volume: 0.78,
            muted: false,
            shuffle: false,
            repeat: RepeatMode::Off,
            history: Vec::new(),
            rng: 0x9e37_79b9_7f4a_7c15,
            is_preview: false,
            quality_label: String::new(),
            covers: HashMap::new(),
            cover_requested: HashSet::new(),
            waker: None,
            cmd_tx: None,
            evt_rx: None,
            anim_time: 0.0,
            spin_phase: 0,
            demo: false,
            demo_pos: 0.0,
            prefs_path: None,
        }
    }

    /// Live state used by the real application.
    pub fn new() -> Self {
        if rune::extra_args().iter().any(|arg| arg == "--demo") {
            return Self::demo_scene();
        }
        let mut s = Self::blank();
        s.query.replace_text(DEFAULT_QUERY);
        s.debounce_query = DEFAULT_QUERY.to_owned();
        s.search_state = LoadState::Loading;
        // Only the windowed app restores and saves preferences: `--demo`, tests and headless
        // tooling runs (`--snap`, scripts) start from defaults and never touch the settings file.
        if !cfg!(test) && !rune::is_headless() {
            s.prefs_path = settings::settings_path();
            if let Some(path) = &s.prefs_path {
                s.apply_prefs(&settings::load_from(path));
            }
        }
        s
    }

    // ── Preferences ──────────────────────────────────────────────────────────

    /// Applies saved playback and display preferences.
    pub fn apply_prefs(&mut self, prefs: &Prefs) {
        self.volume = if prefs.volume.is_finite() {
            prefs.volume.clamp(0.0, 1.0)
        } else {
            0.78
        };
        self.muted = prefs.muted;
        self.shuffle = prefs.shuffle;
        self.repeat = prefs.repeat;
        self.tab = prefs.tab;
        self.effect = prefs.effect;
        self.expanded = prefs.expanded;
        self.playlist_collapsed = prefs.playlist_collapsed;
    }

    pub fn prefs(&self) -> Prefs {
        Prefs {
            volume: self.volume,
            muted: self.muted,
            shuffle: self.shuffle,
            repeat: self.repeat,
            tab: self.tab,
            effect: self.effect,
            expanded: self.expanded,
            playlist_collapsed: self.playlist_collapsed,
        }
    }

    /// Persists the current playback preferences after a user action. No-op when persistence is
    /// disabled (demo, tests, headless tooling runs).
    fn save_prefs(&self) {
        if let Some(path) = &self.prefs_path {
            settings::save_to(path, &self.prefs());
        }
    }

    pub fn cycle_effect(&mut self, reverse: bool) {
        self.effect = self.effect.step(reverse);
        self.save_prefs();
    }

    pub fn toggle_expanded(&mut self) {
        self.expanded = !self.expanded;
        self.save_prefs();
    }

    pub fn toggle_playlist(&mut self) {
        self.playlist_collapsed = !self.playlist_collapsed;
        self.save_prefs();
    }

    pub fn set_fullscreen(&mut self, tx: &mut Tx, enabled: bool) {
        tx.instant();
        tx.blur();
        self.account_menu = false;
        if enabled && self.playlist_collapsed {
            tx.set_window_size_limits(Some((WIDTH, 312.0)), None);
        }
        tx.set_full_screen(enabled);
    }

    pub fn remember_window_size(&self, (width, height): (f32, f32)) {
        // The first windowed frame during Space exit can still be display-sized.
        if self.playlist_collapsed && self.applied_compact_height != Some(height) {
            return;
        }
        // Never replace the user's full height with the height of the folded deck.
        let full = if !self.playlist_collapsed && height >= HEIGHT {
            height
        } else {
            self.window_size.get().1
        };
        self.window_size.set((width.max(WIDTH), full));
    }

    pub fn sync_window_size(&mut self, tx: &mut Tx) {
        if self.fullscreen.get() {
            // AppKit also honours the folded height cap in a native fullscreen Space.
            // Clear it for green-button entry, then reapply it on return.
            if self.applied_compact_height.take().is_some() {
                tx.set_window_size_limits(Some((WIDTH, 312.0)), None);
            }
            return;
        }
        // 266 pt deck + desktop margins (12), gap (6) and playlist title frame (28).
        let compact = self.playlist_collapsed.then_some(if self.expanded { 440.0 } else { 312.0 });
        if self.applied_compact_height == compact {
            return;
        }
        self.applied_compact_height = compact;
        let (width, full_height) = self.window_size.get();
        tx.instant();
        tx.set_window_size_limits(
            Some((WIDTH, compact.unwrap_or(HEIGHT))),
            compact.map(|height| (16384.0, height)),
        );
        tx.resize_window_instant((width, compact.unwrap_or(full_height)));
    }

    fn demo_covers(count: usize) -> HashMap<String, Pixels> {
        (0..count)
            .map(|i| (format!("demo:{i}"), graphics::demo_cover(i)))
            .collect()
    }

    /// Authorized, playing fixture with real Yandex-size lists but offline metadata and artwork.
    pub fn demo_scene() -> Self {
        let mut s = Self::blank();
        s.demo = true;
        s.account = AccountState::Authorized(AccountInfo { name: "listener".into(), uid: "0".into() });
        s.query.replace_text(DEFAULT_QUERY);
        s.debounce_query = DEFAULT_QUERY.to_owned();
        s.last_query = DEFAULT_QUERY.to_owned();
        s.search_results = demo_tracks();
        s.liked = demo_liked();
        s.liked_state = LoadState::Ready;
        s.search_state = LoadState::Ready;
        s.covers = Self::demo_covers(20);
        s.queue = s.search_results.clone();
        s.queue_source = Tab::Search;
        s.current = Some(2);
        s.play_state = PlayStatus::Playing;
        s.quality_label = "AAC 256K".into();
        s.demo_pos = 162.0;
        s.repeat = RepeatMode::All;
        s
    }

    /// Same fixture with the Liked tab open.
    pub fn liked_scene() -> Self {
        let mut s = Self::demo_scene();
        s.tab = Tab::Liked;
        s.queue = s.liked.clone();
        s.queue_source = Tab::Liked;
        s.current = Some(0);
        s.demo_pos = 61.0;
        s.repeat = RepeatMode::All;
        s
    }

    /// Authorized fixture with the My Vibe preset picker open.
    pub fn vibe_scene() -> Self {
        let mut s = Self::demo_scene();
        s.tab = Tab::Vibe;
        s.vibe = VibeState::lobby();
        s
    }

    /// Authorized fixture listening to the active "Моя волна" station.
    pub fn vibe_station_scene() -> Self {
        let mut s = Self::demo_scene();
        s.tab = Tab::Vibe;
        let tracks = demo_liked();
        let (title, subtitle) = vibe_meta(VIBE_HERO.kind, VIBE_HERO.tag);
        s.vibe = VibeState {
            active: Some(ActiveVibe {
                kind: VIBE_HERO.kind.into(),
                tag: VIBE_HERO.tag.into(),
                title,
                subtitle,
                queue_track: None,
            }),
            show_lobby: false,
            ..VibeState::default()
        };
        s.vibe_tracks = tracks.clone();
        s.queue = tracks;
        s.queue_source = Tab::Vibe;
        s.current = Some(1);
        s.play_state = PlayStatus::Playing;
        s.demo_pos = 74.0;
        s
    }

    /// Guest who already opened Liked and is waiting for the OAuth Device Flow confirmation.
    pub fn login_scene() -> Self {
        let mut s = Self::blank();
        s.demo = true;
        s.tab = Tab::Liked;
        s.account = AccountState::Guest;
        s.query.replace_text(DEFAULT_QUERY);
        s.search_results = demo_tracks();
        s.search_state = LoadState::Ready;
        s.covers = Self::demo_covers(20);
        s.login = LoginState::Waiting {
            code: "K7Q4-92MX".into(),
            url: "https://ya.ru/device".into(),
            expires_in: 420,
        };
        s.login_seq = 1;
        s.active_login_seq = Some(1);
        s.volume = 0.78;
        s
    }

    /// Guest on the Liked tab before pressing Sign in.
    pub fn guest_scene() -> Self {
        let mut s = Self::login_scene();
        s.login = LoginState::Idle;
        s.active_login_seq = None;
        s
    }

    // ── Derived values ───────────────────────────────────────────────────────

    pub fn list(&self, tab: Tab) -> &[TrackItem] {
        match tab {
            Tab::Search => &self.search_results,
            Tab::Liked => &self.liked,
            Tab::Vibe => &self.vibe_tracks,
        }
    }

    pub fn visible_tracks(&self) -> &[TrackItem] {
        self.list(self.tab)
    }

    pub fn current_track(&self) -> Option<&TrackItem> {
        self.current.and_then(|index| self.queue.get(index))
    }

    pub fn is_authorized(&self) -> bool {
        matches!(self.account, AccountState::Authorized(_))
    }

    pub fn is_playing(&self) -> bool {
        if self.demo {
            return self.play_state == PlayStatus::Playing;
        }
        self.player.as_ref().is_some_and(Player::is_playing) || self.play_state == PlayStatus::Playing
    }

    pub fn duration(&self) -> f64 {
        let meta = self.current_track().map(TrackItem::duration_secs).unwrap_or(0.0);
        if self.demo {
            return if meta > 0.0 { meta } else { 180.0 };
        }
        self.player
            .as_ref()
            .and_then(Player::duration)
            .filter(|d| d.is_finite() && *d > 0.0)
            .unwrap_or(meta)
    }

    pub fn position(&self) -> f64 {
        if let Some(target) = self.scrub_target {
            return target;
        }
        if self.demo {
            return self.demo_pos;
        }
        self.player
            .as_ref()
            .map(Player::time)
            .filter(|t| t.is_finite())
            .unwrap_or(0.0)
            .max(0.0)
    }

    pub fn progress(&self) -> f32 {
        let duration = self.duration();
        if duration > 0.0 {
            (self.position() / duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    }

    pub fn has_track(&self) -> bool {
        self.current_track().is_some()
    }

    pub fn login_waiting(&self) -> bool {
        matches!(self.login, LoginState::Waiting { .. })
    }

    pub fn account_label(&self) -> String {
        match &self.account {
            AccountState::Checking => "CHECKING".into(),
            AccountState::Guest => "SIGN IN".into(),
            AccountState::Authorized(info) => info.name.to_uppercase(),
        }
    }

    pub fn source_label(&self) -> &'static str {
        match (self.has_track(), self.queue_source) {
            (false, _) => "STANDBY",
            (true, Tab::Search) => "SEARCH",
            (true, Tab::Liked) => "LIKED",
            (true, Tab::Vibe) => "MY VIBE",
        }
    }

    // ── Startup / poll / events ──────────────────────────────────────────────

    /// `AppSpec::setup`: launch the worker and kick off session restore + initial search.
    pub fn setup(&mut self, waker: Waker) {
        if self.demo {
            return;
        }
        self.waker = Some(waker.clone());
        let (tx, rx) = worker::spawn(waker);
        self.cmd_tx = Some(tx.clone());
        self.evt_rx = Some(rx);
        let _ = tx.send(Command::Init);

        let initial = self.query.text.trim().to_owned();
        if !initial.is_empty() {
            self.begin_search(initial);
        }
    }

    pub fn poll(&mut self, t: f64, tx: &mut Tx) -> bool {
        // Also covers launch from saved preferences and account menu actions.
        self.sync_window_size(tx);
        if self.demo {
            // Windowed demo animates without output; scripted scenes stay reproducible.
            if !cfg!(test) && !rune::is_headless() {
                let elapsed = (t - f64::from(self.anim_time)).clamp(0.0, 0.1);
                self.anim_time = t as f32;
                if self.play_state == PlayStatus::Playing {
                    self.demo_pos = (self.demo_pos + elapsed) % self.duration();
                    tx.wake_after(Duration::from_millis(16));
                    return true;
                }
            }
            return false;
        }
        let mut changed = false;

        // Drain everything the worker has produced since the last frame.
        let login_before = self.login.clone();
        let events: Vec<Event> = self
            .evt_rx
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            if self.handle_event(event) {
                changed = true;
            }
        }
        // Open the browser once when a fresh device code arrives (the panel also has a button
        // to reopen it if the user closed the tab).
        if !matches!(login_before, LoginState::Waiting { .. })
            && let LoginState::Waiting { url, code, .. } = &self.login
        {
            // The device code is never sent by SMS or push: Yandex returns it to this app, we
            // show it in the window and put it on the clipboard so the user can paste it on
            // the Yandex page that just opened.
            let _ = tx.open_url_redacted(url);
            tx.copy(code.clone());
        }

        // Debounced search-as-you-type (450 ms after the last edit, at least 2 characters).
        let trimmed = self.query.text.trim().to_owned();
        if trimmed != self.debounce_query {
            self.debounce_query = trimmed.clone();
            if trimmed.chars().count() >= 2 {
                self.debounce_due = Some(t + 0.45);
            } else {
                self.debounce_due = None;
                if trimmed.is_empty() && !self.search_results.is_empty() {
                    self.search_seq += 1;
                    self.search_results.clear();
                    self.search_state = LoadState::Idle;
                    self.last_query.clear();
                    changed = true;
                }
            }
        }
        if let Some(due) = self.debounce_due {
            if t >= due {
                self.debounce_due = None;
                if !trimmed.is_empty() && trimmed != self.last_query {
                    self.begin_search(trimmed);
                    changed = true;
                }
            } else {
                tx.wake_after(Duration::from_millis(80));
            }
        }

        // Player state changes are delivered by the Player's waker, but poll also samples the
        // clock while loading/playing so the LED display and seek bar stay live.
        if self.player.is_some() {
            let before = self.play_state.clone();
            self.sync_player_state();
            if self.play_state != before {
                changed = true;
            }
            if matches!(self.play_state, PlayStatus::Playing | PlayStatus::Paused) {
                let position = self.position();
                if let Some(analyzer) = &mut self.analyzer {
                    let stamp = |f: &crate::analyzer::Frame| (f.time, f.traces.is_some());
                    let before = analyzer.frame.as_ref().map(stamp);
                    let failed = analyzer.failed;
                    if analyzer.update(position, self.effect.needs_traces()) && self.play_state == PlayStatus::Paused {
                        tx.wake_after(Duration::from_millis(33));
                    }
                    changed |= failed != analyzer.failed;
                    if before != analyzer.frame.as_ref().map(stamp) {
                        if let Some(frame) = &analyzer.frame {
                            visualizer::upload(&self.spectrum_pixels, frame);
                        }
                        changed = true;
                    }
                }
            }
            match self.play_state {
                PlayStatus::Playing => {
                    tx.wake_after(Duration::from_millis(16));
                    changed = true;
                }
                PlayStatus::Ended => {
                    if self.ended_seq != Some(self.play_seq) {
                        self.ended_seq = Some(self.play_seq);
                        self.on_track_ended();
                        changed = true;
                    }
                }
                PlayStatus::Loading => {
                    let phase = ((t * 8.0) as u32) % 4;
                    if phase != self.spin_phase {
                        self.spin_phase = phase;
                        changed = true;
                    }
                    tx.wake_after(Duration::from_millis(90));
                }
                _ => {}
            }
        } else if self.play_state == PlayStatus::Loading {
            let phase = ((t * 7.0) as u32) % 4;
            if phase != self.spin_phase {
                self.spin_phase = phase;
                changed = true;
            }
            tx.wake_after(Duration::from_millis(100));
        }

        if self.search_state == LoadState::Loading && self.active_login_seq.is_none() {
            let phase = ((t * 7.0) as u32) % 4;
            if phase != self.spin_phase {
                self.spin_phase = phase;
                changed = true;
            }
            tx.wake_after(Duration::from_millis(110));
        }

        if self.login_waiting() || matches!(self.login, LoginState::Starting) {
            let phase = ((t * 2.6) as u32) % 4;
            if phase != self.spin_phase {
                self.spin_phase = phase;
                changed = true;
            }
            tx.wake_after(Duration::from_millis(140));
        }

        if self.vibe.loading_start || self.vibe.loading_more {
            let phase = ((t * 7.0) as u32) % 4;
            if phase != self.spin_phase {
                self.spin_phase = phase;
                changed = true;
            }
            tx.wake_after(Duration::from_millis(110));
        }

        self.anim_time = t as f32;
        changed
    }

    fn sync_player_state(&mut self) {
        let Some(player) = self.player.clone() else { return };
        match player.state() {
            PlayerState::Failed(error) => {
                self.play_state = PlayStatus::Error(error);
            }
            PlayerState::Ended => {
                self.play_state = PlayStatus::Ended;
            }
            PlayerState::Loading => {
                if !matches!(self.play_state, PlayStatus::Paused | PlayStatus::Stopped) {
                    self.play_state = PlayStatus::Loading;
                }
            }
            PlayerState::Playing => {
                self.play_state = PlayStatus::Playing;
            }
            PlayerState::Ready => {
                if player.is_playing() {
                    self.play_state = PlayStatus::Playing;
                } else if !matches!(self.play_state, PlayStatus::Loading | PlayStatus::Stopped) {
                    self.play_state = PlayStatus::Paused;
                }
            }
            _ => {}
        }
    }

    fn handle_event(&mut self, event: Event) -> bool {
        match event {
            Event::Session { account, error } => {
                self.account_error = error;
                match account {
                    Some(info) => {
                        self.account = AccountState::Authorized(info);
                        self.login = LoginState::Idle;
                        self.active_login_seq = None;
                        self.request_liked();
                        if self.is_preview && self.has_track() {
                            // A guest preview was playing while the saved session arrived:
                            // renegotiate it now that full-quality audio is available.
                            self.start_current();
                        }
                    }
                    None => {
                        self.account = AccountState::Guest;
                        self.liked.clear();
                        self.liked_state = LoadState::Idle;
                        self.reset_vibe();
                    }
                }
                true
            }
            Event::SearchDone { seq, query, result } => {
                if seq != self.search_seq {
                    return false;
                }
                match result {
                    Ok(tracks) => {
                        self.search_results = tracks;
                        self.search_state = LoadState::Ready;
                        self.last_query = query;
                        self.prefetch_covers(Tab::Search);
                    }
                    Err(error) => {
                        self.search_results.clear();
                        self.search_state = LoadState::Error(error);
                    }
                }
                true
            }
            Event::LoginCode { login_id, code, url, expires_in } => {
                if self.active_login_seq != Some(login_id) {
                    return false;
                }
                self.login = LoginState::Waiting { code, url, expires_in };
                true
            }
            Event::LoginDone { login_id, result } => {
                if self.active_login_seq != Some(login_id) {
                    return false;
                }
                match result {
                    Ok(info) => {
                        self.account = AccountState::Authorized(info);
                        self.account_error = None;
                        self.login = LoginState::Idle;
                        self.active_login_seq = None;
                        self.reset_vibe();
                        self.request_liked();
                        if self.is_preview && self.has_track() {
                            // Upgrade a playing 30-second guest clip to the full track.
                            self.start_current();
                        }
                    }
                    Err(error) => {
                        self.login = LoginState::Error(error);
                    }
                }
                true
            }
            Event::LikedDone { seq, result } => {
                if seq != self.liked_seq {
                    return false;
                }
                match result {
                    Ok(tracks) => {
                        self.liked = tracks;
                        self.liked_state = LoadState::Ready;
                        self.prefetch_covers(Tab::Liked);
                    }
                    Err(error) => {
                        self.liked.clear();
                        self.liked_state = LoadState::Error(error);
                    }
                }
                true
            }
            Event::VibeDone { seq, append, kind, tag, result } => {
                if seq != self.vibe_seq {
                    return false;
                }
                match result {
                    Ok(batch) => {
                        self.vibe.error = None;
                        if append {
                            self.vibe.loading_more = false;
                            let next_queue = batch.first_track_id;
                            if let Some(active) = &mut self.vibe.active {
                                active.queue_track = next_queue;
                            }
                            let old_len = self.vibe_tracks.len();
                            // Rotor overlaps a few tracks between consecutive portions of the
                            // chain; keep only IDs that are new to the loaded station.
                            let mut fresh: Vec<TrackItem> = Vec::new();
                            for track in batch.tracks {
                                let known = self.vibe_tracks.iter().any(|t| t.id == track.id)
                                    || fresh.iter().any(|t| t.id == track.id);
                                if !known {
                                    fresh.push(track);
                                }
                            }
                            let added = fresh.len();
                            self.vibe_tracks.extend(fresh.clone());
                            if self.queue_source == Tab::Vibe {
                                self.queue.extend(fresh);
                            }
                            if self.vibe.pending_advance && self.queue_source == Tab::Vibe {
                                self.vibe.pending_advance = false;
                                if added > 0 {
                                    self.history.push(self.current.unwrap_or(0));
                                    self.current = Some(old_len);
                                    self.start_current();
                                } else if !self.vibe_tracks.is_empty() {
                                    // Only duplicates came back: loop the loaded portion instead
                                    // of silently stopping playback on an "endless" station.
                                    self.current = Some(0);
                                    self.start_current();
                                }
                            } else if added > 0 {
                                self.prefetch_covers(Tab::Vibe);
                            }
                        } else {
                            self.vibe.loading_start = false;
                            self.vibe.loading_more = false;
                            self.vibe.pending_advance = false;
                            if batch.tracks.is_empty() {
                                self.vibe.active = None;
                                self.vibe.show_lobby = true;
                                self.vibe.error = Some(
                                    "Станция не вернула треки — выберите другой пресет".into(),
                                );
                            } else {
                                let (title, subtitle) = vibe_meta(&kind, &tag);
                                self.vibe.active = Some(ActiveVibe {
                                    kind,
                                    tag,
                                    title,
                                    subtitle,
                                    queue_track: batch.first_track_id,
                                });
                                self.vibe_tracks = batch.tracks.clone();
                                self.vibe.show_lobby = false;
                                self.queue = batch.tracks;
                                self.queue_source = Tab::Vibe;
                                self.history.clear();
                                self.current = Some(0);
                                self.prefetch_covers(Tab::Vibe);
                                self.start_current();
                            }
                        }
                    }
                    Err(error) => {
                        self.vibe.error = Some(error);
                        if append {
                            self.vibe.loading_more = false;
                            self.vibe.pending_advance = false;
                        } else {
                            self.vibe.loading_start = false;
                            self.vibe.active = None;
                            self.vibe.show_lobby = true;
                        }
                    }
                }
                true
            }
            Event::AudioDone { seq, track_id, result } => {
                let matches_track = self
                    .current_track()
                    .map(|track| track.id == track_id)
                    .unwrap_or(false);
                if seq != self.play_seq || !matches_track {
                    return false;
                }
                match result {
                    Ok(audio) => {
                        self.start_player(audio);
                    }
                    Err(error) => {
                        self.player = None;
                        self.analyzer = None;
                        self.play_state = PlayStatus::Error(error);
                    }
                }
                true
            }
            Event::CoverDone { url, width, height, rgba } => {
                self.covers.insert(url, Pixels::from_rgba(width, height, rgba));
                true
            }
        }
    }

    // ── Search / Liked ───────────────────────────────────────────────────────

    pub fn set_tab(&mut self, tab: Tab) {
        if self.tab != tab || self.playlist_collapsed {
            self.playlist_collapsed = false;
            self.tab = tab;
            self.save_prefs();
        }
        self.account_menu = false;
    }

    pub fn begin_search(&mut self, query: String) {
        let query = query.trim().to_owned();
        if query.is_empty() {
            self.search_seq += 1;
            self.search_results.clear();
            self.search_state = LoadState::Idle;
            self.last_query.clear();
            self.debounce_due = None;
            return;
        }
        self.debounce_query = query.clone();
        self.debounce_due = None;
        self.search_seq += 1;
        self.last_query = query.clone();
        if self.demo {
            // Offline fixture mode never touches the network; keep the demo list populated.
            self.search_results = demo_tracks();
            self.search_state = LoadState::Ready;
            return;
        }
        self.search_state = LoadState::Loading;
        let seq = self.search_seq;
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(Command::Search { seq, query });
        } else {
            self.search_state = LoadState::Error("Search service is not running".into());
        }
    }

    /// Submit from the search field / suggestion chips.
    pub fn submit_search(&mut self) {
        let query = self.query.text.trim().to_owned();
        self.set_tab(Tab::Search);
        self.begin_search(query);
    }

    pub fn request_liked(&mut self) {
        if !self.is_authorized() {
            self.liked_state = LoadState::Idle;
            self.liked.clear();
            return;
        }
        self.liked_seq += 1;
        let seq = self.liked_seq;
        self.liked_state = LoadState::Loading;
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(Command::FetchLiked { seq });
        } else if !self.demo {
            self.liked_state = LoadState::Error("Library service is not running".into());
        }
    }

    // ── My Vibe (Yandex Rotor stations) ──────────────────────────────────────

    /// Drops the active Rotor station and invalidates any in-flight station requests.
    fn reset_vibe(&mut self) {
        self.vibe_seq += 1;
        self.vibe = VibeState::lobby();
        self.vibe_tracks.clear();
    }

    /// Starts a Rotor station from the My Vibe preset picker: "Моя волна", a mood or an
    /// activity. The previous playback keeps running while the new station is being tuned.
    pub fn start_vibe(&mut self, preset: VibePreset) {
        self.set_tab(Tab::Vibe);
        if !self.is_authorized() {
            self.vibe.show_lobby = true;
            self.vibe.error = None;
            return;
        }
        self.vibe_seq += 1;
        let seq = self.vibe_seq;
        let (title, subtitle) = vibe_meta(preset.kind, preset.tag);
        self.vibe = VibeState {
            active: Some(ActiveVibe {
                kind: preset.kind.into(),
                tag: preset.tag.into(),
                title,
                subtitle,
                queue_track: None,
            }),
            show_lobby: false,
            loading_start: true,
            loading_more: false,
            pending_advance: false,
            error: None,
        };
        self.vibe_tracks.clear();

        if self.demo {
            self.finish_demo_station(preset);
            return;
        }
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(Command::FetchVibe {
                seq,
                kind: preset.kind.into(),
                tag: preset.tag.into(),
                queue: None,
                append: false,
            });
        } else {
            self.vibe.loading_start = false;
            self.vibe.active = None;
            self.vibe.show_lobby = true;
            self.vibe.error = Some("Сервис My Vibe не запущен".into());
        }
    }

    /// Offline fixture: pretend the station responded with the demo tracks.
    fn finish_demo_station(&mut self, _preset: VibePreset) {
        let tracks = demo_liked();
        self.vibe.loading_start = false;
        self.vibe.error = None;
        self.vibe_tracks = tracks.clone();
        self.queue = tracks;
        self.queue_source = Tab::Vibe;
        self.history.clear();
        self.current = Some(0);
        self.prefetch_covers(Tab::Vibe);
        self.start_current();
    }

    /// Shows the preset picker again while keeping the station list and playback intact.
    pub fn open_vibe_lobby(&mut self) {
        self.vibe.show_lobby = true;
        self.vibe.error = None;
    }

    /// Fetches the next portion of the active station, seeding Rotor's `queue` with the first
    /// track ID of the last received portion. With `advance`, the first fresh track starts as
    /// soon as it arrives.
    fn request_vibe_more(&mut self, advance: bool) {
        if self.demo {
            return;
        }
        let Some(active) = self.vibe.active.clone() else { return };
        if !self.is_authorized() || self.vibe.loading_start {
            return;
        }
        if self.vibe.loading_more {
            if advance {
                self.vibe.pending_advance = true;
            }
            return;
        }
        let Some(queue_track) = active.queue_track.clone() else {
            // No queue seed (offline fixture or exhausted station): loop the loaded tracks.
            if advance && !self.vibe_tracks.is_empty() {
                self.history.push(self.current.unwrap_or(0));
                self.current = Some(0);
                self.start_current();
            }
            return;
        };
        self.vibe.loading_more = true;
        self.vibe.pending_advance = advance;
        self.vibe.error = None;
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(Command::FetchVibe {
                seq: self.vibe_seq,
                kind: active.kind,
                tag: active.tag,
                queue: Some(queue_track),
                append: true,
            });
        } else {
            self.vibe.loading_more = false;
            self.vibe.pending_advance = false;
        }
    }

    /// Prefetches the next station portion when the last loaded track starts playing, so the
    /// endless queue keeps flowing without a gap.
    fn maybe_prefetch_vibe(&mut self) {
        if self.demo || self.queue_source != Tab::Vibe || self.vibe.active.is_none() {
            return;
        }
        let len = self.queue.len();
        let Some(current) = self.current else { return };
        if current + 1 >= len {
            self.request_vibe_more(false);
        }
    }

    // ── Covers ───────────────────────────────────────────────────────────────

    pub fn request_cover(&mut self, url: Option<&str>, force: bool) {
        let Some(url) = url else { return };
        if url.starts_with("demo:") || self.covers.contains_key(url) {
            return;
        }
        if self.cover_requested.contains(url) {
            return;
        }
        let _ = force;
        self.cover_requested.insert(url.to_owned());
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(Command::FetchCover { url: url.to_owned() });
        }
    }

    pub fn prefetch_covers(&mut self, tab: Tab) {
        let urls: Vec<String> = self
            .list(tab)
            .iter()
            .filter_map(|track| track.cover_url.clone())
            .take(PREFETCH_COVER_LIMIT)
            .collect();
        for url in urls {
            self.request_cover(Some(&url), false);
        }
    }

    // ── Auth actions ─────────────────────────────────────────────────────────

    pub fn start_login(&mut self) {
        if self.is_authorized() {
            return;
        }
        self.account_menu = false;
        self.account_error = None;
        // The device-code panel lives on Liked; keep Vibe open when sign-in was started there.
        self.set_tab(if self.tab == Tab::Search { Tab::Liked } else { self.tab });
        self.login_seq += 1;
        let id = self.login_seq;
        self.active_login_seq = Some(id);
        self.login = LoginState::Starting;
        if self.demo {
            self.login = LoginState::Waiting {
                code: "K7Q4-92MX".into(),
                url: "https://ya.ru/device".into(),
                expires_in: 420,
            };
            self.spin_phase = 0;
            return;
        }
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(Command::StartLogin { login_id: id });
        } else {
            self.login = LoginState::Error("Sign-in service is not running".into());
        }
    }

    /// Abandon the dialog and tell the worker to invalidate the pending OAuth flow, so a code
    /// confirmed later can never write a token behind the user's back.
    pub fn cancel_login(&mut self) {
        self.active_login_seq = None;
        self.login = LoginState::Idle;
        self.account_error = None;
        if !self.demo {
            if let Some(tx) = &self.cmd_tx {
                let _ = tx.send(Command::CancelLogin);
            }
        }
    }

    pub fn logout(&mut self) {
        self.account_menu = false;
        self.account_error = None;
        self.active_login_seq = None;
        self.login = LoginState::Idle;
        self.account = AccountState::Guest;
        self.liked.clear();
        self.liked_state = LoadState::Idle;
        self.reset_vibe();
        self.set_tab(Tab::Liked);
        if self.demo {
            return;
        }
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(Command::Logout);
        }
    }

    pub fn toggle_account_menu(&mut self) {
        if self.is_authorized() {
            self.account_menu = !self.account_menu;
        } else {
            self.account_menu = false;
            if matches!(self.account, AccountState::Guest) {
                self.start_login();
            }
        }
    }

    // ── Transport ────────────────────────────────────────────────────────────

    /// Play a row from the currently visible list; clicking the active row toggles playback.
    pub fn play_from_tab(&mut self, index: usize) {
        let tracks = self.visible_tracks().to_vec();
        if index >= tracks.len() {
            return;
        }
        self.vibe.pending_advance = false;
        let already_current = self
            .current_track()
            .map(|t| t.id == tracks[index].id)
            .unwrap_or(false);
        if already_current {
            self.toggle_play();
            return;
        }
        let len = tracks.len();
        self.queue = tracks;
        self.queue_source = self.tab;
        self.current = Some(index.min(len.saturating_sub(1)));
        self.history.clear();
        self.start_current();
    }

    /// Start the selected queue entry (or the first visible track if none is selected).
    pub fn start_current(&mut self) {
        if self.current.is_none() || self.queue.is_empty() {
            let list = self.visible_tracks().to_vec();
            if list.is_empty() {
                return;
            }
            self.queue = list;
            self.queue_source = self.tab;
            self.current = Some(0);
            self.history.clear();
        }
        let Some(track) = self.current_track().cloned() else { return };
        self.play_seq += 1;
        self.ended_seq = None;
        self.scrub_target = None;
        self.player = None;
        self.analyzer = None;
        self.is_preview = false;
        self.quality_label.clear();
        self.ensure_current_cover(&track);

        if self.demo {
            self.demo_pos = 0.0;
            self.play_state = PlayStatus::Playing;
            self.quality_label = "AAC 256K".into();
            self.spin_phase = 0;
            return;
        }

        self.play_state = PlayStatus::Loading;
        self.spin_phase = 0;
        if let Some(tx) = &self.cmd_tx {
            if tx
                .send(Command::FetchAudio { seq: self.play_seq, track })
                .is_err()
            {
                self.play_state = PlayStatus::Error("Player service is not running".into());
            }
        } else {
            self.play_state = PlayStatus::Error("Player service is not running".into());
        }
        self.maybe_prefetch_vibe();
    }

    fn ensure_current_cover(&mut self, track: &TrackItem) {
        if let Some(url) = track.cover_url.clone() {
            self.request_cover(Some(&url), true);
        }
    }

    fn start_player(&mut self, audio: AudioReady) -> bool {
        let player = Player::audio(audio.path.clone());
        self.analyzer = Some(Analyzer::start(audio.path));
        player.set_volume(self.volume);
        player.set_muted(self.muted);
        if let Some(waker) = &self.waker {
            player.set_waker(waker.clone());
        }
        self.is_preview = audio.preview;
        let codec = short_codec(&audio.codec);
        self.quality_label = if audio.preview {
            format!("PREVIEW {}K", audio.bitrate)
        } else if audio.quality.contains("lossless") {
            format!("FLAC {}K", audio.bitrate)
        } else {
            format!("{codec} {}K", audio.bitrate)
        };
        self.play_state = PlayStatus::Loading;
        self.spin_phase = 0;
        self.scrub_target = None;
        self.ended_seq = None;
        player.play();
        self.player = Some(player);
        let track = self.current_track().cloned();
        if let Some(track) = track {
            self.ensure_current_cover(&track);
        }
        true
    }

    pub fn toggle_play(&mut self) {
        if self.is_playing() {
            self.pause();
        } else {
            self.play_or_resume();
        }
    }

    pub fn pause(&mut self) {
        if self.demo {
            if self.play_state == PlayStatus::Playing {
                self.play_state = PlayStatus::Paused;
            }
            return;
        }
        if let Some(player) = &self.player {
            player.pause();
            if !matches!(self.play_state, PlayStatus::Ended | PlayStatus::Stopped) {
                self.play_state = PlayStatus::Paused;
            }
        }
    }

    /// Classic Winamp STOP: pause and rewind the current track to 0:00.
    pub fn stop(&mut self) {
        if !self.has_track() {
            return;
        }
        self.scrub_target = None;
        self.vibe.pending_advance = false;
        if self.demo {
            self.demo_pos = 0.0;
            if self.play_state != PlayStatus::Idle {
                self.play_state = PlayStatus::Stopped;
            }
            return;
        }
        if self.player.is_none() {
            // Stop while buffering or after a cancelled load.
            self.play_seq += 1;
            self.play_state = PlayStatus::Stopped;
            return;
        }
        if let Some(player) = &self.player {
            player.pause();
            player.seek(0.0);
        }
        self.play_state = PlayStatus::Stopped;
    }

    pub fn play_or_resume(&mut self) {
        if self.demo {
            if self.has_track() {
                if self.play_state == PlayStatus::Stopped {
                    self.demo_pos = 0.0;
                }
                self.play_state = PlayStatus::Playing;
            } else {
                self.start_current();
            }
            return;
        }
        if !self.has_track() || self.current.is_none() {
            self.start_current();
            return;
        }
        match self.play_state.clone() {
            PlayStatus::Loading => {
                // Second press while buffering cancels the pending fetch.
                self.play_seq += 1;
                self.play_state = PlayStatus::Paused;
            }
            PlayStatus::Error(_) => self.start_current(),
            PlayStatus::Paused | PlayStatus::Idle | PlayStatus::Stopped | PlayStatus::Ended => {
                if let Some(player) = &self.player {
                    player.play();
                    self.play_state = PlayStatus::Playing;
                    self.ended_seq = None;
                } else {
                    self.start_current();
                }
            }
            PlayStatus::Playing => {}
        }
    }

    pub fn next_track(&mut self, auto: bool) {
        let len = self.queue.len();
        if len == 0 {
            return;
        }
        let current = self.current.unwrap_or(0).min(len - 1);
        if auto && self.repeat == RepeatMode::One {
            self.start_current();
            return;
        }
        let vibe_queue = self.queue_source == Tab::Vibe && self.vibe.active.is_some();
        if vibe_queue {
            // A Rotor station is an endless, editorially ordered stream (SHUFFLE only applies
            // to fixed queues): at the end of the loaded portion ask for the next one instead
            // of stopping or wrapping to the first track.
            if current + 1 < len {
                self.vibe.pending_advance = false;
                self.history.push(current);
                self.current = Some(current + 1);
                self.start_current();
                return;
            }
            let has_more = !self.demo
                && self.vibe.active.as_ref().is_some_and(|a| a.queue_track.is_some());
            if has_more {
                self.request_vibe_more(true);
            } else {
                // Offline fixture or exhausted station: loop the loaded tracks.
                self.history.push(current);
                self.current = Some(0);
                self.start_current();
            }
            return;
        }
        if auto && !self.shuffle && self.repeat == RepeatMode::Off && current + 1 >= len {
            self.play_state = PlayStatus::Ended;
            return;
        }
        let next = if self.shuffle && len > 1 {
            let mut pick = (self.next_rand() as usize) % (len - 1);
            if pick >= current {
                pick += 1;
            }
            pick
        } else {
            (current + 1) % len
        };
        self.history.push(current);
        self.current = Some(next);
        self.start_current();
    }

    pub fn prev_track(&mut self) {
        let len = self.queue.len();
        if len == 0 {
            return;
        }
        self.vibe.pending_advance = false;
        let current = self.current.unwrap_or(0).min(len - 1);
        let previous = self
            .history
            .pop()
            .unwrap_or_else(|| (current + len - 1) % len);
        self.current = Some(previous.min(len - 1));
        self.start_current();
    }

    fn on_track_ended(&mut self) {
        self.next_track(true);
    }

    pub fn toggle_shuffle(&mut self) {
        self.shuffle = !self.shuffle;
        self.save_prefs();
    }

    pub fn cycle_repeat(&mut self) {
        self.repeat = self.repeat.next();
        self.save_prefs();
    }

    pub fn seek_by(&mut self, delta: f64) {
        let duration = self.duration();
        if duration <= 0.0 || !self.has_track() {
            return;
        }
        let current = self.position();
        let target = (current + delta).clamp(0.0, duration);
        self.seek_to(target);
    }

    pub fn seek_to(&mut self, target: f64) {
        let duration = self.duration();
        let target = target.clamp(0.0, duration.max(0.0));
        if self.demo {
            if self.has_track() {
                self.demo_pos = target;
            }
            return;
        }
        if let Some(player) = &self.player {
            player.seek(target);
            if matches!(self.play_state, PlayStatus::Ended | PlayStatus::Stopped)
                && target > 0.05
            {
                self.play_state = PlayStatus::Paused;
            }
        }
    }

    /// Pointer drag on the seek bar. `d.x` is local to a `SEEK_W`-wide hit target.
    pub fn on_seek_drag(&mut self, d: &mut Drag) {
        let duration = self.duration();
        if duration <= 0.0 || !self.has_track() {
            return;
        }
        let target = (f64::from(d.x / SEEK_W).clamp(0.0, 1.0)) * duration;
        if self.demo {
            self.demo_pos = target;
            return;
        }
        let Some(player) = self.player.clone() else { return };
        match d.phase {
            Phase::Down => {
                self.scrub_target = Some(target);
                player.seek_fast(target);
            }
            Phase::Move => {
                self.scrub_target = Some(target);
                player.seek_fast(target);
            }
            Phase::Up => {
                let final_target = if d.cancelled() {
                    self.scrub_target.unwrap_or_else(|| self.position())
                } else {
                    target
                };
                self.scrub_target = None;
                player.seek(final_target);
            }
        }
    }

    pub fn set_volume_from_x(&mut self, x: f32) {
        let volume = (x / VOL_W).clamp(0.0, 1.0);
        self.volume = volume;
        if self.muted && volume > 0.0 {
            self.muted = false;
            if let Some(player) = &self.player {
                player.set_muted(false);
            }
        }
        if let Some(player) = &self.player {
            player.set_volume(volume);
        }
    }

    pub fn on_volume_drag(&mut self, d: &mut Drag) {
        self.set_volume_from_x(d.x);
        // Save once the drag finishes instead of writing the settings file on every move.
        if matches!(d.phase, Phase::Up) {
            self.save_prefs();
        }
    }

    pub fn adjust_volume(&mut self, delta: f32) {
        self.set_volume_from_x((self.volume + delta).clamp(0.0, 1.0) * VOL_W);
        self.save_prefs();
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        if let Some(player) = &self.player {
            player.set_muted(self.muted);
        }
        self.save_prefs();
    }

    pub fn next_rand(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x
    }

    // ── Keyboard shortcuts ───────────────────────────────────────────────────

    pub fn handle_key(&mut self, event: &KeyEvent) -> bool {
        if event.mods.cmd || event.mods.ctrl || event.mods.alt {
            return false;
        }
        match &event.key {
            Key::Escape => {
                if self.account_menu {
                    self.account_menu = false;
                } else if !matches!(self.login, LoginState::Idle) {
                    self.cancel_login();
                } else if self.expanded {
                    self.toggle_expanded();
                } else {
                    return false;
                }
            }
            Key::Media(MediaKey::PlayPause) => self.toggle_play(),
            Key::Media(MediaKey::Play) => self.play_or_resume(),
            Key::Media(MediaKey::Pause) => self.pause(),
            Key::Media(MediaKey::Next | MediaKey::FastForward) => self.next_track(false),
            Key::Media(MediaKey::Previous | MediaKey::Rewind) => self.prev_track(),
            Key::Left => self.seek_by(-5.0),
            Key::Right => self.seek_by(5.0),
            Key::Up => self.adjust_volume(0.05),
            Key::Down => self.adjust_volume(-0.05),
            Key::Text(text) => match text.as_str() {
                " " => self.toggle_play(),
                "n" | "N" => self.next_track(false),
                "p" | "P" => self.prev_track(),
                "m" | "M" => self.toggle_mute(),
                "s" | "S" => self.toggle_shuffle(),
                "r" | "R" => self.cycle_repeat(),
                "v" | "V" => self.cycle_effect(event.mods.shift),
                "q" | "Q" => {
                    self.effect = match self.effect {
                        Effect::Cubic | Effect::Dots | Effect::Tracker => self.effect.step(false),
                        _ => Effect::Cubic,
                    };
                    self.save_prefs();
                }
                "f" | "F" => self.toggle_expanded(),
                "e" | "E" => self.toggle_playlist(),
                "=" | "+" => self.adjust_volume(0.05),
                "-" | "_" => self.adjust_volume(-0.05),
                "1" => {
                    self.set_tab(Tab::Search);
                }
                "2" => {
                    self.set_tab(Tab::Liked);
                }
                "3" => {
                    self.set_tab(Tab::Vibe);
                }
                _ => return false,
            },
            _ => return false,
        }
        true
    }
}

fn short_codec(codec: &str) -> String {
    let codec = codec.to_ascii_uppercase();
    match codec.as_str() {
        "AAC-MP4" | "AAC" => "AAC".into(),
        "HE-AAC-MP4" | "HE-AAC" => "HE-AAC".into(),
        "FLAC-MP4" | "FLAC" => "FLAC".into(),
        "MP3" => "MP3".into(),
        other => other.chars().take(7).collect(),
    }
}
