//! YAMP — a minimal Winamp-style Yandex Music player.
//!
//! * UI: Rune (https://github.com/anomalyco/rune), a native GPU-rendered Rust UI framework.
//! * Music API: `yamu` (https://github.com/okhsunrog/yamu), an unofficial async Rust client for
//!   the Yandex Music API, with OAuth Device Flow and signed `get-file-info` downloads.
//!
//! Run:            cargo run
//! Offline demo:   cargo run -- --demo
//! Snapshot:       cargo run -- --scene demo --snap screenshots/preview.png --scale 2

#![forbid(unsafe_code)]

mod analyzer;
mod graphics;
mod model;
mod settings;
mod state;
mod theme;
mod view;
mod visualizer;
mod worker;

use rune::{App, AppSpec, ColorScheme, Key, KeyEvent, Titlebar, Tx, Waker};

use crate::model::Tab;
use crate::state::State;
use crate::theme::{HEIGHT, WIDTH};

const DSEG7: &[u8] = include_bytes!("../assets/fonts/DSEG7Classic-Bold.ttf");
const FONTS: &[&[u8]] = &[DSEG7];

fn setup(s: &mut State, waker: Waker) {
    s.setup(waker);
}

fn poll(s: &mut State, t: f64, tx: &mut Tx) -> bool {
    s.poll(t, tx)
}

fn on_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    // Global shortcuts only when no modifier is held; typing in the search field never reaches
    // this hook for keys the field consumes.
    if !event.mods.cmd && !event.mods.ctrl && !event.mods.alt {
        let fullscreen = s.fullscreen.get();
        if fullscreen && matches!(event.key, Key::Escape) {
            s.set_fullscreen(tx, false);
            return true;
        }
        if let Key::Text(text) = &event.key {
            match text.as_str() {
                "f" | "F" if event.mods.shift || fullscreen => {
                    s.set_fullscreen(tx, !fullscreen);
                    return true;
                }
                "e" | "E" | "1" | "2" | "3" | "/" | "l" | "L" if fullscreen => return true,
                "/" => {
                    s.set_tab(Tab::Search);
                    s.sync_window_size(tx);
                    tx.focus("search", false);
                    return true;
                }
                "l" | "L" => {
                    if !s.is_authorized() {
                        s.start_login();
                        s.sync_window_size(tx);
                    }
                    return true;
                }
                _ => {}
            }
        }
    }
    let was_expanded = s.expanded;
    let handled = s.handle_key(event);
    s.sync_window_size(tx);
    if s.expanded != was_expanded {
        tx.instant();
    }
    handled
}

fn app_spec() -> AppSpec<State> {
    AppSpec {
        scenes: &[
            ("default", |_| {}),
            ("demo", |s| *s = State::demo_scene()),
            ("liked", |s| *s = State::liked_scene()),
            ("login", |s| *s = State::login_scene()),
            ("guest", |s| *s = State::guest_scene()),
            ("vibe", |s| *s = State::vibe_scene()),
            ("vibe-station", |s| *s = State::vibe_station_scene()),
            ("vibe-guest", |s| {
                *s = State::guest_scene();
                s.set_tab(Tab::Vibe);
            }),
            ("menu", |s| {
                *s = State::demo_scene();
                s.account_menu = true;
            }),
        ],
        fonts: FONTS,
        // Classic Winamp uses tiny Arial bitmap text; system Arial Bold/Regular covers Latin
        // and Cyrillic. Rune's embedded sans remains as the fallback when Arial is absent.
        families: ("Arial", "Arial"),
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        min_size: Some((WIDTH, HEIGHT)),
        ..AppSpec::new("YAMP — Yandex Music", (WIDTH, HEIGHT), State::new, view::view)
    }
}

/// Custom titlebar: Rune draws the view under a transparent macOS titlebar so the native
/// traffic lights sit inside our Winamp title strip instead of in a separate native bar.
/// Top-left of the close button (12, 13) centres the 14 pt lights on the 24 pt strip
/// (root 6 pt margin + 2 pt window frame + 12 pt half-strip = y 20).
fn titlebar() -> Titlebar {
    Titlebar::new(24.0).traffic_lights(12.0, 13.0)
}

