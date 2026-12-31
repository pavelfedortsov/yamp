//! Winamp 2.91 "Base Skin" inspired visual language: slate-indigo chrome, raised 3D bevels,
//! phosphor-green LCD, classic playlist black/green/blue and metal transport buttons.
//! Colour values are sampled from the original classic base skin for reference.

use rune::{Color, Family, TextStyle};

pub const WIDTH: f32 = 460.0;
pub const HEIGHT: f32 = 740.0;

/// Playlist row geometry (`px(12)` inside the 442 pt window interior).
pub const COL_INDEX: f32 = 24.0;
pub const COL_TITLE: f32 = 190.0;
pub const COL_ARTIST: f32 = 136.0;
pub const COL_TIME: f32 = 44.0;
pub const COL_GAP: f32 = 8.0;

/// Widths of the deck sliders in points.
pub const SEEK_W: f32 = 348.0;
pub const VOL_W: f32 = 150.0;

/// Visualizer geometry: 32 columns of 10 LED blocks, coloured bottom-to-top with VISCOLOR.
pub const VIS_COLS: usize = 32;
pub const VIS_ROWS: usize = 10;

pub struct Pal {
    // Window chrome & bevels
    pub desktop: Color,
    pub win_border: Color,
    pub chrome: Color,
    pub chrome_light: Color,
    pub chrome_dark: Color,
    pub bevel_hi: Color,
    pub bevel_light: Color,
    pub bevel_shadow: Color,
    pub bevel_dark: Color,
    pub ink: Color,
    // Title bars
    pub title_top: Color,
    pub title_bottom: Color,
    pub title_text: Color,
    pub title_dim: Color,
    pub gold: Color,
    pub gold_light: Color,
    pub gold_dark: Color,
    // LCD
    pub lcd_bg: Color,
    pub lcd_green: Color,
    pub lcd_green_dim: Color,
    pub lcd_green_dark: Color,
    pub lcd_placeholder: Color,
    pub amber: Color,
    pub error_text: Color,
    pub indicator_label: Color,
    // Spectrum (Winamp VISCOLOR palette)
    pub vis_colors: [Color; VIS_ROWS],
    pub vis_unlit: Color,
    pub vis_grid: Color,
    // Classic raised buttons
    pub btn_face: Color,
    pub btn_face_hi: Color,
    pub btn_hover: Color,
    pub btn_pressed: Color,
    pub btn_hi_bright: Color,
    pub btn_shadow: Color,
    pub btn_dark: Color,
    pub btn_text: Color,
    pub led_on: Color,
    pub led_off: Color,
    // Playlist
    pub playlist_bg: Color,
    pub playlist_hover: Color,
    pub playlist_selected: Color,
    pub playlist_selected_hover: Color,
    pub playlist_text: Color,
    pub playlist_dim: Color,
    pub playlist_num: Color,
    pub playlist_current: Color,
    pub playlist_current_dim: Color,
    pub playlist_header: Color,
    pub playlist_line: Color,
    pub playlist_hint: Color,
    pub paragraph: Color,
    // Misc
    pub art_bg: Color,
    pub art_line: Color,
}

pub fn pal() -> Pal {
    Pal {
        desktop: Color::srgb(0x171724),
        win_border: Color::srgb(0x080810),
        chrome: Color::srgb(0x383859),
        chrome_light: Color::srgb(0x3c3c61),
        chrome_dark: Color::srgb(0x343455),
        bevel_hi: Color::srgb(0x7b8a9e),
        bevel_light: Color::srgb(0xadb4c4),
        bevel_shadow: Color::srgb(0x181829),
        bevel_dark: Color::srgb(0x0b0f16),
        ink: Color::srgb(0x141425),

        title_top: Color::srgb(0x353556),
        title_bottom: Color::srgb(0x25253c),
        title_text: Color::srgb(0xffffff),
        title_dim: Color::srgb(0xc4c4dc),
        gold: Color::srgb(0xecce7a),
        gold_light: Color::srgb(0xfff2b8),
        gold_dark: Color::srgb(0x86774d),

        lcd_bg: Color::srgb(0x000000),
        lcd_green: Color::srgb(0x00ff00),
        lcd_green_dim: Color::srgb(0x00c000),
        lcd_green_dark: Color::srgb(0x0a5a24),
        lcd_placeholder: Color::srgb(0x1a4a2a),
        amber: Color::srgb(0xffb000),
        error_text: Color::srgb(0xf07a6e),
        indicator_label: Color::srgb(0xadb4c4),

        vis_colors: [
            Color::srgb(0x18a810),
            Color::srgb(0x25b812),
            Color::srgb(0x39c814),
            Color::srgb(0x68d41a),
            Color::srgb(0xa8dd22),
            Color::srgb(0xd6d820),
            Color::srgb(0xe2b81c),
            Color::srgb(0xe09016),
            Color::srgb(0xe86010),
            Color::srgb(0xef3110),
        ],
        vis_unlit: Color::srgb(0x0b1420),
        vis_grid: Color::srgb(0x1f3850),

        btn_face: Color::srgb(0x7b8c9c),
        btn_face_hi: Color::srgb(0x9dadbd),
        btn_hover: Color::srgb(0x90a2b2),
        btn_pressed: Color::srgb(0x4a5a6b),
        btn_hi_bright: Color::srgb(0xefffff),
        btn_shadow: Color::srgb(0x4a5a6b),
        btn_dark: Color::srgb(0x080810),
        btn_text: Color::srgb(0x0c1018),
        led_on: Color::srgb(0x00e800),
        led_off: Color::srgb(0x114033),

        // Softer than the raw Base Skin black/#00ff00/blue so the playlist stays pleasant
        // for long sessions: lifted slate background, pastel phosphor green, muted steel blue.
        playlist_bg: Color::srgb(0x10151d),
        playlist_hover: Color::srgb(0x17212e),
        playlist_selected: Color::srgb(0x233d64),
        playlist_selected_hover: Color::srgb(0x2a4874),
        playlist_text: Color::srgb(0x74c78c),
        playlist_dim: Color::srgb(0x609b7f),
        playlist_num: Color::srgb(0x4c7b67),
        playlist_current: Color::srgb(0xf0f4fa),
        playlist_current_dim: Color::srgb(0xc2cfe0),
        playlist_header: Color::srgb(0x5f9f83),
        playlist_line: Color::srgb(0x202d3e),
        playlist_hint: Color::srgb(0x517e6d),
        paragraph: Color::srgb(0xb5c0ce),

        art_bg: Color::srgb(0x000000),
        art_line: Color::srgb(0x162438),
    }
}

/// Classic Winamp UI font: tiny Arial-style bitmap sans, backed by the system Arial face.
pub const fn ui(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).lh(size + 2.5)
}

/// Seven-segment LCD digits for the deck clock (DSEG7 Classic Bold).
pub const fn dseg(size: f32) -> TextStyle {
    TextStyle::new(size, 700.0)
        .family(Family::Named("DSEG7 Classic"))
        .lh(size + 2.0)
}
