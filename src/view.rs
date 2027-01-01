//! YAMP interface — Winamp 2.91 "Base Skin" edition.
//!
//! Two stacked classic windows on a dark desktop:
//!   main window     — beveled title bar, LCD (cover, green ticker, 7-segment clock, kbps/kHz
//!                     readouts, VISCOLOR spectrum), volume/toggles, grooved seek bar and the
//!                     five classic transport buttons
//!   playlist window — "YAMP PLAYLIST" title bar, Search/Liked/My Vibe LCD toggles, search field
//!                     or station controls, playlist with classic soft green/white/blue rows,
//!                     LCD status readout

use rune::{
    Align, Color, Cursor, Cx, El, ScrollSpec, Shadow, Shape, SurfaceFit, Tx, canvas, col, el, row,
    spacer, text, text_input,
};

use crate::graphics::{
    logo_bolt, next_icon, note_icon, pause_icon, play_icon, prev_icon, search_icon, speaker_icon,
    stop_icon,
};
use crate::model::{
    AccountState, LoadState, LoginState, PlayStatus, RepeatMode, Tab, TrackItem, VIBE_ACTIVITIES,
    VIBE_HERO, VIBE_MOODS, VibePreset, fmt_ms, fmt_time, fmt_total,
};
use crate::state::State;
use crate::visualizer;
use crate::theme::{
    COL_ARTIST, COL_GAP, COL_INDEX, COL_TIME, COL_TITLE, Pal, SEEK_W, VOL_W, dseg, pal, ui,
};

const ROW_H: f32 = 32.0;
const COVER: f32 = 114.0;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    // Keep single-key Winamp shortcuts working after mouse clicks: toolbar buttons stay
    // keyboard-reachable (Tab/AT), but pointer presses never park focus on them.
    cx.keyboard_focus_only();
    s.fullscreen.set(cx.is_full_screen());
    let p = pal();
    let display = visualizer::display(s, &p, cx.shader_status(&visualizer::SHADER));
    if s.fullscreen.get() {
        return display
            .key("fullscreen-spectrum")
            .w_full().h_full()
            .role("button").label(format!("Visualization: {}. Next effect", s.effect.name()))
            .focusable(true)
            .on_press(|s: &mut State| s.cycle_effect(false));
    }
    s.remember_window_size(cx.window_size());
    // Leading space occupied by the native macOS traffic lights drawn inside our title strip
    // (0 in full screen, on other platforms, or in tests without a custom titlebar).
    let traffic_inset = cx.titlebar_inset();
    let spectrum = display
        .key("spectrum")
        .role("button")
        .label(format!("Visualization: {}. Next effect", s.effect.name()))
        .focusable(true)
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut State| s.cycle_effect(false))
        .w_full()
        .h(if s.expanded { 170.0 } else { 44.0 });
    let mut root = col()
        .w_full()
        .h_full()
        // During restoration the OS can report the old, folded viewport for one frame.
        .min_h(if s.playlist_collapsed { 0.0 } else { crate::theme::HEIGHT })
        .fill(p.desktop)
        .px(6.0)
        .py(6.0)
        .gap(6.0)
        .child(main_window(s, &p, traffic_inset, spectrum))
        .child(playlist_window(s, &p));

    if s.account_menu && s.is_authorized() {
        root = root.child(account_menu(s, &p));
    }
    root
}

// ─────────────────────────────────────────────────────────────────────────────
// Classic chrome primitives
// ─────────────────────────────────────────────────────────────────────────────

/// Window frame: 1px dark outline, 1px bright top/left bevel, 1px dark bottom/right bevel.
fn window_frame(p: &Pal) -> El {
    col()
        .fill(p.chrome)
        .gradient(p.chrome_light, p.chrome_dark)
        .border(1.0, p.win_border)
        .box_shadow(Shadow {
            x: 1.0,
            y: 1.0,
            blur: 0.0,
            spread: 0.0,
            color: p.bevel_light,
            inset: true,
        })
        .box_shadow(Shadow {
            x: -1.0,
            y: -1.0,
            blur: 0.0,
            spread: 0.0,
            color: p.bevel_shadow,
            inset: true,
        })
        .px(1.0).py(1.0)
}

/// Classic raised metal button face (Winamp cbuttons / pledit buttons).
fn raised(e: El, p: &Pal) -> El {
    e.fill(p.btn_face)
        .border(1.0, p.btn_dark)
        .box_shadow(Shadow {
            x: 1.0,
            y: 1.0,
            blur: 0.0,
            spread: 0.0,
            color: p.btn_hi_bright,
            inset: true,
        })
        .box_shadow(Shadow {
            x: 2.0,
            y: 2.0,
            blur: 0.0,
            spread: 0.0,
            color: p.btn_face_hi,
            inset: true,
        })
        .box_shadow(Shadow {
            x: -1.0,
            y: -1.0,
            blur: 0.0,
            spread: 0.0,
            color: p.btn_shadow,
            inset: true,
        })
        .box_shadow(Shadow {
            x: -2.0,
            y: -2.0,
            blur: 0.0,
            spread: 0.0,
            color: p.btn_face_hi,
            inset: true,
        })
}

/// Recessed black LCD / field bezel.
fn sunken(e: El, p: &Pal) -> El {
    e.fill(p.lcd_bg)
        .border(1.0, p.win_border)
        .box_shadow(Shadow {
            x: 1.0,
            y: 1.0,
            blur: 0.0,
            spread: 0.0,
            color: p.bevel_hi,
            inset: true,
        })
        .box_shadow(Shadow {
            x: -1.0,
            y: -1.0,
            blur: 0.0,
            spread: 0.0,
            color: p.bevel_light,
            inset: true,
        })
}

/// Recessed display inside the playlist window (lifted slate instead of pure black).
fn sunken_playlist(e: El, p: &Pal) -> El {
    sunken(e, p).fill(p.playlist_bg)
}

fn led(color: Color, p: &Pal, size: f32) -> El {
    el().size(size, size)
        .fill(color)
        .border(1.0, p.bevel_dark)
}

fn gold_rail(p: &Pal) -> El {
    el().grow(1.0)
        .h(5.0)
        .radius(2.5)
        .fill(p.gold)
        .gradient(p.gold_light, p.gold)
        .border(1.0, p.gold_dark)
}

/// Three-slot metallic slider thumb, like posbar.bmp / volume.bmp.
fn slider_thumb(x: f32, y: f32, w: f32, h: f32, p: &Pal) -> El {
    let bar_h = (h - 8.0).max(4.0);
    let grips = row()
        .gap(1.2)
        .center_y()
        .child(el().size(1.2, bar_h).fill(Color::srgb(0x4a4a66)))
        .child(el().size(1.2, bar_h).fill(Color::srgb(0x4a4a66)))
        .child(el().size(1.2, bar_h).fill(Color::srgb(0x4a4a66)));
    el().absolute(x, y)
        .size(w, h)
        .center()
        .fill(Color::srgb(0xc8c5d3))
        .gradient(Color::srgb(0xf0eef8), Color::srgb(0x9a9ab0))
        .border(1.0, p.btn_dark)
        .box_shadow(Shadow {
            x: 1.0,
            y: 1.0,
            blur: 0.0,
            spread: 0.0,
            color: Color::WHITE,
            inset: true,
        })
        .box_shadow(Shadow {
            x: -1.0,
            y: -1.0,
            blur: 0.0,
            spread: 0.0,
            color: Color::srgb(0x6a6a82),
            inset: true,
        })
        .child(grips)
}

// ─────────────────────────────────────────────────────────────────────────────
// Main window
// ─────────────────────────────────────────────────────────────────────────────

fn main_window(s: &State, p: &Pal, traffic_inset: f32, spectrum: El) -> El {
    window_frame(p)
        .key("main-window")
        .w_full()
        .child(main_titlebar(s, p, traffic_inset))
        .child(deck(s, p, spectrum))
}

