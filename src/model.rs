//! Plain data shared by the UI and the background Yandex Music worker.

use yamu::models::Track;

/// A track flattened for the playlist table and the deck.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackItem {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub cover_url: Option<String>,
}

impl TrackItem {
    pub fn from_yamu(track: &Track) -> Self {
        let title = track
            .title
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Untitled".to_owned());

        let artist = if track.artists.is_empty() {
            "Unknown artist".to_owned()
        } else {
            track
                .artists
                .iter()
                .filter_map(|a| a.name.as_deref())
                .filter(|s| !s.trim().is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let artist = if artist.is_empty() { "Unknown artist".to_owned() } else { artist };

        let album = track
            .albums
            .first()
            .and_then(|a| a.title.clone())
            .unwrap_or_default();

        let cover_url = track.cover_url("200x200").or_else(|| {
            track
                .albums
                .iter()
                .find_map(|album| album.cover_url("200x200"))
        });

        TrackItem {
            id: track.id.to_string(),
            title,
            artist,
            album,
            duration_ms: track.duration_ms.unwrap_or(0),
            cover_url,
        }
    }

    pub fn duration_secs(&self) -> f64 {
        self.duration_ms as f64 / 1000.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountInfo {
    pub name: String,
    pub uid: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Search,
    Liked,
    Vibe,
}

/// A selectable Rotor station preset shown on the My Vibe tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VibePreset {
    /// Widget/test key (`vibe-wave`, `vibe-work`, `vibe-mood-calm`, ...).
    pub key: &'static str,
    /// Yandex Rotor station kind (`user`, `mood`, `activity`).
    pub kind: &'static str,
    /// Yandex Rotor station tag (`onyourwave`, `calm`, `work-background`, ...).
    pub tag: &'static str,
    /// Short label on the Winamp-style metal button.
    pub label: &'static str,
    /// Official station name / one-line hint (aria description and station subtitle).
    pub hint: &'static str,
}

/// Personalized "Моя волна" — the hero action of the My Vibe tab.
pub const VIBE_HERO: VibePreset = VibePreset {
    key: "vibe-wave",
    kind: "user",
    tag: "onyourwave",
    label: "МОЯ ВОЛНА",
    hint: "Персональный поток",
};

/// Activity presets. The first row is the requested work / home / gym set (plus road trip);
/// "ДОМА" uses Yandex's `mood:relaxed` («Отдыхаю») station because Rotor has no `activity:home`.
pub const VIBE_ACTIVITIES: [VibePreset; 11] = [
    VibePreset { key: "vibe-work", kind: "activity", tag: "work-background", label: "НА РАБОТЕ", hint: "Работаю" },
    VibePreset { key: "vibe-home", kind: "mood", tag: "relaxed", label: "ДОМА", hint: "Отдыхаю" },
    VibePreset { key: "vibe-gym", kind: "activity", tag: "workout", label: "В ЗАЛЕ", hint: "Тренируюсь" },
    VibePreset { key: "vibe-road-trip", kind: "activity", tag: "road-trip", label: "В ДОРОГЕ", hint: "В дороге" },
    VibePreset { key: "vibe-driving", kind: "activity", tag: "driving", label: "ЗА РУЛЁМ", hint: "За рулём" },
    VibePreset { key: "vibe-focus", kind: "activity", tag: "study-background", label: "КОНЦЕНТРАЦИЯ", hint: "Для концентрации" },
    VibePreset { key: "vibe-party", kind: "activity", tag: "party", label: "ВЕЧЕРИНКА", hint: "Вечеринка" },
    VibePreset { key: "vibe-wakeup", kind: "activity", tag: "wake-up", label: "ПРОСЫПАЮСЬ", hint: "Просыпаюсь" },
    VibePreset { key: "vibe-run", kind: "activity", tag: "run", label: "БЕГ", hint: "Бег" },
    VibePreset { key: "vibe-sleep", kind: "activity", tag: "fall-asleep", label: "ЗАСЫПАЮ", hint: "Засыпаю" },
    VibePreset { key: "vibe-date", kind: "activity", tag: "romantic-date", label: "СВИДАНИЕ", hint: "Свидание" },
];

/// Mood presets — every Rotor `mood:*` station, with «Спокойное» first.
pub const VIBE_MOODS: [VibePreset; 18] = [
    VibePreset { key: "vibe-mood-calm", kind: "mood", tag: "calm", label: "СПОКОЙНОЕ", hint: "Спокойное" },
    VibePreset { key: "vibe-mood-happy", kind: "mood", tag: "happy", label: "РАДОСТНОЕ", hint: "Радостное" },
    VibePreset { key: "vibe-mood-energetic", kind: "mood", tag: "energetic", label: "ЭНЕРГИЧНОЕ", hint: "Энергичное" },
    VibePreset { key: "vibe-mood-dream", kind: "mood", tag: "dream", label: "МЕЧТАТЕЛЬНОЕ", hint: "Мечтательное" },
    VibePreset { key: "vibe-mood-sad", kind: "mood", tag: "sad", label: "ГРУСТНОЕ", hint: "Грустное" },
    VibePreset { key: "vibe-mood-beautiful", kind: "mood", tag: "beautiful", label: "КРАСИВОЕ", hint: "Красивое" },
    VibePreset { key: "vibe-mood-sentimental", kind: "mood", tag: "sentimental", label: "СЕНТИМЕНТАЛЬНОЕ", hint: "Сентиментальное" },
    VibePreset { key: "vibe-mood-summer", kind: "mood", tag: "summer", label: "ЛЕТО", hint: "Лето" },
    VibePreset { key: "vibe-mood-dark", kind: "mood", tag: "dark", label: "МРАЧНОЕ", hint: "Мрачное" },
    VibePreset { key: "vibe-mood-epic", kind: "mood", tag: "epic", label: "ЭПИЧНОЕ", hint: "Эпичное" },
    VibePreset { key: "vibe-mood-cool", kind: "mood", tag: "cool", label: "КРУТОЕ", hint: "Крутое" },
    VibePreset { key: "vibe-mood-relaxed", kind: "mood", tag: "relaxed", label: "ОТДЫХАЮ", hint: "Отдыхаю" },
    VibePreset { key: "vibe-mood-spring", kind: "mood", tag: "spring", label: "ВЕСЕННЕЕ", hint: "Весеннее" },
    VibePreset { key: "vibe-mood-autumn", kind: "mood", tag: "autumn", label: "ОСЕННЕЕ", hint: "Осеннее" },
    VibePreset { key: "vibe-mood-winter", kind: "mood", tag: "winter", label: "ЗИМНЕЕ", hint: "Зимнее" },
    VibePreset { key: "vibe-mood-haunting", kind: "mood", tag: "haunting", label: "МИСТИЧЕСКОЕ", hint: "Мистическое" },
    VibePreset { key: "vibe-mood-aggressive", kind: "mood", tag: "aggressive", label: "АГРЕССИВНОЕ", hint: "Агрессивное" },
    VibePreset { key: "vibe-mood-newyear", kind: "mood", tag: "newyear", label: "НОВЫЙ ГОД", hint: "Новый год" },
];

/// Finds the display metadata for a Rotor station, falling back to its tag.
pub fn vibe_meta(kind: &str, tag: &str) -> (String, String) {
    if kind == VIBE_HERO.kind && tag == VIBE_HERO.tag {
        return (VIBE_HERO.label.to_owned(), VIBE_HERO.hint.to_owned());
    }
    for preset in VIBE_ACTIVITIES.iter().chain(VIBE_MOODS.iter()) {
        if preset.kind == kind && preset.tag == tag {
            return (preset.label.to_owned(), preset.hint.to_owned());
        }
    }
    (tag.to_uppercase(), kind.to_owned())
}

/// An active Rotor station attached to the current playback queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveVibe {
    pub kind: String,
    pub tag: String,
    pub title: String,
    pub subtitle: String,
    /// First track ID of the last received portion; Rotor's `queue` parameter for the next
    /// portion. `None` means there is no continuation (offline demo or an exhausted station).
    pub queue_track: Option<String>,
}

/// My Vibe tab state: the active station, whether its picker or its playlist is shown, and
/// request bookkeeping for endless continuation.
#[derive(Clone, Debug, Default)]
pub struct VibeState {
    pub active: Option<ActiveVibe>,
    /// True while the station picker is shown (initial state or after pressing "СМЕНИТЬ").
    pub show_lobby: bool,
    /// A new station is being fetched.
    pub loading_start: bool,
    /// The next batch of the active station is being fetched.
    pub loading_more: bool,
    /// A track ended / "next" was pressed at the end of the loaded batch; play the first track
    /// of the next batch as soon as it arrives.
    pub pending_advance: bool,
    pub error: Option<String>,
}

impl VibeState {
    pub fn lobby() -> Self {
        VibeState { show_lobby: true, ..VibeState::default() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadState {
    Idle,
    Loading,
    Ready,
    Error(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountState {
    Checking,
    Guest,
    Authorized(AccountInfo),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoginState {
    Idle,
    Starting,
    Waiting { code: String, url: String, expires_in: u64 },
    Error(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayStatus {
    Idle,
    Loading,
    Playing,
    Paused,
    Stopped,
    Ended,
    Error(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::All => "ALL",
            Self::One => "ONE",
        }
    }

    pub fn active(self) -> bool {
        !matches!(self, Self::Off)
    }
}

/// Formats seconds as `M:SS` (or `MM:SS` past an hour), and negative/unknown values as `-:--`.
pub fn fmt_time(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "-:--".to_owned();
    }
    let total = seconds.floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Formats a duration in milliseconds as `M:SS`.
pub fn fmt_ms(ms: u64) -> String {
    if ms == 0 {
        "-:--".to_owned()
    } else {
        fmt_time(ms as f64 / 1000.0)
    }
}

/// Total runtime of a list, as `1H 42M` / `37M`.
pub fn fmt_total(tracks: &[TrackItem]) -> String {
    let secs: u64 = tracks.iter().map(|t| t.duration_ms / 1000).sum();
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    if h > 0 {
        format!("{h}H {m:02}M")
    } else {
        format!("{m}M")
    }
}

/// The offline fixture used by `--demo`, `--scene demo`, tests and first-look screenshots.
pub fn demo_tracks() -> Vec<TrackItem> {
    const ROWS: [(&str, &str, &str, u64); 12] = [
        ("One More Time", "Daft Punk", "Discovery", 320_000),
        ("Instant Crush", "Daft Punk, Julian Casablancas", "Random Access Memories", 337_000),
        ("Veridis Quo", "Daft Punk", "Discovery", 345_000),
        ("Something About Us", "Daft Punk", "Discovery", 232_000),
        ("Digital Love", "Daft Punk", "Discovery", 301_000),
        ("Harder, Better, Faster, Stronger", "Daft Punk", "Discovery", 224_000),
        ("Aerodynamic", "Daft Punk", "Discovery", 212_000),
        ("Around the World", "Daft Punk", "Homework", 429_000),
        ("Doin' It Right", "Daft Punk, Panda Bear", "Random Access Memories", 251_000),
        ("Get Lucky", "Daft Punk, Pharrell Williams, Nile Rodgers", "Random Access Memories", 369_000),
        ("Within", "Daft Punk", "Random Access Memories", 228_000),
        ("Touch", "Daft Punk, Paul Williams", "Random Access Memories", 498_000),
    ];
    ROWS.iter()
        .enumerate()
        .map(|(i, (title, artist, album, duration_ms))| TrackItem {
            id: format!("demo-{i}"),
            title: (*title).to_owned(),
            artist: (*artist).to_owned(),
            album: (*album).to_owned(),
            duration_ms: *duration_ms,
            cover_url: Some(format!("demo:{i}")),
        })
        .collect()
}

/// A second fixture for the Liked tab.
pub fn demo_liked() -> Vec<TrackItem> {
    const ROWS: [(&str, &str, &str, u64); 8] = [
        ("Nightcall", "Kavinsky", "OutRun", 258_000),
        ("Midnight City", "M83", "Hurry Up, We're Dreaming", 243_000),
        ("Resonance", "HOME", "Odyssey", 213_000),
        ("Blade Runner", "Vangelis", "Blade Runner", 212_000),
        ("Sunset", "The Midnight", "Endless Summer", 322_000),
        ("Turbo Killer", "Carpenter Brut", "TRILOGY", 242_000),
        ("Tech Noir", "GUNSHIP", "GUNSHIP", 357_000),
        ("A Real Hero", "College, Electric Youth", "Drive", 268_000),
    ];
    ROWS.iter()
        .enumerate()
        .map(|(i, (title, artist, album, duration_ms))| TrackItem {
            id: format!("demo-liked-{i}"),
            title: (*title).to_owned(),
            artist: (*artist).to_owned(),
            album: (*album).to_owned(),
            duration_ms: *duration_ms,
            cover_url: Some(format!("demo:{}", i + 12)),
        })
        .collect()
}