fn app() -> App<State> {
    App::new(app_spec())
        .prewarm_shaders([visualizer::SHADER.clone()])
        .media_keys()
        .color_scheme(ColorScheme::Dark)
        .titlebar(titlebar())
}

fn main() {
    app().run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Key, KeyEvent, Runtime};

    const DT: f64 = 1.0 / 60.0;

    fn runtime_with(state: State) -> Runtime<State> {
        // `with_state` bypasses `State::new()` and its live worker: demo states make `setup` a
        // no-op, so tests never touch the network or open a browser.
        let mut rt = App::new(app_spec())
            .media_keys()
            .titlebar(titlebar())
            .with_state(state)
            .headless_runtime((WIDTH, HEIGHT), Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    fn demo_runtime() -> Runtime<State> {
        runtime_with(State::demo_scene())
    }

    #[test]
    fn demo_scene_renders_deck_playlist_and_cover_art() {
        let rt = demo_runtime();
        assert!(rt.find("deck").is_some());
        assert!(rt.find("playlist").is_some());
        assert!(rt.find("play").is_some());
        assert!(rt.find("pause").is_some());
        assert!(rt.find("stop").is_some());
        assert!(rt.find("seek").is_some());
        assert!(rt.find("row-search-0").is_some());
        assert_eq!(rt.state.queue.len(), 12);
        assert_eq!(rt.state.current_track().unwrap().title, "Veridis Quo");
        assert!(!rt.state.covers.is_empty(), "demo covers should be generated");
        // Playback fixture starts in the middle of track 3.
        assert_eq!(rt.state.position().floor() as i64, 162);
    }

    #[test]
    fn clicking_a_row_plays_that_track_and_toggles_on_second_click() {
        let mut rt = demo_runtime();
        rt.click("row-search-4");
        rt.frame(DT);
        assert_eq!(rt.state.current_track().unwrap().title, "Digital Love");
        assert_eq!(rt.state.play_state, crate::model::PlayStatus::Playing);
        assert_eq!(rt.state.position(), 0.0);

        rt.click("row-search-4");
        rt.frame(DT);
        assert_eq!(rt.state.play_state, crate::model::PlayStatus::Paused);

        rt.click("play");
        rt.frame(DT);
        assert_eq!(rt.state.play_state, crate::model::PlayStatus::Playing);
    }

    #[test]
    fn transport_buttons_and_shortcuts_work_offline() {
        let mut rt = demo_runtime();

        rt.click("next");
        rt.frame(DT);
        assert_eq!(rt.state.current, Some(3));
        assert_eq!(rt.state.current_track().unwrap().title, "Something About Us");

        rt.click("prev");
        rt.frame(DT);
        assert_eq!(rt.state.current, Some(2));

        rt.click("shuffle");
        rt.frame(DT);
        assert!(rt.state.shuffle);

        // The demo fixture starts with REP ALL; one press advances to ONE.
        rt.click("repeat");
        rt.frame(DT);
        assert_eq!(rt.state.repeat, crate::model::RepeatMode::One);

        rt.click("mute");
        rt.frame(DT);
        assert!(rt.state.muted);

        // Classic PAUSE and STOP buttons are separate transport controls.
        rt.click("pause");
        rt.frame(DT);
        assert_eq!(rt.state.play_state, crate::model::PlayStatus::Paused);
        rt.click("play");
        rt.frame(DT);
        assert_eq!(rt.state.play_state, crate::model::PlayStatus::Playing);
        rt.click("stop");
        rt.frame(DT);
        assert_eq!(rt.state.play_state, crate::model::PlayStatus::Stopped);
        assert_eq!(rt.state.position(), 0.0);
        rt.click("play");
        rt.frame(DT);
        assert_eq!(rt.state.play_state, crate::model::PlayStatus::Playing);

        // Space toggles playback through the AppSpec::on_key hook when nothing is focused.
        rt.key(KeyEvent::from(Key::Text(" ".to_owned())));
        rt.frame(DT);
        assert_eq!(rt.state.play_state, crate::model::PlayStatus::Paused);
        rt.key(KeyEvent::from(Key::Text(" ".to_owned())));
        rt.frame(DT);
        assert_eq!(rt.state.play_state, crate::model::PlayStatus::Playing);
        rt.click("pause");
        rt.frame(DT);

        rt.key(KeyEvent::from(Key::Right));
        rt.frame(DT);
        assert!((rt.state.position() - 5.0).abs() < 0.01, "Right seeks +5 s from the start");
    }

    #[test]
    fn repeat_cycle_visits_all_modes() {
        let mut rt = demo_runtime();
        let start = rt.state.repeat;
        for _ in 0..3 {
            rt.click("repeat");
            rt.frame(DT);
        }
        assert_eq!(rt.state.repeat, start);
    }

    #[test]
    fn fullscreen_keeps_transport_and_restores_folded_deck() {
        let mut rt = demo_runtime();
        rt.click("playlist-toggle");
        rt.frame(DT);
        rt.click("fx-expand");
        rt.frame(DT);
        let mut shortcut = KeyEvent::from(Key::Text("F".into()));
        shortcut.mods.shift = true;
        rt.key(shortcut);
        rt.frame(DT);
        assert!(rt.take_full_screen_request().is_some());
        rt.set_full_screen(true);
        rt.frame(DT);
        assert!(rt.find("fullscreen-spectrum").is_some());
        assert!(rt.find("deck").is_none());
        assert!(rt.find("playlist-toggle").is_none());
        rt.key(KeyEvent::from(Key::Text("v".into())));
        rt.frame(DT);
        assert_eq!(rt.state.effect, visualizer::Effect::Aurora);
        rt.click("fullscreen-spectrum");
        rt.frame(DT);
        assert_eq!(rt.state.effect, visualizer::Effect::Prism);
        assert!(rt.take_full_screen_request().is_none());
        assert!(rt.state.fullscreen.get() && rt.state.is_playing());
        rt.key(KeyEvent::from(Key::Text(" ".into())));
        rt.frame(DT);
        assert!(!rt.state.is_playing());
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(DT);
        assert!(rt.take_full_screen_request().is_some());
        rt.set_full_screen(false);
        rt.frame(DT);
        assert!(rt.state.expanded && rt.state.playlist_collapsed);
        assert!(rt.find("deck").is_some());
        assert!(rt.find("playlist-toggle").is_some());
    }

    #[test]
    fn visualizer_switches_in_both_sizes_without_changing_transport() {
        use crate::visualizer::{Effect, frame};
        let mut rt = demo_runtime();
        let current = rt.state.current;
        let before = frame(&rt.state);
        assert!(before.bands[0].iter().any(|v| *v > 0.1));
        rt.click("spectrum");
        rt.frame(DT);
        assert_eq!(rt.state.effect, Effect::Aurora);
        rt.click("fx-prev");
        rt.frame(DT);
        assert_eq!(rt.state.effect, Effect::Classic);
        rt.click("fx-expand");
        rt.frame(DT);
        assert!(rt.state.expanded);
        for expected in Effect::ALL.into_iter().skip(1).chain([Effect::Classic]) {
            rt.click("fx-next");
            rt.frame(DT);
            assert_eq!(rt.state.effect, expected);
        }
        rt.key(KeyEvent::from(Key::Text("v".into())));
        rt.frame(DT);
        assert_eq!(rt.state.effect, Effect::Aurora);
        let mut previous = KeyEvent::from(Key::Text("V".into()));
        previous.mods.shift = true;
        rt.key(previous);
        rt.frame(DT);
        assert_eq!(rt.state.effect, Effect::Classic);
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(DT);
        assert!(!rt.state.expanded);
        assert_eq!(rt.state.current, current);
        assert_eq!(rt.state.position(), before.time);
        assert!(rt.state.is_playing());
        rt.click("pause");
        rt.frame(DT);
        assert_eq!(frame(&rt.state).bands, before.bands);
        rt.click("stop");
        rt.frame(DT);
        assert!(frame(&rt.state).bands.iter().flatten().all(|v| *v == 0.0));
    }

    #[test]
    fn q_cycles_cubic_modes_in_fullscreen() {
        use visualizer::Effect::*;
        let mut rt = demo_runtime();
        rt.set_full_screen(true);
        rt.frame(DT);
        for mode in [Cubic, Dots, Tracker, Phase, Cubic] {
            rt.key(KeyEvent::from(Key::Text("q".into())));
            rt.frame(DT);
            assert_eq!(rt.state.effect, mode);
            assert!(rt.find("fullscreen-spectrum").is_some());
        }
    }

    #[test]
    fn player_drives_spectrum_texture_even_when_muted_and_seeking_on_pause() {
        use crate::worker::{AudioReady, Event};
        use std::time::{Duration, Instant};
        let path = analyzer::tests::tone_file("deck");
        let mut rt = demo_runtime();
        // Setup ran in demo mode. Feed the local fixture through the real AudioDone
        // path without ever creating a network worker or opening a profile.
        rt.state.demo = false;
        rt.state.muted = true;
        let (tx, rx) = std::sync::mpsc::channel();
        rt.state.evt_rx = Some(rx);
        tx.send(Event::AudioDone {
            seq: rt.state.play_seq,
            track_id: rt.state.current_track().unwrap().id.clone(),
            result: Ok(AudioReady {
                path: path.clone(),
                preview: false,
                quality: "test".into(),
                codec: "pcm".into(),
                bitrate: 706,
            }),
        }).unwrap();
        let wait_for_band = |rt: &mut Runtime<State>, range: std::ops::Range<usize>| {
            // Rune's first headless read probes the file synchronously on macOS.
            let deadline = Instant::now() + Duration::from_secs(10);
            while Instant::now() < deadline {
                rt.frame(DT);
                if let Some((_, _, rgba)) = rt.state.spectrum_pixels.to_rgba()
                    && range.clone().any(|i| rgba[4 * i + 3] > 160)
                {
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panic!("no signal in {range:?}, player: {:?}", rt.state.play_state);
        };
        wait_for_band(&mut rt, 0..8);
        rt.state.pause();
        rt.state.seek_to(1.5);
        wait_for_band(&mut rt, 24..32);
        assert_eq!(rt.state.play_state, model::PlayStatus::Paused);
        // Changing modes on pause must upload the new traces at the same timestamp.
        rt.state.effect = visualizer::Effect::Tracker;
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            rt.frame(DT);
            let (_, _, rgba) = rt.state.spectrum_pixels.to_rgba().unwrap();
            let rows = rgba.as_chunks::<{ analyzer::WAVE_POINTS * 4 }>().0;
            if rows[analyzer::HISTORY + 2..].iter().any(|row| {
                row[analyzer::TRACE * 4..].as_chunks::<4>().0.iter().any(|p| p[3] > 64)
            }) {
                break;
            }
            assert!(Instant::now() < deadline, "no tracker signal on pause");
            std::thread::sleep(Duration::from_millis(5));
        }
        rt.state.stop();
        assert!(visualizer::frame(&rt.state).bands[0].iter().all(|v| *v == 0.0));
        drop(rt);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn liked_guest_shows_sign_in_panel_and_switches_tabs() {
        let mut rt = runtime_with(State::guest_scene());
        assert_eq!(rt.state.tab, Tab::Liked);
        assert!(rt.find("sign-in").is_some());
        assert!(rt.find("row-liked-0").is_none());

        // The Search tab still holds the offline fixture and rows are playable.
        rt.click("tab-search");
        rt.frame(DT);
        assert_eq!(rt.state.tab, Tab::Search);
        assert!(rt.find("row-search-0").is_some());
    }

    #[test]
    fn login_scene_renders_device_code() {
        let mut rt = runtime_with(State::login_scene());
        assert!(rt.find("login-open").is_some());
        assert!(rt.find("login-cancel").is_some());
        // Cancelling the dialog returns to the sign-in prompt without touching the network.
        rt.click("login-cancel");
        rt.frame(DT);
        assert!(rt.find("sign-in").is_some());

        // Escape also dismisses an in-progress sign-in dialog.
        rt.click("sign-in");
        rt.frame(DT);
        assert!(rt.state.login_waiting());
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(DT);
        assert!(matches!(rt.state.login, crate::model::LoginState::Idle));
    }

    #[test]
    fn account_menu_opens_and_signs_out() {
        let mut rt = demo_runtime();
        rt.click("account-chip");
        rt.frame(DT);
        assert!(rt.state.account_menu);
        assert!(rt.find("account-menu").is_some());
        rt.click("account-signout");
        rt.frame(DT);
        assert!(!rt.state.account_menu);
        assert!(matches!(rt.state.account, crate::model::AccountState::Guest));
        assert!(rt.find("sign-in").is_some(), "Liked tab shows connect panel after sign out");
    }

    /// Full guest pipeline with the real worker, Yandex Music API, cover decoding and Rune's
    /// audio player reading the downloaded preview in headless mode.
    /// Run with: `cargo test --bin yamp -- --ignored live_guest_end_to_end`
    #[test]
    #[ignore = "hits the real Yandex Music API"]
    fn live_guest_end_to_end_with_real_worker_and_audio_player() {
        use crate::model::{AccountState, LoadState, PlayStatus};
        use std::time::{Duration, Instant};

        // No `with_state`: this starts State::new() and let setup() spawn the real worker.
        let mut rt = App::new(app_spec())
            .media_keys()
            .titlebar(titlebar())
            .headless_runtime((WIDTH, HEIGHT), Env::new(true, 1.0));
        rt.frame(0.0);

        let deadline = Instant::now() + Duration::from_secs(25);
        while Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(30));
            rt.frame(0.03);
            if rt.state.search_state == LoadState::Ready && !rt.state.search_results.is_empty() {
                break;
            }
        }
        // Without a saved profile this runs as a guest (30-second smart preview); when a `yamu`
        // profile is present the same pipeline restores the account and plays the full track.
        let mut guest = rt.state.account == AccountState::Guest;
        assert!(
            matches!(rt.state.search_state, LoadState::Ready),
            "search did not finish: {:?}",
            rt.state.search_state
        );
        assert!(!rt.state.search_results.is_empty(), "search returned no tracks");
        let first_title = rt.state.search_results[0].title.clone();

        rt.click("row-search-0");
        rt.frame(0.03);
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(30));
            rt.frame(0.03);
            if matches!(rt.state.play_state, PlayStatus::Playing | PlayStatus::Error(_)) {
                break;
            }
        }
        assert!(
            matches!(rt.state.play_state, PlayStatus::Playing),
            "expected Playing, got {:?}",
            rt.state.play_state
        );
        if rt.state.account != AccountState::Guest {
            guest = false;
        }
        let player = rt.state.player.clone().expect("Rune Player should be attached");
        let duration = player.duration().expect("headless media probe reads the downloaded MP3");
        assert!(duration > 3.0, "track duration looks too short: {duration}");
        eprintln!(
            "live e2e OK ({}): {first_title} — {:.1}s, {} ({})",
            if guest { "guest preview" } else { "signed in" },
            duration,
            rt.state.quality_label,
            if rt.state.is_preview { "preview" } else { "full track" }
        );

        let cover_url = rt.state.current_track().unwrap().cover_url.clone().unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline && !rt.state.covers.contains_key(&cover_url) {
            std::thread::sleep(Duration::from_millis(30));
            rt.frame(0.03);
        }
        assert!(rt.state.covers.contains_key(&cover_url), "cover art decoded into Pixels");
    }

    #[test]
    fn typing_in_search_loads_suggestions_and_clears_results() {
        let mut guest = State::guest_scene();
        guest.set_tab(Tab::Search);
        let mut rt = runtime_with(guest);

        // Clear button resets the field and returns to the suggestion empty state.
        rt.click("search-clear");
        rt.frame(DT);
        assert!(rt.state.query.text.is_empty());
        assert!(rt.state.search_results.is_empty());
        assert!(rt.find("suggest-Daft Punk").is_some());

        // Suggestion chips replace the query and re-run the (offline stubbed) search.
        rt.click("suggest-Daft Punk");
        rt.frame(DT);
        assert_eq!(rt.state.query.text, "Daft Punk");
    }

    #[test]
    fn folding_playlist_keeps_transport_and_restores_tabs() {
        let mut rt = demo_runtime();
        let current = rt.state.current;
        rt.click("playlist-toggle");
        rt.frame(DT);
        assert!(rt.state.playlist_collapsed);
        assert!(rt.find("playlist").is_none());
        assert!(rt.find("search").is_none());
        assert!(rt.find("playlist-toggle").is_some());
        rt.click("fx-expand");
        rt.frame(DT);
        assert!(rt.state.expanded && rt.state.playlist_collapsed);
        assert_eq!(rt.state.current, current);
        assert!(rt.state.is_playing());
        rt.click("next");
        rt.frame(DT);
        assert_ne!(rt.state.current, current);
        rt.click("playlist-toggle");
        rt.frame(DT);
        assert!(rt.find("row-search-0").is_some());
        rt.key(KeyEvent::from(Key::Text("e".into())));
        rt.frame(DT);
        assert!(rt.state.playlist_collapsed);
        rt.key(KeyEvent::from(Key::Text("3".into())));
        rt.frame(DT);
        assert!(rt.find("vibe-wave").is_some());
        assert!(!rt.state.playlist_collapsed);
    }

    #[test]
    fn playback_choices_persist_and_restore() {
        use crate::model::RepeatMode;
        let path = std::env::temp_dir()
            .join(format!("yamp-prefs-test-{}/settings.json", std::process::id()));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());

        let mut s = State::demo_scene();
        s.prefs_path = Some(path.clone());
        let mut rt = runtime_with(s);

        rt.click("shuffle");
        rt.frame(DT);
        // The demo fixture starts with REP ALL; one press advances to ONE.
        rt.click("repeat");
        rt.frame(DT);
        rt.click("tab-liked");
        rt.frame(DT);
        rt.click("fx-prev");
        rt.frame(DT);
        rt.click("fx-expand");
        rt.frame(DT);
        rt.state.adjust_volume(0.1);
        rt.frame(DT);
        rt.click("mute");
        rt.frame(DT);
        rt.click("playlist-toggle");
        rt.frame(DT);

        assert!(rt.state.shuffle);
        assert_eq!(rt.state.repeat, RepeatMode::One);
        assert_eq!(rt.state.tab, Tab::Liked);
        assert!(rt.state.muted);
        assert!((rt.state.volume - 0.88).abs() < 1e-4);

        // Every choice is written as soon as it changes — no exit hook required.
        let saved = crate::settings::load_from(&path);
        assert!(saved.shuffle);
        assert_eq!(saved.repeat, RepeatMode::One);
        assert_eq!(saved.tab, Tab::Liked);
        assert_eq!(saved.effect, visualizer::Effect::Noel);
        assert!(saved.expanded);
        assert!(saved.playlist_collapsed);
        assert!(saved.muted);
        assert!((saved.volume - 0.88).abs() < 1e-4);

        // A fresh state restores exactly those choices.
        let mut restored = State::demo_scene();
        restored.apply_prefs(&saved);
        assert!(restored.shuffle);
        assert_eq!(restored.repeat, RepeatMode::One);
        assert_eq!(restored.tab, Tab::Liked);
        assert_eq!(restored.effect, saved.effect);
        assert!(restored.expanded);
        assert!(restored.playlist_collapsed);
        assert!(restored.muted);
        assert!((restored.volume - 0.88).abs() < 1e-4);

        // States without a prefs path (demo fixtures, tests, headless runs) never touch disk.
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
        let mut scratch = State::demo_scene();
        assert!(scratch.prefs_path.is_none());
        scratch.volume = 0.5;
        scratch.adjust_volume(0.1);
        scratch.toggle_shuffle();
        scratch.toggle_mute();
        scratch.set_tab(Tab::Vibe);
        assert!(!path.exists());
        assert!((scratch.volume - 0.6).abs() < 1e-4);
    }

    #[test]
    fn vibe_lobby_offers_moods_and_activities_then_starts_a_station() {
        let mut rt = runtime_with(State::vibe_scene());
        assert_eq!(rt.state.tab, Tab::Vibe);
        for key in [
            "vibe-wave",
            "vibe-work",
            "vibe-home",
            "vibe-gym",
            "vibe-road-trip",
            "vibe-sleep",
            "vibe-mood-calm",
            "vibe-mood-happy",
            "vibe-mood-energetic",
            "vibe-mood-dream",
            "vibe-mood-sad",
            "vibe-mood-sentimental",
            "vibe-mood-newyear",
        ] {
            assert!(rt.find(key).is_some(), "missing preset {key}");
        }
        assert!(rt.find("row-vibe-0").is_none(), "the lobby has no track list yet");

        // "В зале" starts the workout station (offline demo fixture).
        rt.click("vibe-gym");
        rt.frame(DT);
        let active = rt.state.vibe.active.clone().expect("active station");
        assert_eq!((active.kind.as_str(), active.tag.as_str()), ("activity", "workout"));
        assert!(!rt.state.vibe.show_lobby);
        assert_eq!(rt.state.queue_source, Tab::Vibe);
        assert_eq!(rt.state.play_state, crate::model::PlayStatus::Playing);
        assert_eq!(rt.state.current, Some(0));
        assert!(!rt.state.vibe_tracks.is_empty());
        assert!(rt.find("row-vibe-0").is_some());
        assert!(rt.find("vibe-change").is_some());

        // Clicking a row plays that track from the station queue.
        rt.click("row-vibe-3");
        rt.frame(DT);
        assert_eq!(rt.state.current, Some(3));
        assert_eq!(rt.state.current_track().unwrap().id, rt.state.vibe_tracks[3].id);

        // "СМЕНИТЬ" returns to the picker; "Спокойное" switches to the calm mood station.
        rt.click("vibe-change");
        rt.frame(DT);
        assert!(rt.state.vibe.show_lobby);
        assert!(rt.find("vibe-mood-calm").is_some());
        rt.click("vibe-mood-calm");
        rt.frame(DT);
        let active = rt.state.vibe.active.clone().expect("active station");
        assert_eq!((active.kind.as_str(), active.tag.as_str()), ("mood", "calm"));
        assert_eq!((active.title.as_str(), active.subtitle.as_str()), ("СПОКОЙНОЕ", "Спокойное"));
        assert_eq!(rt.state.play_state, crate::model::PlayStatus::Playing);
        assert_eq!(rt.state.current, Some(0));

        // The offline station loops instead of stopping at the end of the loaded portion.
        let last = rt.state.vibe_tracks.len() - 1;
        rt.state.current = Some(last);
        rt.state.next_track(false);
        rt.frame(DT);
        assert_eq!(rt.state.current, Some(0));
        assert_eq!(rt.state.play_state, crate::model::PlayStatus::Playing);
    }

    #[test]
    fn vibe_station_scene_renders_playlist_and_context_controls() {
        let mut rt = runtime_with(State::vibe_station_scene());
        assert_eq!(rt.state.tab, Tab::Vibe);
        assert!(rt.find("vibe-station").is_some());
        assert!(rt.find("vibe-change").is_some());
        assert!(rt.find("list-header").is_some());
        assert!(rt.find("row-vibe-0").is_some());
        // The fixture starts playing "Midnight City" (row 2 of the station).
        assert_eq!(rt.state.current_track().unwrap().title, "Midnight City");
        rt.click("row-vibe-0");
        rt.frame(DT);
        assert_eq!(rt.state.current, Some(0));
        assert_eq!(rt.state.current_track().unwrap().title, "Nightcall");
    }

    #[test]
    fn vibe_guest_is_prompted_to_sign_in_and_key_3_opens_the_tab() {
        let mut guest = State::guest_scene();
        guest.set_tab(Tab::Search);
        let mut rt = runtime_with(guest);
        rt.key(KeyEvent::from(Key::Text("3".to_owned())));
        rt.frame(DT);
        assert_eq!(rt.state.tab, Tab::Vibe);
        assert!(rt.find("vibe-sign-in").is_some());
        assert!(rt.find("vibe-wave").is_none(), "presets need a signed-in account");
        rt.click("vibe-sign-in");
        rt.frame(DT);
        assert!(rt.state.login_waiting());
        assert_eq!(rt.state.tab, Tab::Vibe, "device-code panel stays on the Vibe tab");
        assert!(rt.find("login-copy").is_some());
    }

    /// Full My Vibe pipeline with the real worker and Yandex Rotor: restore the stored account,
    /// start «Моя волна», play a track, then jump to the last loaded track and verify the next
    /// portion is prefetched and appended.
    /// Run with: `cargo test --bin yamp -- --ignored live_vibe --nocapture`
    #[test]
    #[ignore = "hits the real Yandex Music API with a signed-in account"]
    fn live_vibe_station_plays_and_extends() {
        use crate::model::{PlayStatus, VIBE_HERO};
        use std::time::{Duration, Instant};

        let mut rt = App::new(app_spec())
            .media_keys()
            .titlebar(titlebar())
            .headless_runtime((WIDTH, HEIGHT), Env::new(true, 1.0));
        rt.frame(0.0);

        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline && !rt.state.is_authorized() {
            std::thread::sleep(Duration::from_millis(30));
            rt.frame(0.03);
        }
        assert!(
            rt.state.is_authorized(),
            "requires a saved yamu profile or YANDEX_MUSIC_TOKEN: {:?}",
            rt.state.account
        );

        rt.click("tab-vibe");
        rt.frame(0.03);
        assert!(rt.find(VIBE_HERO.key).is_some(), "Vibe lobby renders the hero action");
        rt.click(VIBE_HERO.key);
        rt.frame(0.03);

        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(30));
            rt.frame(0.03);
            if matches!(rt.state.play_state, PlayStatus::Playing | PlayStatus::Error(_)) {
                break;
            }
        }
        assert!(
            matches!(rt.state.play_state, PlayStatus::Playing),
            "station track did not play: {:?}",
            rt.state.play_state
        );
        assert_eq!(rt.state.queue_source, Tab::Vibe);
        let first_len = rt.state.vibe_tracks.len();
        let first_title = rt.state.current_track().unwrap().title.clone();
        eprintln!("live vibe OK: «{first_title}» playing, {first_len} tracks loaded");

        // Jump to the last loaded track: start_current prefetches the next Rotor portion.
        rt.state.current = Some(first_len - 1);
        rt.state.start_current();
        rt.frame(0.03);
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline && rt.state.vibe_tracks.len() <= first_len {
            std::thread::sleep(Duration::from_millis(30));
            rt.frame(0.03);
        }
        assert!(
            rt.state.vibe_tracks.len() > first_len,
            "Rotor continuation did not append fresh tracks (len {first_len})"
        );
        assert_eq!(rt.state.queue.len(), rt.state.vibe_tracks.len(), "playback queue stays in sync");
        eprintln!(
            "live vibe continuation OK: {} -> {} tracks",
            first_len,
            rt.state.vibe_tracks.len()
        );
    }
}