fn main_titlebar(s: &State, p: &Pal, traffic_inset: f32) -> El {
    // The title strip's box starts 8 pt from the window's left edge (6 pt desktop margin +
    // 2 pt chrome frame). Keep the lightning bolt and gold rails clear of the traffic lights.
    let left_pad = if traffic_inset > 0.0 {
        (traffic_inset - 8.0 + 4.0).max(5.0)
    } else {
        5.0
    };
    let (led_color, label) = match &s.account {
        AccountState::Checking => (p.amber, "CHECKING".to_owned()),
        AccountState::Guest => (p.amber, s.account_label()),
        AccountState::Authorized(info) => (p.led_on, info.name.to_uppercase()),
    };
    let label = truncate_chars(&label, 12, true);

    let chip = raised(
        el().key("account-chip")
            .role("button")
            .label(if s.is_authorized() {
                format!("Account: {label}. Open account menu")
            } else {
                "Sign in to Yandex Music".to_owned()
            })
            .focusable(true)
            .cursor(Cursor::Pointer)
            .h(17.0)
            .px(5.0)
            .gap(4.0)
            .center_y()
            .hover_fill(p.btn_hover)
            .press_fill(p.btn_pressed)
            .press_offset(0.5, 1.0)
            .on_press(|s: &mut State| s.toggle_account_menu()),
        p,
    )
    .child(led(led_color, p, 5.0))
    .child(
        text(label)
            .font(ui(8.0, 700.0).tracking(0.4))
            .color(p.btn_text),
    );

    row()
        .key("titlebar")
        .w_full()
        .h(24.0)
        .pl(left_pad)
        .pr(5.0)
        .gap(5.0)
        .center_y()
        .gradient(p.title_top, p.title_bottom)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.win_border)
        .window_drag()
        .child(logo_bolt(p.gold, 12.0))
        .child(gold_rail(p))
        .child(
            text("YAMP")
                .font(ui(11.5, 700.0).tracking(1.0))
                .color(p.title_text),
        )
        .child(
            text("YANDEX MUSIC")
                .font(ui(7.5, 700.0).tracking(0.8))
                .color(p.title_dim),
        )
        .child(gold_rail(p))
        .child(chip.no_window_drag())
}

fn deck(s: &State, p: &Pal, spectrum: El) -> El {
    col()
        .key("deck")
        .w_full()
        .px(6.0)
        .pt(4.0)
        .pb(6.0)
        .gap(4.0)
        .child(lcd(s, p, spectrum))
        .child(sliders_row(s, p))
        .child(seek_row(s, p))
        .child(controls(s, p))
}

fn lcd(s: &State, p: &Pal, spectrum: El) -> El {
    let track = s.current_track();
    let active = track.is_some();
    let shown = s.position();

    let title = match track {
        Some(track) => track.title.to_uppercase(),
        None => "YAMP READY".to_owned(),
    };
    let (artist, artist_color) = match track {
        Some(track) => match &s.play_state {
            PlayStatus::Error(error) => (error.to_uppercase(), p.error_text),
            _ => (track.artist.to_uppercase(), p.lcd_green_dim),
        },
        None => (
            "SEARCH YANDEX MUSIC OR OPEN LIKED TO BEGIN".to_owned(),
            p.lcd_green_dark,
        ),
    };
    let time_text = if active { fmt_time(shown) } else { "0:00".to_owned() };
    let time_color = if active { p.lcd_green } else { p.lcd_green_dark };

    let top_row = row()
        .w_full()
        .h(26.0)
        .gap(8.0)
        .center_y()
        .child(
            text(title)
                .font(ui(16.0, 700.0).tracking(0.3))
                .color(if active { p.lcd_green } else { p.lcd_green_dim })
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(text(time_text).font(dseg(22.0)).color(time_color));

    let artist_row = text(artist)
        .font(ui(10.0, 700.0).tracking(0.45))
        .color(artist_color)
        .w_full()
        .truncate();

    let (status, status_color) = status_short(s, p);
    let bitrate = bitrate_digits(&s.quality_label);
    let indicators = row()
        .w_full()
        .h(15.0)
        .gap(4.0)
        .center_y()
        .child(
            text(status)
                .font(ui(8.5, 700.0).tracking(0.45))
                .color(status_color),
        )
        .child(el().w(4.0))
        .child(lcd_readout(&bitrate, p))
        .child(
            text("kbps")
                .font(ui(8.5, 700.0))
                .color(p.indicator_label),
        )
        .child(el().w(3.0))
        .child(lcd_readout("44", p))
        .child(
            text("kHz")
                .font(ui(8.5, 700.0))
                .color(p.indicator_label),
        )
        .child(spacer())
        .child(
            text(if s.is_preview { "PREVIEW" } else { "STEREO" })
                .font(ui(8.5, 700.0).tracking(0.4))
                .color(if s.quality_label.is_empty() {
                    Color::srgb(0x445062)
                } else {
                    p.amber
                }),
        );

    let info = col()
        .key("lcd-info")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .gap(1.0)
        .child(top_row)
        .child(artist_row)
        .child(indicators);

    let cover = if s.expanded { 64.0 } else { COVER };
    let header = row()
        .w_full()
        .h(cover)
        .gap(10.0)
        .child(art_box(s, p).size(cover, cover));
    let lcd = sunken(col().key("lcd").w_full(), p).px(8.0).py(8.0);
    if s.expanded {
        lcd.h(260.0).gap(8.0).child(header.child(info)).child(spectrum)
    } else {
        lcd.h(132.0).child(header.child(info.child(spacer()).child(spectrum)))
    }
}

fn lcd_readout(value: &str, p: &Pal) -> El {
    el().h(14.0)
        .px(3.0)
        .center()
        .fill(Color::srgb(0x030305))
        .border(1.0, Color::srgb(0x2e3c4c))
        .child(text(value).font(ui(9.0, 700.0)).color(p.amber))
}

fn art_box(s: &State, p: &Pal) -> El {
    let mut art = el()
        .key("cover")
        .w_full()
        .h_full()
        .fill(p.art_bg)
        .a11y_hidden();

    let cover = s
        .current_track()
        .and_then(|track| track.cover_url.as_ref())
        .and_then(|url| s.covers.get(url));
    if let Some(pixels) = cover {
        art = art.pixels_fit(pixels, SurfaceFit::Fill);
    } else {
        let waiting = s
            .current_track()
            .and_then(|track| track.cover_url.as_ref())
            .is_some_and(|url| s.cover_requested.contains(url));
        let note_color = if waiting { p.lcd_green_dim } else { p.lcd_placeholder };
        art = art.child(
            el()
                .w_full()
                .h_full()
                .center()
                .child(
                    canvas(placeholder_stripes(p.art_line))
                        .absolute(0.0, 0.0)
                        .w_full()
                        .h_full(),
                )
                .child(note_icon(note_color, 28.0)),
        );
    }

    el().key("cover-frame")
        .fill(p.win_border)
        .px(1.0).py(1.0)
        .child(art)
}

fn placeholder_stripes(color: Color) -> Shape {
    // Lines x + y = c clipped to the 100×100 artwork box (no negative coordinates: the canvas
    // does not clip strokes that leave its view box).
    let mut shape = Shape::new().view_box(100.0, 100.0);
    for k in 0..10 {
        let c = 10.0 + k as f32 * 20.0;
        let (a, b) = if c <= 100.0 {
            ([0.0, c], [c, 0.0])
        } else {
            ([c - 100.0, 100.0], [100.0, c - 100.0])
        };
        shape = shape.line(a, b, 1.0, rune::LineCap::Butt, color);
    }
    shape
}

fn status_short(s: &State, p: &Pal) -> (String, Color) {
    if !s.has_track() {
        return ("READY".to_owned(), Color::srgb(0x3e6a52));
    }
    match &s.play_state {
        PlayStatus::Loading => {
            let dots = ".".repeat(s.spin_phase.max(1) as usize);
            (format!("BUFFERING{dots}"), p.amber)
        }
        PlayStatus::Playing => ("PLAYING".to_owned(), p.lcd_green),
        PlayStatus::Paused => ("PAUSED".to_owned(), p.amber),
        PlayStatus::Stopped => ("STOPPED".to_owned(), p.lcd_green_dim),
        PlayStatus::Ended => ("END".to_owned(), p.lcd_green_dim),
        PlayStatus::Error(_) => ("ERROR".to_owned(), p.error_text),
        PlayStatus::Idle => ("READY".to_owned(), p.lcd_green_dim),
    }
}

fn bitrate_digits(label: &str) -> String {
    let digits: String = label.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        "--".to_owned()
    } else {
        digits.chars().take(4).collect()
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Sliders, toggles, transport
// ─────────────────────────────────────────────────────────────────────────────

fn sliders_row(s: &State, p: &Pal) -> El {
    let mute = raised(
        el().key("mute")
            .role("button")
            .label(if s.muted { "Unmute" } else { "Mute" })
            .a11y_selected(s.muted)
            .focusable(true)
            .cursor(Cursor::Pointer)
            .size(24.0, 22.0)
            .center()
            .hover_fill(p.btn_hover)
            .press_fill(p.btn_pressed)
            .press_offset(0.5, 1.0)
            .on_press(|s: &mut State| s.toggle_mute()),
        p,
    )
    .child(speaker_icon(s.muted, p.btn_text, 13.0));

    let shuffle = classic_toggle(
        "shuffle",
        "SHUFFLE",
        if s.shuffle { "Shuffle on" } else { "Shuffle off" },
        s.shuffle,
        86.0,
        p,
        |s| s.toggle_shuffle(),
    );

    let repeat_label = match s.repeat {
        RepeatMode::Off | RepeatMode::All => "REPEAT",
        RepeatMode::One => "REPEAT 1",
    };
    let repeat_aria = format!("Repeat {}", s.repeat.short().to_lowercase());
    let repeat = classic_toggle(
        "repeat",
        repeat_label,
        &repeat_aria,
        s.repeat.active(),
        92.0,
        p,
        |s| s.cycle_repeat(),
    );

    row()
        .key("sliders")
        .w_full()
        .h(28.0)
        .gap(6.0)
        .center_y()
        .child(mute)
        .child(volume_slider(s, p))
        .child(spacer())
        .child(shuffle)
        .child(el().w(2.0))
        .child(repeat)
}

fn classic_toggle(
    key: &'static str,
    label: &str,
    aria: &str,
    active: bool,
    width: f32,
    p: &Pal,
    action: fn(&mut State),
) -> El {
    raised(
        el().key(key)
            .role("button")
            .label(aria.to_owned())
            .a11y_selected(active)
            .focusable(true)
            .cursor(Cursor::Pointer)
            .w(width)
            .h(23.0)
            .px(7.0)
            .gap(5.0)
            .center_y()
            .hover_fill(p.btn_hover)
            .press_fill(p.btn_pressed)
            .press_offset(0.5, 1.0)
            .on_press(move |s: &mut State| action(s)),
        p,
    )
    .child(led(if active { p.led_on } else { p.led_off }, p, 5.0))
    .child(
        text(label)
            .font(ui(8.2, 700.0).tracking(0.45))
            .color(p.btn_text),
    )
}

fn volume_color(t: f32) -> Color {
    // VISCOLOR-style volume ramp: green at low levels, yellow around half, orange near 80%,
    // red at maximum — as on the original volume.bmp bar.
    let stops: [(f32, Color); 5] = [
        (0.00, Color::srgb(0x18b010)),
        (0.30, Color::srgb(0x7ad61a)),
        (0.52, Color::srgb(0xd2d820)),
        (0.72, Color::srgb(0xe8a018)),
        (1.00, Color::srgb(0xef3110)),
    ];
    let t = t.clamp(0.0, 1.0);
    for pair in stops.windows(2) {
        let (a_t, a_c) = pair[0];
        let (b_t, b_c) = pair[1];
        if t <= b_t {
            let k = ((t - a_t) / (b_t - a_t)).clamp(0.0, 1.0);
            return a_c.mix(b_c, k);
        }
    }
    stops[stops.len() - 1].1
}

fn volume_gradient_shape(level: f32, full_w: f32, h: f32) -> Shape {
    let lit_w = ((full_w - 4.0) * level.clamp(0.0, 1.0)).max(1.0);
    let bands = 28usize;
    let bw = lit_w / bands as f32;
    let mut shape = Shape::new().view_box(lit_w + 0.5, h);
    for i in 0..bands {
        let t = ((i as f32 + 0.5) / bands as f32) * level.clamp(0.0, 1.0);
        shape = shape.rect([i as f32 * bw, 0.0, bw + 0.45, h], volume_color(t));
    }
    shape
}

fn volume_slider(s: &State, p: &Pal) -> El {
    let level = if s.muted { 0.0 } else { s.volume.clamp(0.0, 1.0) };
    let knob_x = (level * (VOL_W - 10.0)).clamp(0.0, VOL_W - 10.0);
    let lit_w = ((VOL_W - 4.0) * level).max(0.0);

    let mut slider = el()
        .key("volume")
        .role("slider")
        .label("Volume")
        .a11y_value(format!("{:.0}%", s.volume * 100.0))
        .w(VOL_W)
        .h(20.0)
        .cursor(Cursor::Pointer)
        .on_drag(|s: &mut State, d, _| s.on_volume_drag(d))
        .child(
            el().absolute(0.0, 5.0)
                .w(VOL_W)
                .h(10.0)
                .fill(Color::srgb(0x20203a))
                .border(1.0, p.bevel_dark)
                .box_shadow(Shadow {
                    x: 1.0,
                    y: 1.0,
                    blur: 0.0,
                    spread: 0.0,
                    color: p.bevel_shadow,
                    inset: true,
                })
                .box_shadow(Shadow {
                    x: -1.0,
                    y: -1.0,
                    blur: 0.0,
                    spread: 0.0,
                    color: p.chrome_light,
                    inset: true,
                }),
        );

    if level > 0.002 {
        slider = slider.child(
            canvas(volume_gradient_shape(level, VOL_W, 6.5))
                .absolute(2.0, 6.75)
                .w(lit_w)
                .h(6.5)
                .a11y_hidden(),
        );
    }
    slider.child(slider_thumb(knob_x, 2.0, 10.0, 16.0, p))
}

fn seek_row(s: &State, p: &Pal) -> El {
    let shown = s.position();
    let duration = s.duration();
    let progress = s.progress();
    let active = s.has_track();

    let mut seek = el()
        .key("seek")
        .role("slider")
        .label("Playback position")
        .a11y_value(format!("{} of {}", fmt_time(shown), fmt_time(duration)))
        .w(SEEK_W)
        .h(20.0)
        .cursor(Cursor::Pointer)
        .on_drag(|s: &mut State, d, _| s.on_seek_drag(d))
        .child(
            el().absolute(0.0, 5.0)
                .w(SEEK_W)
                .h(10.0)
                .fill(Color::srgb(0x22223a))
                .border(1.0, p.bevel_dark)
                .box_shadow(Shadow {
                    x: 1.0,
                    y: 1.0,
                    blur: 0.0,
                    spread: 0.0,
                    color: p.bevel_shadow,
                    inset: true,
                })
                .box_shadow(Shadow {
                    x: -1.0,
                    y: -1.0,
                    blur: 0.0,
                    spread: 0.0,
                    color: p.chrome_light,
                    inset: true,
                }),
        );
    if active {
        let knob_x = (progress * (SEEK_W - 11.0)).clamp(0.0, SEEK_W - 11.0);
        seek = seek.child(slider_thumb(knob_x, 1.0, 11.0, 18.0, p));
    }

    row()
        .key("seek-row")
        .w_full()
        .h(24.0)
        .gap(6.0)
        .center_y()
        .child(
            text(fmt_time(if active { shown } else { -1.0 }))
                .w(36.0)
                .align(Align::End)
                .font(ui(10.0, 700.0))
                .color(p.ink),
        )
        .child(seek)
        .child(
            text(fmt_time(if active { duration } else { -1.0 }))
                .w(36.0)
                .align(Align::Start)
                .font(ui(10.0, 700.0))
                .color(p.ink),
        )
}

fn controls(s: &State, p: &Pal) -> El {
    row()
        .key("controls")
        .w_full()
        .h(34.0)
        .gap(4.0)
        .center_y()
        .child(flat_button(
            "prev",
            "Previous track",
            prev_icon(p.btn_text, 14.0),
            p,
            |s| s.prev_track(),
        ))
        .child(flat_button(
            "play",
            "Play",
            play_icon(p.btn_text, 14.0),
            p,
            |s| s.play_or_resume(),
        ))
        .child(flat_button(
            "pause",
            "Pause",
            pause_icon(p.btn_text, 14.0),
            p,
            |s| s.pause(),
        ))
        .child(flat_button(
            "stop",
            "Stop",
            stop_icon(p.btn_text, 13.0),
            p,
            |s| s.stop(),
        ))
        .child(flat_button(
            "next",
            "Next track",
            next_icon(p.btn_text, 14.0),
            p,
            |s| s.next_track(false),
        ))
        .child(spacer())
        .child(effect_controls(s, p))
        .child(logo_bolt(p.gold, 24.0))
}

fn effect_controls(s: &State, p: &Pal) -> El {
    let arrow = |reverse: bool| {
        let (key, hint, path) = if reverse {
            ("fx-prev", "Previous effect (Shift+V)", "M8 2 L3 6 L8 10 Z")
        } else {
            ("fx-next", "Next effect (V)", "M4 2 L9 6 L4 10 Z")
        };
        let icon = canvas(Shape::new().view_box(12.0, 12.0).fill_svg(path, p.btn_text))
            .size(12.0, 12.0).a11y_hidden();
        raised(
            el().key(key)
                .role("button").label(hint).help(hint)
                .focusable(true).cursor(Cursor::Pointer)
                .size(20.0, 24.0).center()
                .hover_fill(p.btn_hover).press_fill(p.btn_pressed)
                .press_offset(0.5, 1.0)
                .on_press(move |s: &mut State| s.cycle_effect(reverse)),
            p,
        ).child(icon)
    };
    let name = s.effect.name().to_ascii_uppercase();
    let display = sunken(
        row().key("fx-name").role("button")
            .label(format!("Effect: {name}. Next effect (V)"))
            .help("Next (V) · Previous (Shift+V) · Cubic (Q) · Fullscreen (Shift+F)")
            .focusable(true).cursor(Cursor::Pointer)
            .size(78.0, 24.0).gap(6.0).center()
            .on_press(|s: &mut State| s.cycle_effect(false)),
        p,
    )
    .child(text("FX").font(ui(8.0, 700.0)).color(p.amber))
    .child(text(name).font(ui(9.0, 700.0).tracking(0.4)).color(p.lcd_green));
    let (hint, path) = if s.expanded {
        ("Collapse visualizer (F)", "M1 6 H6 V1 M10 1 V6 H15 M1 10 H6 V15 M10 15 V10 H15")
    } else {
        ("Expand visualizer (F)", "M2 7 V2 H7 M9 2 H14 V7 M2 9 V14 H7 M9 14 H14 V9")
    };
    let icon = Shape::new().view_box(16.0, 16.0)
        .stroke_svg(path, 2.0, rune::LineCap::Butt, p.btn_text);
    let expand = raised(
        el().key("fx-expand")
            .role("button").label(hint).help(hint)
            .focusable(true).cursor(Cursor::Pointer)
            .size(26.0, 24.0).center()
            .hover_fill(p.btn_hover).press_fill(p.btn_pressed)
            .press_offset(0.5, 1.0)
            .on_press(|s: &mut State, tx: &mut Tx| {
                tx.instant();
                s.toggle_expanded();
                s.sync_window_size(tx);
            }),
        p,
    )
    .child(canvas(icon).size(14.0, 14.0).a11y_hidden());
    row().gap(2.0).center_y().child(arrow(true)).child(display).child(arrow(false))
        .child(el().w(2.0)).child(expand)
}

fn flat_button(
    key: &'static str,
    aria: &str,
    icon: El,
    p: &Pal,
    action: fn(&mut State),
) -> El {
    raised(
        el().key(key)
            .role("button")
            .label(aria)
            .focusable(true)
            .cursor(Cursor::Pointer)
            .size(42.0, 28.0)
            .center()
            .hover_fill(p.btn_hover)
            .press_fill(p.btn_pressed)
            .press_offset(0.5, 1.0)
            .on_press(move |s: &mut State| action(s)),
        p,
    )
    .child(icon)
}

// ─────────────────────────────────────────────────────────────────────────────
// Playlist window
// ─────────────────────────────────────────────────────────────────────────────

fn playlist_window(s: &State, p: &Pal) -> El {
    let frame = window_frame(p)
        .key("playlist-window")
        .w_full()
        .child(playlist_titlebar(s.playlist_collapsed, p));
    if s.playlist_collapsed {
        return frame.h(28.0);
    }
    frame
        .grow(1.0)
        .min_h(0.0)
        .child(
            col()
                .key("playlist")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(tabs_row(s, p))
                .child(context_row(s, p))
                .child(list_panel(s, p))
                .child(footer(s, p)),
        )
}

fn playlist_titlebar(collapsed: bool, p: &Pal) -> El {
    let hint = if collapsed { "Show playlist (E)" } else { "Collapse playlist (E)" };
    let mut glyph = Shape::new().view_box(10.0, 10.0)
        .rect([0.0, 4.0, 10.0, 2.0], p.btn_text);
    if collapsed {
        glyph = glyph.rect([4.0, 0.0, 2.0, 10.0], p.btn_text);
    }
    let toggle = raised(
        el().key("playlist-toggle")
            .role("button").label(hint).help(hint)
            .focusable(true).cursor(Cursor::Pointer)
            .size(19.0, 17.0).center()
            .hover_fill(p.btn_hover).press_fill(p.btn_pressed)
            .press_offset(0.5, 1.0)
            .on_press(|s: &mut State, tx: &mut Tx| {
                s.toggle_playlist();
                s.sync_window_size(tx);
            }),
        p,
    ).child(canvas(glyph).size(10.0, 10.0).a11y_hidden());
    row()
        .key("playlist-title")
        .w_full()
        .h(24.0)
        .px(5.0)
        .gap(6.0)
        .center_y()
        .gradient(p.title_top, p.title_bottom)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.win_border)
        .window_drag()
        .child(el().w(19.0).child(logo_bolt(p.gold, 11.0)))
        .child(gold_rail(p))
        .child(
            text("YAMP PLAYLIST")
                .font(ui(10.5, 700.0).tracking(1.0))
                .color(p.title_text),
        )
        .child(gold_rail(p))
        .child(toggle.no_window_drag())
}

fn tabs_row(s: &State, p: &Pal) -> El {
    let tab_button = |tab: Tab, label: &'static str, key: &'static str, count: &str| -> El {
        let active = s.tab == tab;
        raised(
            el().key(key)
                .role("tab")
                .label(format!("{label} tab"))
                .a11y_selected(active)
                .focusable(true)
                .cursor(Cursor::Pointer)
                .h(23.0)
                .px(8.0)
                .gap(5.0)
                .center_y()
                .hover_fill(p.btn_hover)
                .press_fill(p.btn_pressed)
                .press_offset(0.5, 1.0)
                .on_press(move |s: &mut State| s.set_tab(tab)),
            p,
        )
        .child(led(if active { p.led_on } else { p.led_off }, p, 5.0))
        .child(
            text(label)
                .font(ui(8.5, 700.0).tracking(0.55))
                .color(p.btn_text),
        )
        .child(
            text(count)
                .font(ui(8.5, 700.0))
                .color(Color::srgb(0x33465a)),
        )
    };

    let right_label = match s.tab {
        Tab::Search => "TRACK SEARCH",
        Tab::Liked => "YOUR LIBRARY",
        Tab::Vibe => "MOODS & ACTIVITY",
    };

    row()
        .key("tabs")
        .w_full()
        .h(32.0)
        .px(6.0)
        .gap(5.0)
        .center_y()
        .child(tab_button(Tab::Search, "SEARCH", "tab-search", &format!("{:02}", s.search_results.len())))
        .child(tab_button(Tab::Liked, "LIKED", "tab-liked", &format!("{:02}", s.liked.len())))
        .child(tab_button(Tab::Vibe, "MY VIBE", "tab-vibe", "∞"))
        .child(spacer())
        .child(
            text(right_label)
                .font(ui(8.5, 700.0).tracking(0.7))
                .color(p.ink),
        )
}

fn context_row(s: &State, p: &Pal) -> El {
    let inner = match s.tab {
        Tab::Search => search_row(s, p),
        Tab::Liked => liked_context(s, p),
        Tab::Vibe => vibe_context(s, p),
    };
    el().w_full()
        .h(38.0)
        .px(6.0)
        .py(6.0)
        .child(inner)
}

fn search_row(s: &State, p: &Pal) -> El {
    let field = sunken_playlist(
        text_input(&s.query, ui(12.0, 700.0))
            .key("search")
            .label("Search Yandex Music")
            .single_line()
            .placeholder("Search tracks, artists…", p.playlist_num)
            .color(p.playlist_text)
            .w_full()
            .h(26.0)
            .pl(22.0)
            .pr(6.0)
            .align_y(Align::Center)
            .focus_border(p.bevel_light)
            .on_edit(|s: &mut State| &mut s.query)
            .on_submit(|s: &mut State, tx: &mut Tx| {
                s.submit_search();
                tx.blur();
            }),
        p,
    );

    let wrap = el()
        .key("search-wrap")
        .h(26.0)
        .w_full()
        .child(field)
        .child(search_icon(p.playlist_header, 12.0).absolute(6.0, 7.0));

    let loading_search = s.search_state == LoadState::Loading;
    let go_label = if loading_search {
        ".".repeat(s.spin_phase.max(1) as usize)
    } else {
        "GO".to_owned()
    };
    let go = raised(
        el().key("search-go")
            .role("button")
            .label("Search")
            .focusable(true)
            .cursor(Cursor::Pointer)
            .w(42.0)
            .h(26.0)
            .center()
            .hover_fill(p.btn_hover)
            .press_fill(p.btn_pressed)
            .press_offset(0.5, 1.0)
            .on_press(|s: &mut State, tx: &mut Tx| {
                s.submit_search();
                tx.blur();
            }),
        p,
    )
    .child(
        text(go_label)
            .font(ui(8.5, 700.0).tracking(0.5))
            .color(if loading_search { Color::srgb(0x7a3a00) } else { p.btn_text }),
    );

    let mut input_row = row()
        .w_full()
        .h(26.0)
        .gap(5.0)
        .center_y()
        .child(el().key("search-input-slot").grow(1.0).min_w(0.0).h(26.0).child(wrap));

    if !s.query.text.is_empty() {
        let clear = raised(
            el().key("search-clear")
                .role("button")
                .label("Clear search")
                .focusable(true)
                .cursor(Cursor::Pointer)
                .size(26.0, 26.0)
                .center()
                .hover_fill(p.btn_hover)
                .press_fill(p.btn_pressed)
                .press_offset(0.5, 1.0)
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.query.replace_text("");
                    s.debounce_query.clear();
                    s.debounce_due = None;
                    s.search_seq += 1;
                    s.search_results.clear();
                    s.search_state = LoadState::Idle;
                    s.last_query.clear();
                    tx.focus("search", false);
                }),
            p,
        )
        .child(text("X").font(ui(8.0, 700.0)).color(p.btn_text));
        input_row = input_row.child(clear);
    }

    input_row.child(go)
}

fn liked_context(s: &State, p: &Pal) -> El {
    match &s.account {
        AccountState::Authorized(info) => {
            let display = sunken_playlist(el().key("liked-user").h(26.0).grow(1.0).min_w(0.0), p)
                .px(6.0)
                .gap(5.0)
                .center_y()
                .child(led(p.led_on, p, 5.0))
                .child(
                    text("SIGNED IN //")
                        .font(ui(8.5, 700.0).tracking(0.5))
                        .color(p.playlist_header),
                )
                .child(
                    text(truncate_chars(&info.name, 22, false))
                        .font(ui(10.0, 700.0))
                        .color(p.playlist_text)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                );

            let refresh = plain_button("liked-refresh", "REFRESH", "Refresh Liked tracks", 58.0, p, |s| {
                s.request_liked()
            });

            row()
                .w_full()
                .h(26.0)
                .gap(5.0)
                .center_y()
                .child(display)
                .child(refresh)
        }
        _ => {
            let (led_color, label, color) = match &s.login {
                LoginState::Waiting { .. } => (p.amber, "WAITING FOR CONFIRMATION", p.amber),
                LoginState::Starting => (p.amber, "REQUESTING CODE", p.amber),
                LoginState::Error(_) => (p.error_text, "SIGN-IN ERROR", p.error_text),
                LoginState::Idle => (p.amber, "GUEST PREVIEW MODE", p.amber),
            };
            row()
                .w_full()
                .h(26.0)
                .center_y()
                .child(
                    sunken_playlist(el().w_full().h(26.0), p)
                        .px(6.0)
                        .gap(6.0)
                        .center_y()
                        .child(led(led_color, p, 5.0))
                        .child(
                            text(label)
                                .font(ui(8.5, 700.0).tracking(0.55))
                                .color(color),
                        )
                        .child(spacer())
                        .child(
                            text("30-SEC PREVIEWS")
                                .font(ui(8.0, 700.0).tracking(0.4))
                                .color(p.playlist_header),
                        ),
                )
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// My Vibe — Yandex Rotor station picker and endless station view
// ─────────────────────────────────────────────────────────────────────────────

fn vibe_context(s: &State, p: &Pal) -> El {
    let active = s.vibe.active.as_ref().filter(|_| !s.vibe.show_lobby);
    match active {
        Some(active) if s.is_authorized() => {
            let busy = s.vibe.loading_start || s.vibe.loading_more;
            let playing_station = s.is_playing() && s.queue_source == Tab::Vibe;
            let led_color = if busy {
                p.amber
            } else if playing_station {
                p.led_on
            } else {
                p.led_off
            };
            let subtitle = if s.vibe.loading_start {
                let dots = ".".repeat(s.spin_phase.max(1) as usize);
                format!("TUNING STREAM{dots}")
            } else if s.vibe.loading_more {
                "LOADING NEXT…".to_owned()
            } else {
                active.subtitle.to_uppercase()
            };
            row()
                .w_full()
                .h(26.0)
                .gap(5.0)
                .center_y()
                .child(
                    sunken_playlist(el().key("vibe-station").h(26.0).grow(1.0).min_w(0.0), p)
                        .px(6.0)
                        .gap(5.0)
                        .center_y()
                        .child(led(led_color, p, 5.0))
                        .child(
                            text(active.title.to_uppercase())
                                .font(ui(9.5, 700.0).tracking(0.5))
                                .color(p.playlist_text),
                        )
                        .child(text("//").font(ui(9.0, 700.0)).color(p.playlist_num))
                        .child(
                            text(subtitle)
                                .font(ui(8.5, 700.0).tracking(0.45))
                                .color(if busy { p.amber } else { p.playlist_header })
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                        ),
                )
                .child(plain_button(
                    "vibe-change",
                    "СМЕНИТЬ",
                    "Choose another vibe",
                    74.0,
                    p,
                    |s| s.open_vibe_lobby(),
                ))
        }
        _ => {
            let (led_color, label, color) = if !s.is_authorized() {
                (p.amber, "GUEST // SIGN IN REQUIRED".to_owned(), p.amber)
            } else if s.vibe.loading_start {
                let dots = ".".repeat(s.spin_phase.max(1) as usize);
                (p.amber, format!("TUNING STREAM{dots}"), p.amber)
            } else {
                (p.led_on, "ВЫБЕРИТЕ ПРЕСЕТ ИЛИ МОЮ ВОЛНУ".to_owned(), p.playlist_text)
            };
            sunken_playlist(el().key("vibe-context").w_full().h(26.0), p)
                .px(6.0)
                .gap(6.0)
                .center_y()
                .child(led(led_color, p, 5.0))
                .child(
                    text("MY VIBE")
                        .font(ui(9.0, 700.0).tracking(0.5))
                        .color(p.playlist_header),
                )
                .child(text("//").font(ui(9.0, 700.0)).color(p.playlist_num))
                .child(
                    text(label)
                        .font(ui(8.5, 700.0).tracking(0.45))
                        .color(color)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    text("YANDEX ROTOR")
                        .font(ui(8.0, 700.0).tracking(0.4))
                        .color(p.playlist_header),
                )
        }
    }
}

fn vibe_panel(s: &State, p: &Pal) -> El {
    let panel = col()
        .key("list-panel")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(p.playlist_bg)
        .border_sides([1.0, 0.0, 1.0, 0.0], p.bevel_dark);
    if !s.is_authorized() {
        return panel.child(vibe_guest(s, p));
    }
    if s.vibe.loading_start {
        return panel.child(vibe_loading(s, p));
    }
    if s.vibe.show_lobby || s.vibe.active.is_none() || s.vibe_tracks.is_empty() {
        return panel.child(vibe_lobby(s, p));
    }
    panel
        .child(list_header(p))
        .child(track_list(s, &s.vibe_tracks, p))
}

fn vibe_guest(s: &State, p: &Pal) -> El {
    // With a sign-in flow already under way (started here or on Liked), reuse the device-code
    // panel so the code and status stay visible on the Vibe tab too.
    if !matches!(s.login, LoginState::Idle) {
        return liked_connect(s, p);
    }
    let mut parts = vec![
        heading("MY VIBE", p.playlist_text),
        paragraph(
            "Моя волна, настроения и занятия — «на работе», «дома», «в зале», «спокойное» — это персональные станции Яндекса. Войдите в аккаунт, чтобы включить поток.",
            p.paragraph,
            360.0,
        ),
    ];
    if let Some(error) = &s.account_error {
        parts.push(paragraph(error, p.amber, 350.0));
    }
    parts.push(action_button("vibe-sign-in", "SIGN IN WITH YANDEX", p, |s| s.start_login()));
    parts.push(
        text("YANDEX ROTOR · PERSONAL RADIO")
            .font(ui(7.5, 700.0).tracking(0.3))
            .color(p.playlist_header),
    );
    centered_panel(parts)
}

fn vibe_loading(s: &State, p: &Pal) -> El {
    let dots = ".".repeat(s.spin_phase.max(1) as usize);
    let name = s
        .vibe
        .active
        .as_ref()
        .map(|active| active.title.clone())
        .unwrap_or_else(|| "MY VIBE".to_owned());
    centered_panel(vec![
        heading(&format!("TUNING STREAM{dots}"), p.playlist_text),
        heading(&name, p.playlist_header),
        paragraph("Yandex Rotor подбирает треки под ваш выбор…", p.paragraph, 340.0),
    ])
}

fn vibe_hero(s: &State, p: &Pal) -> El {
    let active = s
        .vibe
        .active
        .as_ref()
        .is_some_and(|a| a.kind == VIBE_HERO.kind && a.tag == VIBE_HERO.tag);
    raised(
        el().key(VIBE_HERO.key)
            .role("button")
            .label("Моя волна — персональный поток")
            .a11y_selected(active)
            .focusable(true)
            .cursor(Cursor::Pointer)
            .w_full()
            .h(42.0)
            .px(9.0)
            .gap(8.0)
            .center_y()
            .hover_fill(p.btn_hover)
            .press_fill(p.btn_pressed)
            .press_offset(0.5, 1.0)
            .on_press(|s: &mut State| s.start_vibe(VIBE_HERO)),
        p,
    )
    .child(note_icon(p.btn_text, 18.0))
    .child(
        col()
            .gap(0.0)
            .grow(1.0)
            .min_w(0.0)
            .child(
                text(VIBE_HERO.label)
                    .font(ui(13.0, 700.0).tracking(1.0))
                    .color(p.btn_text),
            )
            .child(
                text("ПЕРСОНАЛЬНЫЙ ПОТОК ПОД ВАШ ВКУС")
                    .font(ui(7.5, 700.0).tracking(0.45))
                    .color(Color::srgb(0x26364a)),
            ),
    )
    .child(
        el().h(22.0)
            .px(7.0)
            .center()
            .fill(p.lcd_bg)
            .border(1.0, p.btn_dark)
            .child(play_icon(p.lcd_green, 10.0)),
    )
}

fn vibe_section(label: &str, p: &Pal) -> El {
    row()
        .w_full()
        .h(15.0)
        .gap(6.0)
        .center_y()
        .child(el().w(3.0).h(9.0).fill(p.gold))
        .child(
            text(label)
                .font(ui(8.0, 700.0).tracking(0.65))
                .color(p.playlist_header),
        )
        .child(el().grow(1.0).h(1.0).fill(p.playlist_line))
}

fn vibe_lobby(s: &State, p: &Pal) -> El {
    let mut inner = col().w_full().gap(5.0).child(vibe_hero(s, p));
    if let Some(error) = &s.vibe.error {
        inner = inner.child(
            sunken_playlist(el().key("vibe-error").w_full().min_h(22.0), p)
                .px(6.0)
                .py(3.0)
                .gap(5.0)
                .center_y()
                .child(led(p.error_text, p, 5.0))
                .child(
                    text(error.clone())
                        .font(ui(8.5, 700.0).tracking(0.2))
                        .color(p.error_text)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                ),
        );
    }
    inner = inner
        .child(vibe_section("ЧЕМ ЗАНЯТЬСЯ // ACTIVITY", p))
        .child(vibe_grid(&VIBE_ACTIVITIES, s, p))
        .child(vibe_section("НАСТРОЕНИЕ // MOOD", p))
        .child(vibe_grid(&VIBE_MOODS, s, p));

    col()
        .key("vibe-lobby")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(el().w_full().px(8.0).py(7.0).child(inner))
}

fn vibe_grid(items: &[VibePreset], s: &State, p: &Pal) -> El {
    let active = s
        .vibe
        .active
        .as_ref()
        .filter(|_| !s.vibe.show_lobby && !s.vibe.loading_start);
    let mut grid = col().w_full().gap(4.0);
    for chunk in items.chunks(4) {
        let mut r = row().w_full().gap(4.0);
        for preset in chunk {
            let on = active.is_some_and(|a| a.kind == preset.kind && a.tag == preset.tag);
            r = r.child(vibe_tile(*preset, on, p));
        }
        for _ in chunk.len()..4 {
            r = r.child(el().grow(1.0).min_w(0.0));
        }
        grid = grid.child(r);
    }
    grid
}

fn vibe_tile(preset: VibePreset, active: bool, p: &Pal) -> El {
    let mut tile = raised(
        el().key(preset.key)
            .role("button")
            .label(format!("{} — {}", preset.label, preset.hint))
            .a11y_selected(active)
            .focusable(true)
            .cursor(Cursor::Pointer)
            .grow(1.0)
            .min_w(0.0)
            .h(24.0)
            .px(3.0)
            .gap(4.0)
            .center()
            .hover_fill(p.btn_hover)
            .press_fill(p.btn_pressed)
            .press_offset(0.5, 1.0)
            .on_press(move |s: &mut State| s.start_vibe(preset)),
        p,
    );
    if active {
        tile = tile.child(led(p.led_on, p, 4.0));
    }
    tile.child(
        text(preset.label)
            .font(ui(8.1, 700.0).tracking(0.3))
            .color(p.btn_text)
            .truncate(),
    )
}

fn list_panel(s: &State, p: &Pal) -> El {
    if s.tab == Tab::Vibe {
        return vibe_panel(s, p);
    }
    let tracks = s.visible_tracks();
    let body = if !tracks.is_empty() {
        track_list(s, tracks, p)
    } else {
        empty_state(s, p)
    };

    let panel = col()
        .key("list-panel")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(p.playlist_bg)
        .border_sides([1.0, 0.0, 1.0, 0.0], p.bevel_dark);
    if s.expanded && tracks.is_empty() {
        panel.child(body)
    } else {
        panel.child(list_header(p)).child(body)
    }
}

fn list_header(p: &Pal) -> El {
    let style = ui(8.0, 700.0).tracking(0.6);
    row()
        .key("list-header")
        .w_full()
        .h(22.0)
        .px(12.0)
        .gap(COL_GAP)
        .center_y()
        .fill(p.playlist_bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.playlist_line)
        .child(text("#").w(COL_INDEX).font(style).color(p.playlist_header))
        .child(text("TITLE").w(COL_TITLE).font(style).color(p.playlist_header))
        .child(text("ARTIST").w(COL_ARTIST).font(style).color(p.playlist_header))
        .child(
            text("TIME")
                .w(COL_TIME)
                .align(Align::End)
                .font(style)
                .color(p.playlist_header),
        )
}

fn track_list(s: &State, tracks: &[TrackItem], p: &Pal) -> El {
    let current_id = s.current_track().map(|t| t.id.clone());
    let playing = s.is_playing();
    let list_label = match s.tab {
        Tab::Search => "Search results",
        Tab::Liked => "Liked tracks",
        Tab::Vibe => "My Vibe station tracks",
    };
    let mut list = col()
        .key("track-list")
        .role("list")
        .label(list_label)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default());

    let tab_key = match s.tab {
        Tab::Search => "search",
        Tab::Liked => "liked",
        Tab::Vibe => "vibe",
    };
    for (index, track) in tracks.iter().enumerate() {
        let active = current_id.as_deref() == Some(track.id.as_str());
        let row_fill = if active { p.playlist_selected } else { p.playlist_bg };
        let hover_fill = if active { p.playlist_selected_hover } else { p.playlist_hover };

        let marker: El = if active && playing {
            canvas(equalizer_icon(p.playlist_current, &visualizer::frame(s).bands[0]))
                .size(11.0, 11.0)
                .a11y_hidden()
        } else if active {
            play_icon(p.playlist_current, 9.0)
        } else {
            text(format!("{:02}", index + 1))
                .font(ui(9.0, 700.0))
                .color(p.playlist_num)
        };

        list = list.child(
            row()
                .key(format!("row-{tab_key}-{index}"))
                .role("button")
                .label(format!("Play {} by {}", track.title, track.artist))
                .a11y_selected(active)
                .focusable(true)
                .cursor(Cursor::Pointer)
                .w_full()
                .h(ROW_H)
                .px(12.0)
                .gap(COL_GAP)
                .center_y()
                .fill(row_fill)
                .hover_fill(hover_fill)
                .press_fill(Color::srgb(0x0000a8))
                .on_press(move |s: &mut State| s.play_from_tab(index))
                .child(row().w(COL_INDEX).center_y().child(marker))
                .child(
                    text(track.title.clone())
                        .w(COL_TITLE)
                        .truncate()
                        .font(ui(12.5, 700.0))
                        .color(if active { p.playlist_current } else { p.playlist_text }),
                )
                .child(
                    text(track.artist.clone())
                        .w(COL_ARTIST)
                        .truncate()
                        .font(ui(11.5, 400.0))
                        .color(if active { p.playlist_current_dim } else { p.playlist_dim }),
                )
                .child(
                    text(fmt_ms(track.duration_ms))
                        .w(COL_TIME)
                        .align(Align::End)
                        .font(ui(10.5, 700.0))
                        .color(if active { p.playlist_current } else { p.playlist_text }),
                ),
        );
    }
    list
}

fn equalizer_icon(color: Color, bands: &[f32]) -> Shape {
    let mut shape = Shape::new().view_box(12.0, 12.0);
    for (i, region) in bands.chunks(bands.len().div_ceil(3)).enumerate() {
        let level = region.iter().sum::<f32>() / region.len() as f32;
        let h = (level * 13.0).clamp(2.0, 10.0);
        let x = 1.5 + i as f32 * 4.0;
        shape = shape.line([x, 11.0], [x, 11.0 - h], 2.0, rune::LineCap::Butt, color);
    }
    shape
}

// ─────────────────────────────────────────────────────────────────────────────
// Empty states / sign-in panel (rendered on the black playlist interior)
// ─────────────────────────────────────────────────────────────────────────────

fn empty_state(s: &State, p: &Pal) -> El {
    match s.tab {
        Tab::Search => search_empty(s, p),
        Tab::Liked => liked_empty(s, p),
        Tab::Vibe => centered_panel(vec![heading("MY VIBE", p.playlist_text)]),
    }
}

fn centered_panel(children: Vec<El>) -> El {
    col()
        .key("empty-state")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(24.0)
        .center()
        .child(col().gap(10.0).items_center().children(children))
}

fn heading(text_value: &str, color: Color) -> El {
    text(text_value)
        .font(ui(12.0, 700.0).tracking(0.8))
        .color(color)
        .align(Align::Center)
}

fn paragraph(text_value: &str, color: Color, width: f32) -> El {
    text(text_value)
        .font(ui(11.5, 400.0))
        .color(color)
        .align(Align::Center)
        .w(width)
        .wrap()
}

fn search_empty(s: &State, p: &Pal) -> El {
    match &s.search_state {
        LoadState::Loading => centered_panel(vec![
            heading("SEARCHING YANDEX MUSIC", p.playlist_text),
            paragraph("Tuning into api.music.yandex.net…", p.paragraph, 340.0),
        ]),
        LoadState::Error(message) => centered_panel(vec![
            heading("NO SIGNAL", p.error_text),
            paragraph(message, p.paragraph, 340.0),
            plain_button("retry-search", "TRY AGAIN", "Retry search", 84.0, p, |s| s.submit_search()),
        ]),
        _ => {
            let chips = row()
                .gap(6.0)
                .justify_center()
                .child(suggestion_chip("Daft Punk", p))
                .child(suggestion_chip("Кино", p))
                .child(suggestion_chip("Tame Impala", p))
                .child(suggestion_chip("Boards of Canada", p));
            centered_panel(vec![
                note_icon(p.playlist_header, 30.0),
                heading("SEARCH YANDEX MUSIC", p.playlist_text),
                paragraph(
                    "Type a track or artist above and press Enter.\nGuests can play 30-second previews — sign in for full tracks.",
                    p.paragraph,
                    350.0,
                ),
                chips,
            ])
        }
    }
}

fn suggestion_chip(label: &'static str, p: &Pal) -> El {
    raised(
        el().key(format!("suggest-{label}"))
            .role("button")
            .label(format!("Search {label}"))
            .focusable(true)
            .cursor(Cursor::Pointer)
            .h(22.0)
            .px(7.0)
            .center()
            .hover_fill(p.btn_hover)
            .press_fill(p.btn_pressed)
            .press_offset(0.5, 1.0)
            .on_press(move |s: &mut State| {
                s.query.replace_text(label);
                s.debounce_query = label.to_owned();
                s.debounce_due = None;
                s.submit_search();
            }),
        p,
    )
    .child(text(label).font(ui(8.5, 700.0)).color(p.btn_text))
}

fn liked_empty(s: &State, p: &Pal) -> El {
    match &s.account {
        AccountState::Checking => centered_panel(vec![
            heading("CHECKING SESSION", p.playlist_text),
            paragraph("Restoring saved Yandex Music credentials…", p.paragraph, 340.0),
        ]),
        AccountState::Authorized(_) => match &s.liked_state {
            LoadState::Loading => centered_panel(vec![
                heading("LOADING LIKED TRACKS", p.playlist_text),
                paragraph("Fetching your library from Yandex Music…", p.paragraph, 340.0),
            ]),
            LoadState::Error(message) => centered_panel(vec![
                heading("LIBRARY UNAVAILABLE", p.error_text),
                paragraph(message, p.paragraph, 340.0),
                plain_button("retry-liked", "TRY AGAIN", "Retry loading Liked tracks", 84.0, p, |s| {
                    s.request_liked()
                }),
            ]),
            _ => centered_panel(vec![
                heading("NO LIKED TRACKS YET", p.playlist_text),
                paragraph(
                    "Heart a few tracks in Yandex Music, then refresh this list.",
                    p.paragraph,
                    340.0,
                ),
                plain_button(
                    "liked-refresh-empty",
                    "REFRESH",
                    "Refresh Liked tracks",
                    80.0,
                    p,
                    |s| s.request_liked(),
                ),
            ]),
        },
        AccountState::Guest => liked_connect(s, p),
    }
}

fn code_display(code: &str, p: &Pal) -> El {
    // Miniature chrome bezel around a black LCD showing the device code.
    window_frame(p)
        .px(4.0).py(4.0)
        .child(
            el().px(20.0)
                .py(7.0)
                .fill(p.playlist_bg)
                .border(1.0, p.bevel_dark)
                .box_shadow(Shadow {
                    x: 1.0,
                    y: 1.0,
                    blur: 0.0,
                    spread: 0.0,
                    color: p.bevel_shadow,
                    inset: true,
                })
                .box_shadow(Shadow {
                    x: -1.0,
                    y: -1.0,
                    blur: 0.0,
                    spread: 0.0,
                    color: p.bevel_light,
                    inset: true,
                })
                .child(
                    text(code)
                        .font(ui(26.0, 700.0).tracking(3.0))
                        .color(p.playlist_text),
                ),
        )
}

fn liked_connect(s: &State, p: &Pal) -> El {
    let mut parts: Vec<El> = Vec::new();
    match &s.login {
        LoginState::Waiting { code, url, expires_in } => {
            let opening = url.clone();
            if !s.expanded {
                parts.push(heading("DEVICE SIGN-IN", p.playlist_header).key("login-heading"));
            }
            parts.push(heading("ENTER THIS CODE ON YA.RU/DEVICE", p.playlist_current));
            parts.push(el().mt(2.0).mb(2.0).child(code_display(code, p)));
            parts.push(paragraph(
                &format!(
                    "Code expires in {} min · it is already copied to the clipboard — paste it on the Yandex page. The code is not sent by SMS: it lives right here in YAMP.",
                    (expires_in / 60).max(1)
                ),
                p.paragraph,
                380.0,
            ));
            let dots = ".".repeat(s.spin_phase.max(1) as usize);
            parts.push(
                row()
                    .gap(6.0)
                    .center_y()
                    .child(led(p.amber, p, 5.0))
                    .child(
                        text(format!("WAITING FOR CONFIRMATION{dots}"))
                            .font(ui(9.0, 700.0).tracking(0.55))
                            .color(p.amber),
                    ),
            );
            let copy_code = code.clone();
            let copy_button = raised(
                el().key("login-copy")
                    .role("button")
                    .label("Copy device code")
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .h(27.0)
                    .px(10.0)
                    .gap(6.0)
                    .center_y()
                    .hover_fill(p.btn_hover)
                    .press_fill(p.btn_pressed)
                    .press_offset(0.5, 1.0)
                    .on_press(move |_: &mut State, tx: &mut Tx| {
                        tx.copy(copy_code.clone());
                    }),
                p,
            )
            .child(led(p.led_on, p, 5.0))
            .child(
                text("COPY CODE")
                    .font(ui(8.5, 700.0).tracking(0.45))
                    .color(p.btn_text),
            );
            let open_button = raised(
                el().key("login-open")
                    .role("button")
                    .label("Open Yandex device sign-in page again")
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .h(27.0)
                    .px(10.0)
                    .gap(6.0)
                    .center_y()
                    .hover_fill(p.btn_hover)
                    .press_fill(p.btn_pressed)
                    .press_offset(0.5, 1.0)
                    .on_press(move |_: &mut State, tx: &mut Tx| {
                        let _ = tx.open_url_redacted(&opening);
                    }),
                p,
            )
            .child(led(p.led_on, p, 5.0))
            .child(
                text("OPEN LINK AGAIN")
                    .font(ui(8.5, 700.0).tracking(0.45))
                    .color(p.btn_text),
            );
            parts.push(
                row()
                    .gap(6.0)
                    .center_y()
                    .child(open_button)
                    .child(copy_button)
                    .child(plain_button("login-cancel", "CANCEL", "Cancel sign-in", 70.0, p, |s| {
                        s.cancel_login()
                    })),
            );
        }
        LoginState::Starting => {
            let dots = ".".repeat(s.spin_phase.max(1) as usize);
            parts.push(heading("DEVICE SIGN-IN", p.playlist_header));
            parts.push(heading(&format!("REQUESTING CODE{dots}"), p.playlist_current));
            parts.push(paragraph("Talking to oauth.yandex.ru…", p.paragraph, 340.0));
        }
        LoginState::Error(message) => {
            parts.push(heading("SIGN-IN FAILED", p.error_text));
            parts.push(paragraph(message, p.paragraph, 340.0));
            parts.push(
                row()
                    .gap(6.0)
                    .center_y()
                    .child(plain_button("sign-in-retry", "TRY AGAIN", "Try signing in again", 84.0, p, |s| {
                        s.start_login()
                    }))
                    .child(plain_button("login-cancel", "CANCEL", "Cancel sign-in", 70.0, p, |s| {
                        s.cancel_login()
                    })),
            );
        }
        LoginState::Idle => {
            parts.push(heading("CONNECT YANDEX MUSIC", p.playlist_text));
            parts.push(paragraph(
                "Sign in with your Yandex account to unlock full tracks and your Liked playlist. Guest mode keeps 30-second previews.",
                p.paragraph,
                360.0,
            ));
            if let Some(error) = &s.account_error {
                parts.push(paragraph(error, p.amber, 350.0));
            }
            parts.push(action_button(
                "sign-in",
                "SIGN IN WITH YANDEX",
                p,
                |s| s.start_login(),
            ));
            parts.push(
                text("Opens ya.ru/device · the code is shown right here")
                    .font(ui(9.5, 400.0))
                    .color(p.playlist_header),
            );
            parts.push(
                row()
                    .gap(5.0)
                    .center_y()
                    .child(led(p.led_on, p, 4.0))
                    .child(
                        text("TOKEN STORED LOCALLY · 0600 · NO PASSWORD")
                            .font(ui(7.5, 700.0).tracking(0.3))
                            .color(Color::srgb(0x568271)),
                    ),
            );
        }
    }
    centered_panel(parts)
}

/// Classic raised metal action button with a green LED (Winamp ON-style control).
fn action_button(
    key: &'static str,
    label: &'static str,
    p: &Pal,
    action: fn(&mut State),
) -> El {
    raised(
        el().key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .cursor(Cursor::Pointer)
            .h(28.0)
            .px(11.0)
            .gap(6.0)
            .center_y()
            .hover_fill(p.btn_hover)
            .press_fill(p.btn_pressed)
            .press_offset(0.5, 1.0)
            .on_press(move |s: &mut State| action(s)),
        p,
    )
    .child(led(p.led_on, p, 5.0))
    .child(
        text(label)
            .font(ui(8.8, 700.0).tracking(0.55))
            .color(p.btn_text),
    )
}

/// Classic raised metal button without an LED (ADD/REM/SEL style).
fn plain_button(
    key: &'static str,
    label: &'static str,
    aria: &'static str,
    width: f32,
    p: &Pal,
    action: fn(&mut State),
) -> El {
    raised(
        el().key(key)
            .role("button")
            .label(aria)
            .focusable(true)
            .cursor(Cursor::Pointer)
            .w(width)
            .h(26.0)
            .center()
            .hover_fill(p.btn_hover)
            .press_fill(p.btn_pressed)
            .press_offset(0.5, 1.0)
            .on_press(move |s: &mut State| action(s)),
        p,
    )
    .child(
        text(label)
            .font(ui(8.5, 700.0).tracking(0.5))
            .color(p.btn_text),
    )
}

// ─────────────────────────────────────────────────────────────────────────────
// Footer (classic black LCD status strip)
// ─────────────────────────────────────────────────────────────────────────────

fn footer(s: &State, p: &Pal) -> El {
    let tracks = s.visible_tracks();
    let left = if tracks.is_empty() {
        "YAMP // YANDEX MUSIC".to_owned()
    } else {
        format!("{} TRACKS // {} // {}", tracks.len(), fmt_total(tracks), s.source_label())
    };
    let mut readout = sunken_playlist(el().key("footer-readout").w_full().h(22.0), p)
        .px(6.0)
        .gap(6.0)
        .center_y()
        .child(
            text(left)
                .font(ui(9.0, 700.0).tracking(0.35))
                .color(p.playlist_text)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        );
    if s.is_preview && s.has_track() {
        readout = readout.child(
            text("PREVIEW")
                .font(ui(8.5, 700.0).tracking(0.4))
                .color(p.amber),
        );
    }
    readout = readout.child(
        text("SPACE PLAY · ←→ SEEK · M MUTE")
            .font(ui(8.0, 700.0).tracking(0.15))
            .color(p.playlist_hint),
    );

    el().w_full()
        .h(28.0)
        .px(6.0)
        .py(3.0)
        .child(readout)
}

// ─────────────────────────────────────────────────────────────────────────────
// Account menu (classic mini window overlay)
// ─────────────────────────────────────────────────────────────────────────────

fn account_menu(s: &State, p: &Pal) -> El {
    let AccountState::Authorized(info) = &s.account else {
        return el();
    };
    let backdrop = el()
        .key("account-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.45))
        .on_press(|s: &mut State| s.account_menu = false);

    let item = |key: &'static str, label: &'static str, color: Color, action: fn(&mut State)| -> El {
        raised(
            el().key(key)
                .role("button")
                .label(label)
                .focusable(true)
                .cursor(Cursor::Pointer)
                .w_full()
                .h(24.0)
                .px(8.0)
                .center_y()
                .hover_fill(p.btn_hover)
                .press_fill(p.btn_pressed)
                .press_offset(0.5, 1.0)
                .on_press(move |s: &mut State| action(s)),
            p,
        )
        .child(
            text(label)
                .font(ui(8.5, 700.0).tracking(0.5))
                .color(color),
        )
    };

    let menu = window_frame(p)
        .key("account-menu")
        .absolute(258.0, 36.0)
        .w(182.0)
        .child(
            row()
                .w_full()
                .h(22.0)
                .px(5.0)
                .gap(5.0)
                .center_y()
                .gradient(p.title_top, p.title_bottom)
                .border_sides([0.0, 0.0, 1.0, 0.0], p.win_border)
                .child(gold_rail(p))
                .child(
                    text("ACCOUNT")
                        .font(ui(9.0, 700.0).tracking(0.9))
                        .color(p.title_text),
                )
                .child(gold_rail(p)),
        )
        .child(
            col().w_full()
                .px(6.0).py(6.0)
                .gap(5.0)
                .child(
                    sunken_playlist(el().w_full(), p)
                        .px(6.0)
                        .py(5.0)
                        .gap(1.0)
                        .child(
                            text(truncate_chars(&info.name, 20, false))
                                .font(ui(11.0, 700.0))
                                .color(p.playlist_text)
                                .truncate()
                                .w_full(),
                        )
                        .child(
                            text(format!("UID {}", info.uid))
                                .font(ui(8.5, 500.0))
                                .color(p.playlist_header),
                        ),
                )
                .child(item("account-refresh", "REFRESH LIKED", p.btn_text, |s| {
                    s.account_menu = false;
                    s.set_tab(Tab::Liked);
                    s.request_liked();
                }))
                .child(item("account-signout", "SIGN OUT", Color::srgb(0x8a1408), |s| {
                    s.logout()
                })),
        );

    col()
        .key("account-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .child(backdrop)
        .child(menu)
}

fn truncate_chars(value: &str, max: usize, uppercase: bool) -> String {
    let mut output: String = value.chars().take(max).collect();
    if value.chars().count() > max {
        output.push('…');
    }
    if uppercase {
        output.to_uppercase()
    } else {
        output
    }
}
