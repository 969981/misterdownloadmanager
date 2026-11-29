//! Calm: the modern layout of the main window (View → Interface → Calm). A sidebar of views
//! and file types, a toolbar of icon buttons, a live island, the speed with its connections, a
//! speed wave, and the downloads as rows that fill as they come in. It reads the same model and
//! runs the same commands as the classic layout (`App::paint`); only the drawing is its own.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2,
    vec2,
};

use super::{App, Category, Cmd, Item, Popup, Status, View, model};

// ---- palette --------------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub(crate) struct Pal {
    pub(crate) dark: bool,
    pub(crate) bg: Color32,
    pub(crate) side: Color32,
    pub(crate) line: Color32,
    pub(crate) line2: Color32,
    pub(crate) ink: Color32,
    pub(crate) ink2: Color32,
    pub(crate) ink3: Color32,
    pub(crate) accent: Color32,
    pub(crate) accent_text: Color32,
    pub(crate) soft: Color32,
    #[allow(dead_code)]
    pub(crate) soft2: Color32,
    pub(crate) ok: Color32,
    pub(crate) warn: Color32,
    pub(crate) bad: Color32,
    pub(crate) card: Color32,
    pub(crate) island: Color32,
    pub(crate) island_ink: Color32,
    pub(crate) island_ink2: Color32,
    pub(crate) tip: Color32,
    pub(crate) tip_ink: Color32,
}

pub(crate) const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub(crate) fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

pub(crate) fn pal() -> Pal {
    let dark = crate::theme::colors().dark;
    if dark {
        Pal {
            dark,
            bg: hex(0x0e1016),
            side: hex(0x13161e),
            line: alpha(Color32::WHITE, 0.07),
            line2: alpha(Color32::WHITE, 0.12),
            ink: hex(0xeef0f6),
            ink2: hex(0xb3b9c7),
            ink3: hex(0x868ea0),
            accent: hex(0x6f8dff),
            accent_text: hex(0xa9bbff),
            soft: alpha(hex(0x6f8dff), 0.13),
            soft2: alpha(hex(0x6f8dff), 0.22),
            ok: hex(0x43d68a),
            warn: hex(0xf4b648),
            bad: hex(0xff7272),
            card: alpha(Color32::WHITE, 0.025),
            island: hex(0xf1f3f8),
            island_ink: hex(0x0e1118),
            island_ink2: hex(0x59627a),
            tip: hex(0xf1f3f8),
            tip_ink: hex(0x0e1118),
        }
    } else {
        Pal {
            dark,
            bg: hex(0xeef0f4),
            side: hex(0xe4e7ee),
            line: alpha(hex(0x141c30), 0.075),
            line2: alpha(hex(0x141c30), 0.13),
            ink: hex(0x1b2030),
            ink2: hex(0x4c5568),
            ink3: hex(0x727b8f),
            accent: hex(0x3d6bff),
            accent_text: hex(0x2450e6),
            soft: alpha(hex(0x3d6bff), 0.10),
            soft2: alpha(hex(0x3d6bff), 0.16),
            ok: hex(0x119c58),
            warn: hex(0xb26a00),
            bad: hex(0xd93036),
            card: alpha(Color32::WHITE, 0.55),
            island: hex(0x1b2030),
            island_ink: hex(0xf3f5fa),
            island_ink2: hex(0xa9b1c4),
            tip: hex(0x1b2030),
            tip_ink: hex(0xf3f5fa),
        }
    }
}

/// A file type's colour: video, music, documents, compressed, programs (the sidebar's icons,
/// the storage bar).
pub(crate) fn type_color(p: &Pal, c: Category) -> Color32 {
    match (c, p.dark) {
        (Category::Video, true) => hex(0xbba2ff),
        (Category::Video, false) => hex(0x6b3fe0),
        (Category::Music, true) => hex(0xf472b6),
        (Category::Music, false) => hex(0xdb2777),
        (Category::Documents, true) => hex(0x60a5fa),
        (Category::Documents, false) => hex(0x2563eb),
        (Category::Compressed, true) => hex(0xfbbf24),
        (Category::Compressed, false) => hex(0xa06b00),
        (Category::Programs, true) => hex(0x34d399),
        (Category::Programs, false) => hex(0x059669),
        _ => p.ink3,
    }
}

// ---- icons ----------------------------------------------------------------------------------

pub(crate) fn color_hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// An outline icon (24-unit SVG path data) in `ink`, made once per icon, ink and stroke.
pub(crate) fn icon_source(
    name: &str,
    body: &str,
    ink: Color32,
    stroke: f32,
) -> egui::ImageSource<'static> {
    use std::cell::RefCell;
    thread_local! {
        static MADE: RefCell<HashMap<String, egui::ImageSource<'static>>> = RefCell::default();
    }
    let ink_hex = color_hex(ink);
    let key = format!("{name}-{}-{stroke}", ink_hex.trim_start_matches('#'));
    MADE.with(|m| {
        if let Some(s) = m.borrow().get(&key) {
            return s.clone();
        }
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{ink_hex}" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
            body.replace("currentColor", &ink_hex)
        );
        let src = egui::ImageSource::Bytes {
            uri: format!("bytes://mdm/calm/{key}.svg").into(),
            bytes: egui::load::Bytes::Shared(Arc::from(svg.into_bytes().into_boxed_slice())),
        };
        m.borrow_mut().insert(key, src.clone());
        src
    })
}

pub(crate) fn paint_icon(
    ui: &Ui,
    p: &egui::Painter,
    name: &str,
    body: &str,
    ink: Color32,
    rect: Rect,
    stroke: f32,
) {
    // The SVG gets the opaque colour and the image its transparency: a see-through ink written
    // into the SVG as #rrggbb came out dark (its channels are premultiplied).
    let [r, g, b, a] = ink.to_srgba_unmultiplied();
    let src = icon_source(name, body, Color32::from_rgb(r, g, b), stroke);
    let img = egui::Image::new(src);
    if let Ok(egui::load::TexturePoll::Ready { texture }) = img.load_for_size(ui.ctx(), rect.size())
    {
        p.image(
            texture.id,
            rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::from_white_alpha(a),
        );
    }
}

pub(crate) mod ic {
    pub const ADD_URL: &str = r#"<path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/><path d="M19 15v6M16 18h6"/>"#;
    pub const MAGNET: &str = r#"<path d="m6 15-4-4 6.75-6.77a7.79 7.79 0 0 1 11 11L13 22l-4-4 6.39-6.36a2.14 2.14 0 0 0-3-3L6 15"/><path d="m5 8 4 4"/><path d="m12 15 4 4"/>"#;
    pub const RESUME: &str =
        r#"<circle cx="12" cy="12" r="10"/><path d="M10 8.5v7l5.5-3.5z" fill="currentColor"/>"#;
    pub const STOP: &str = r#"<circle cx="12" cy="12" r="10"/><rect x="8.5" y="8.5" width="7" height="7" rx="1.5" fill="currentColor"/>"#;
    pub const STOP_ALL: &str = r#"<rect x="2.5" y="6.5" width="13" height="13" rx="3"/><path d="M8.5 4.5V4a1.5 1.5 0 0 1 1.5-1.5h10A1.5 1.5 0 0 1 21.5 4v10a1.5 1.5 0 0 1-1.5 1.5h-.5"/><rect x="6.5" y="10.5" width="5" height="5" rx="1" fill="currentColor"/>"#;
    pub const DELETE: &str = r#"<path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/><path d="M10 11v6M14 11v6"/>"#;
    pub const DELETE_DONE: &str = r#"<path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/><path d="m9 14 2 2 4-4.5"/>"#;
    pub const OPTIONS: &str = r#"<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"/><circle cx="12" cy="12" r="3"/>"#;
    pub const SCHEDULER: &str = r#"<circle cx="12" cy="13" r="8"/><path d="M5 3 2 6"/><path d="m22 6-3-3"/><path d="M12 9v4l2.5 1.5"/>"#;
    pub const START_QUEUE: &str =
        r#"<path d="M3 5h12M3 10h12M3 15h7"/><path d="M14 13.5v7l5.5-3.5z" fill="currentColor"/>"#;
    pub const STOP_QUEUE: &str = r#"<path d="M3 5h12M3 10h12M3 15h7"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.5" fill="currentColor"/>"#;
    pub const MINI: &str = r#"<path d="M4 14h6v6M20 10h-6V4M14 10l7-7M3 21l7-7"/>"#;
    pub const MAX: &str = r#"<path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7"/>"#;
    pub const DROP: &str = r#"<path d="M12 5v9m-3.5-3.5L12 14l3.5-3.5"/><path d="M6 19h12"/>"#;
    pub const CLOSE: &str = r#"<path d="M6 6l12 12M18 6 6 18"/>"#;
    pub const SORT: &str =
        r#"<path d="M7 4v16m0 0-3.5-3.5M7 20l3.5-3.5M17 20V4m0 0-3.5 3.5M17 4l3.5 3.5"/>"#;
    pub const SEARCH: &str = r#"<circle cx="11" cy="11" r="6.5"/><path d="m20 20-4.2-4.2"/>"#;
    pub const MENU: &str = r#"<path d="M4 7h16M4 12h16M4 17h16"/>"#;
    pub const SIDE: &str =
        r#"<rect x="3.5" y="5" width="17" height="14" rx="3"/><path d="M9.5 5v14"/>"#;
    pub const ALL: &str = r#"<path d="M12 4v11m0 0-4-4m4 4 4-4M5 19h14"/>"#;
    pub const BOLT: &str = r#"<path d="M13 3 5.5 13.5H12L11 21l7.5-10.5H12z"/>"#;
    pub const CLOCK: &str = r#"<circle cx="12" cy="12" r="8"/><path d="M12 8v4.5l3 1.5"/>"#;
    pub const CHECK: &str = r#"<path d="m5 12.5 4.5 4.5L19 7.5"/>"#;
    pub const VIDEO: &str = r#"<rect x="2.5" y="4.5" width="19" height="15" rx="3"/><path d="M10 9v6l5-3z" fill="currentColor"/>"#;
    pub const MUSIC: &str = r#"<path d="M9 18V5.5l11-2v12"/><circle cx="6.5" cy="18" r="2.5" fill="currentColor"/><circle cx="17.5" cy="15.5" r="2.5" fill="currentColor"/>"#;
    pub const DOCS: &str = r#"<path d="M14 2.5H6.5a2 2 0 0 0-2 2v15a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2V8z"/><path d="M14 2.5V8h5.5M8.5 13h7M8.5 17h5"/>"#;
    pub const ZIP: &str = r#"<rect x="3" y="3.5" width="18" height="5" rx="1.5"/><path d="M4.5 8.5v10a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-10"/><path d="M10 12.5h4"/>"#;
    pub const APPS: &str = r#"<rect x="2.5" y="4" width="19" height="16" rx="3"/><path d="M2.5 8.5h19"/><path d="M8 13.5l2.5 2.5L16 11"/>"#;
    pub const PAUSE: &str = r#"<path d="M8.5 5v14M15.5 5v14"/>"#;
    pub const PLAY: &str = r#"<path d="M8 5.5v13l10.5-6.5z" fill="currentColor"/>"#;
    pub const FOLDER: &str = r#"<path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>"#;
    pub const DOTS: &str = r#"<circle cx="6" cy="12" r="1" fill="currentColor"/><circle cx="12" cy="12" r="1" fill="currentColor"/><circle cx="18" cy="12" r="1" fill="currentColor"/>"#;
    pub const LOCK: &str = r#"<rect x="4.5" y="10.5" width="15" height="10.5" rx="3"/><path d="M8 10.5V7.8a4 4 0 0 1 8 0v2.7"/>"#;
    pub const LINK: &str = r#"<path d="M10.2 13.8a3.6 3.6 0 0 0 5.1 0l2.6-2.6a3.6 3.6 0 0 0-5.1-5.1l-.8.8"/><path d="M13.8 10.2a3.6 3.6 0 0 0-5.1 0l-2.6 2.6a3.6 3.6 0 0 0 5.1 5.1l.8-.8"/>"#;
}

// ---- text -----------------------------------------------------------------------------------

pub(crate) fn font(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("calm".into()))
}

/// Calm's medium (names, hosts, counts: the prototype's weight 500).
pub(crate) fn medium(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("calm-medium".into()))
}

/// Calm's semibold (titles, the speed).
pub(crate) fn bold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("calm-semibold".into()))
}

/// One line of text in sections (text, size, colour), cut with "…" past `max_w`.
pub(crate) fn line_galley(
    p: &egui::Painter,
    parts: &[(&str, f32, Color32)],
    max_w: f32,
) -> Arc<egui::Galley> {
    line_galley_in(p, parts, max_w, false)
}

/// A text's weight: `true` is semibold and `false` regular, as before Medium came.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Weight {
    Regular,
    Medium,
    Bold,
}

impl From<bool> for Weight {
    fn from(b: bool) -> Self {
        if b { Weight::Bold } else { Weight::Regular }
    }
}

pub(crate) fn line_galley_in(
    p: &egui::Painter,
    parts: &[(&str, f32, Color32)],
    max_w: f32,
    strong: impl Into<Weight>,
) -> Arc<egui::Galley> {
    let w = strong.into();
    let parts: Vec<(&str, f32, Color32, Weight)> =
        parts.iter().map(|(t, s, c)| (*t, *s, *c, w)).collect();
    line_galley_w(p, &parts, max_w)
}

/// One line of text in sections, each with its own weight, cut with "…" past `max_w`.
pub(crate) fn line_galley_w(
    p: &egui::Painter,
    parts: &[(&str, f32, Color32, Weight)],
    max_w: f32,
) -> Arc<egui::Galley> {
    let mut job = LayoutJob::default();
    for (t, s, c, w) in parts {
        job.append(
            t,
            0.0,
            TextFormat::simple(
                match w {
                    Weight::Regular => font(*s),
                    Weight::Medium => medium(*s),
                    Weight::Bold => bold(*s),
                },
                *c,
            ),
        );
    }
    job.wrap = TextWrapping {
        max_width: max_w.max(4.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    p.layout_job(job)
}

/// Text left-aligned at `x` with its middle at `cy`, cut with "…" past `max_w`; returns its width.
pub(crate) fn text_mid(
    p: &egui::Painter,
    x: f32,
    cy: f32,
    parts: &[(&str, f32, Color32)],
    max_w: f32,
    bold: impl Into<Weight>,
) -> f32 {
    let g = line_galley_in(p, parts, max_w, bold);
    let at = pos2(x, (cy - g.size().y / 2.0).round());
    let w = g.size().x;
    p.galley(at, g, Color32::WHITE);
    w
}

/// As `text_mid`, each section with its own weight.
pub(crate) fn text_mid_w(
    p: &egui::Painter,
    x: f32,
    cy: f32,
    parts: &[(&str, f32, Color32, Weight)],
    max_w: f32,
) -> f32 {
    let g = line_galley_w(p, parts, max_w);
    let at = pos2(x, (cy - g.size().y / 2.0).round());
    let w = g.size().x;
    p.galley(at, g, Color32::WHITE);
    w
}

pub(crate) fn text_width(p: &egui::Painter, t: &str, size: f32) -> f32 {
    p.layout_no_wrap(t.to_owned(), font(size), Color32::WHITE)
        .size()
        .x
}

pub(crate) fn mb(bps: f64) -> String {
    format!("{:.1}", bps / 1_000_000.0)
}

/// Bytes the way the rows say them: "3.62 GB", "312 MB", "86.0 MB", "24 KB".
pub(crate) fn bytes(b: u64) -> (String, &'static str) {
    let f = b as f64;
    if f >= 1e9 {
        (format!("{:.2}", f / 1e9), "GB")
    } else if f >= 1e8 {
        (format!("{:.0}", f / 1e6), "MB")
    } else if f >= 1e6 {
        (format!("{:.1}", f / 1e6), "MB")
    } else {
        (format!("{:.0}", (f / 1e3).max(1.0)), "KB")
    }
}

pub(crate) fn eta(secs: f64) -> String {
    if !secs.is_finite() {
        return "—".into();
    }
    if secs < 60.0 {
        format!("{} s", secs.max(1.0).round())
    } else if secs < 3600.0 {
        format!("{} min", (secs / 60.0).round())
    } else {
        format!("{:.1} h", secs / 3600.0)
    }
}

// ---- state kept between frames --------------------------------------------------------------

#[derive(Clone, Default)]
struct CalmState {
    /// Total speed (MB/s) sampled every 0.7 s, oldest first.
    wave: Vec<f32>,
    sampled: Option<Instant>,
    /// The speed number as shown (it glides toward the real one).
    shown: f32,
    /// The download volume's whole size, and when it was read.
    total: Option<u64>,
    /// The download volume's name ("Macintosh HD").
    disk: Option<String>,
    total_at: Option<Instant>,
    /// The mini window's size was set at start (it opens at the size it was left at).
    mini_sized: bool,
    /// The window's size before the mini window.
    full_size: Option<egui::Vec2>,
    /// The open pop-over: the island's list (1) or the connections (2).
    pop: u8,
}

const SIDE_W: f32 = 236.0;
const BAR_H: f32 = 52.0;
const ROW_H: f32 = 50.0;
/// A running download's card (a flat row is `ROW_H`), 5 apart.
const CARD_H: f32 = 52.0;

/// A row of the list as Calm draws it, made before drawing (the model isn't borrowed while the
/// list is laid out and clicked).
struct RowInfo {
    id: u64,
    name: String,
    status: Status,
    live: bool,
    frac: Option<f64>,
    size: Option<u64>,
    done: u64,
    rate: f64,
    left: Option<f64>,
    finished: String,
    url: String,
    error: String,
}

#[derive(PartialEq, Clone, Copy)]
enum Group {
    Active,
    Next,
    Done,
}

fn group_of(s: Status) -> Group {
    match s {
        Status::Queued => Group::Next,
        Status::Complete => Group::Done,
        _ => Group::Active,
    }
}

pub(crate) fn host_and_path(url: &str) -> (String, String) {
    match url::Url::parse(url) {
        Ok(u) => {
            let host = u
                .host_str()
                .unwrap_or("")
                .trim_start_matches("www.")
                .to_owned();
            let mut rest = u.path().to_owned();
            if let Some(q) = u.query() {
                rest.push('?');
                rest.push_str(q);
            }
            (host, rest)
        }
        Err(_) => (url.to_owned(), String::new()),
    }
}

/// The file kinds the list's paper icons tell apart: (label colour, symbol).
pub(crate) fn file_kind(name: &str) -> (u32, &'static str) {
    let lower = name.to_ascii_lowercase();
    let stem = lower.strip_suffix(".gz").unwrap_or(&lower);
    let ext = stem.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    match ext {
        "iso" | "img" | "bin" => (0x5b3fe0, "disc"),
        "dmg" | "pkg" | "exe" | "msi" | "apk" | "app" | "deb" | "rpm" | "appimage" => {
            (0x11935f, "app")
        }
        "mp4" | "mkv" | "mov" | "webm" | "avi" | "m4v" => (0x2563eb, "video"),
        "mp3" | "m4a" | "flac" | "wav" | "ogg" | "opus" | "aac" => (0xd02a67, "audio"),
        "csv" | "tsv" | "xlsx" | "xls" | "json" | "parquet" => (0x0d8f84, "data"),
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" => (0xe08600, "archive"),
        _ => (0xd9412b, "doc"),
    }
}

pub(crate) fn file_ext_label(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let stem = lower.strip_suffix(".gz").unwrap_or(&lower);
    let e = stem.rsplit_once('.').map(|(_, e)| e).unwrap_or("file");
    e.chars().take(4).collect::<String>().to_uppercase()
}

/// The kind's symbol on the paper, as the prototype draws it (24 × 28 units, its own strokes).
pub(crate) fn paper_glyph(kind: &str, c: &str) -> String {
    match kind {
        "disc" => format!(
            r#"<circle cx="12" cy="11" r="4.6" fill="none" stroke="{c}" stroke-width="1.4"/><circle cx="12" cy="11" r="1.3" fill="{c}"/>"#
        ),
        "app" => format!(
            r#"<rect x="8" y="7" width="8" height="8" rx="2" fill="none" stroke="{c}" stroke-width="1.4"/><path d="M12 8.8v3.8m-1.6-1.6L12 12.6l1.6-1.6" fill="none" stroke="{c}" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>"#
        ),
        "video" => format!(
            r#"<rect x="7.4" y="7.2" width="9.2" height="7.6" rx="1.6" fill="none" stroke="{c}" stroke-width="1.3"/><path d="M11 9.3v3.4l2.8-1.7z" fill="{c}"/>"#
        ),
        "audio" => format!(
            r#"<path d="M10.6 14V8.4l4.4-1v5.2" fill="none" stroke="{c}" stroke-width="1.3" stroke-linejoin="round"/><circle cx="9.5" cy="14" r="1.4" fill="{c}"/><circle cx="13.9" cy="12.7" r="1.4" fill="{c}"/>"#
        ),
        "data" => format!(
            r#"<rect x="7.6" y="7.2" width="8.8" height="7.6" rx="1.2" fill="none" stroke="{c}" stroke-width="1.2"/><path d="M7.6 9.8h8.8M7.6 12.3h8.8M10.6 7.2v7.6" stroke="{c}" stroke-width="1"/>"#
        ),
        "archive" => format!(
            r#"<path d="M12 5.6v1.4M12 8.2v1.4M12 10.8v1.2" stroke="{c}" stroke-width="1.6"/><rect x="10.6" y="12" width="2.8" height="3.2" rx=".8" fill="none" stroke="{c}" stroke-width="1.2"/>"#
        ),
        _ => format!(
            r#"<path d="M8.2 8h7.6M8.2 10.4h7.6M8.2 12.8h5" stroke="{c}" stroke-width="1.3" stroke-linecap="round"/>"#
        ),
    }
}

/// The list's file icon, as the prototype draws it: a sheet of paper (white to light grey) with
/// a folded corner, the kind's symbol, a band with the extension, and a soft shadow under it.
/// `rect` is the paper's box (24 × 28 units); the shadow falls just outside it.
pub(crate) fn paint_file_icon(ui: &Ui, p: &egui::Painter, rect: Rect, name: &str) {
    use std::cell::RefCell;
    thread_local! {
        static MADE: RefCell<HashMap<String, egui::ImageSource<'static>>> = RefCell::default();
    }
    let (col, kind) = file_kind(name);
    let c = format!("#{col:06x}");
    let key = format!("{kind}-{col:06x}");
    let src = MADE.with(|m| {
        if let Some(s) = m.borrow().get(&key) {
            return s.clone();
        }
        // Two units of room on every side for the shadow (the prototype's drop-shadow 0 1px 1.5px).
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-2 -2 28 32"><defs><linearGradient id="pg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#e7eaf0"/></linearGradient><filter id="sh" x="-20%" y="-20%" width="140%" height="140%"><feDropShadow dx="0" dy="0.93" stdDeviation="0.7" flood-color="#000" flood-opacity="0.3"/></filter></defs><g filter="url(#sh)"><path d="M4.5 1h11L21 6.5V25a2 2 0 0 1-2 2H4.5a2 2 0 0 1-2-2V3a2 2 0 0 1 2-2z" fill="url(#pg)" stroke="rgba(0,0,0,.18)" stroke-width=".6"/></g><path d="M15.5 1v4a1.5 1.5 0 0 0 1.5 1.5h4z" fill="#cdd2db"/>{}<rect x="2.5" y="18.4" width="18.5" height="6.8" rx="1.4" fill="{c}"/></svg>"##,
            paper_glyph(kind, &c)
        );
        let src = egui::ImageSource::Bytes {
            uri: format!("bytes://mdm/calm/file-{key}.svg").into(),
            bytes: egui::load::Bytes::Shared(Arc::from(svg.into_bytes().into_boxed_slice())),
        };
        m.borrow_mut().insert(key, src.clone());
        src
    });
    let u = vec2(rect.width() / 24.0, rect.height() / 28.0);
    let full = Rect::from_min_max(rect.min - u * 2.0, rect.max + u * 2.0);
    let img = egui::Image::new(src);
    if let Ok(egui::load::TexturePoll::Ready { texture }) = img.load_for_size(ui.ctx(), full.size())
    {
        p.image(
            texture.id,
            full,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    // The extension: bold, white, letter-spaced, on the band (the prototype's 5.2 units, 700).
    let label = file_ext_label(name);
    let mut job = LayoutJob::default();
    let mut fmt = TextFormat::simple(bold(5.2 * u.y), Color32::WHITE);
    fmt.extra_letter_spacing = 0.2 * u.y;
    job.append(&label, 0.0, fmt);
    let g = p.layout_job(job);
    let band_c = rect.min + vec2(11.75 * u.x, 21.8 * u.y);
    p.galley(
        pos2(
            band_c.x - g.size().x / 2.0,
            (band_c.y - g.size().y / 2.0).round(),
        ),
        g,
        Color32::WHITE,
    );
}

/// Text with its letters spaced by `em` of its size (the prototype's letter-spacing): small
/// capitals for headings (+0.08 em), tight titles (−0.03 em). Its left edge at `x`, middle at `cy`;
/// returns its width.
pub(crate) fn tracked(
    p: &egui::Painter,
    x: f32,
    cy: f32,
    text: &str,
    f: FontId,
    c: Color32,
    em: f32,
) -> f32 {
    let mut job = LayoutJob::default();
    let mut fmt = TextFormat::simple(f.clone(), c);
    fmt.extra_letter_spacing = em * f.size;
    job.append(text, 0.0, fmt);
    let g = p.layout_job(job);
    let w = g.size().x;
    p.galley(pos2(x, (cy - g.size().y / 2.0).round()), g, c);
    w
}

/// Empty space that moves the window when dragged and zooms it on a double click (the top row
/// sits where the title bar was).
pub(crate) fn drag_window(ui: &Ui, r: Rect, id: &str) {
    let resp = ui.interact(r, Id::unique(id), Sense::click_and_drag());
    if resp.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if resp.double_clicked() {
        let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
    }
}

/// An instant label under a button, above everything (no delay, as a toolbar's should be).
pub(crate) fn tip(ui: &Ui, p: &Pal, anchor: Rect, text: &str) {
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        Id::unique("calm-tip"),
    ));
    let screen = ui.ctx().content_rect();
    // A long address wraps (three lines at most) so the tip never gets wider than the window.
    let mut job = egui::text::LayoutJob::simple(
        text.to_owned(),
        font(11.5),
        p.tip_ink,
        (screen.width() - 24.0).clamp(40.0, 520.0),
    );
    job.wrap.max_rows = 3;
    job.wrap.break_anywhere = true;
    let g = painter.layout_job(job);
    let size = g.size() + vec2(16.0, 8.0);
    let mut at = pos2(anchor.center().x - size.x / 2.0, anchor.bottom() + 6.0);
    // min then max, not clamp: clamp panics if the window is narrower than the tip.
    at.x =
        at.x.min(screen.right() - size.x - 4.0)
            .max(screen.left() + 4.0);
    let r = Rect::from_min_size(at, size);
    painter.rect_filled(
        r.translate(vec2(0.0, 2.0)),
        CornerRadius::same(7),
        alpha(Color32::BLACK, 0.25),
    );
    painter.rect_filled(r, CornerRadius::same(7), p.tip);
    painter.galley(r.min + vec2(8.0, 4.0), g, p.tip_ink);
}

/// A soft line that fades in and out at its ends (the list's row separators).
pub(crate) fn fade_line(p: &egui::Painter, x0: f32, x1: f32, y: f32, c: Color32) {
    let mut m = egui::Mesh::default();
    let fade = ((x1 - x0) * 0.12).min(40.0);
    let xs = [x0, x0 + fade, x1 - fade, x1];
    let cs = [alpha(c, 0.0), c, c, alpha(c, 0.0)];
    for i in 0..4 {
        m.colored_vertex(pos2(xs[i], y), cs[i]);
        m.colored_vertex(pos2(xs[i], y + 1.0), cs[i]);
    }
    for i in 0..3 {
        let a = (i * 2) as u32;
        m.add_triangle(a, a + 1, a + 2);
        m.add_triangle(a + 1, a + 2, a + 3);
    }
    p.add(m);
}

pub(crate) fn arc_points(c: Pos2, r: f32, from: f32, sweep: f32) -> Vec<Pos2> {
    let n = ((sweep.abs() / std::f32::consts::TAU) * 48.0)
        .ceil()
        .max(2.0) as usize;
    (0..=n)
        .map(|i| {
            let a = from + sweep * i as f32 / n as f32;
            pos2(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect()
}

/// The speed's colour: calm blue, cyan, violet, pink as it rises (MB/s).
pub(crate) fn speed_color(v: f32, dark: bool) -> Color32 {
    let stops = [
        (0.0, 222.0),
        (6.0, 212.0),
        (11.0, 190.0),
        (16.0, 268.0),
        (22.0, 322.0),
    ];
    let mut h = 322.0;
    for w in stops.windows(2) {
        let ((a, ha), (b, hb)) = (w[0], w[1]);
        if v <= b {
            h = ha + (hb - ha) * ((v - a) / (b - a)).clamp(0.0, 1.0);
            break;
        }
    }
    let (s, l) = if dark { (0.9, 0.70) } else { (0.85, 0.46) };
    hsl(h / 360.0, s, l)
}

/// The speed's hue (degrees): calm blue, cyan, violet, pink as it rises (MB/s).
pub(crate) fn speed_hue(v: f32) -> f32 {
    let stops = [
        (0.0, 222.0),
        (6.0, 212.0),
        (11.0, 190.0),
        (16.0, 268.0),
        (22.0, 322.0),
    ];
    for w in stops.windows(2) {
        let ((a, ha), (b, hb)) = (w[0], w[1]);
        if v <= b {
            return ha + (hb - ha) * ((v - a) / (b - a)).clamp(0.0, 1.0);
        }
    }
    322.0
}

/// The speed's two colours, left to right (the number's and the bars' gradient).
pub(crate) fn speed_pair(v: f32, dark: bool) -> (Color32, Color32) {
    let h = speed_hue(v);
    let l = if dark { 0.70 } else { 0.46 };
    (
        hsl(h / 360.0, 0.9, l),
        hsl(((h + 28.0) % 360.0) / 360.0, 0.9, l),
    )
}

/// Text in a left-to-right gradient, its left edge at `x`, its middle at `cy`; returns its width.
#[allow(clippy::too_many_arguments)]
pub(crate) fn gradient_text(
    ui: &Ui,
    p: &egui::Painter,
    x: f32,
    cy: f32,
    text: &str,
    font: FontId,
    c1: Color32,
    c2: Color32,
) -> f32 {
    let g = p.layout_no_wrap(text.to_owned(), font, Color32::WHITE);
    let origin = pos2(x, cy - g.size().y / 2.0).round();
    let [tw, th] = ui.ctx().fonts(|f| f.font_image_size());
    let w = g.size().x.max(1.0);
    let mut m = egui::Mesh::default();
    for row in &g.rows {
        let base = m.vertices.len() as u32;
        for v in &row.row.visuals.mesh.vertices {
            let pos = origin + row.pos.to_vec2() + v.pos.to_vec2();
            let t = ((pos.x - origin.x) / w).clamp(0.0, 1.0);
            m.vertices.push(egui::epaint::Vertex {
                pos,
                uv: pos2(v.uv.x / tw as f32, v.uv.y / th as f32),
                color: c1.lerp_to_gamma(c2, t),
            });
        }
        m.indices
            .extend(row.row.visuals.mesh.indices.iter().map(|i| base + i));
    }
    p.add(m);
    g.size().x
}

/// A bar filled top to bottom from `top` to `bottom` (the connection bars).
pub(crate) fn gradient_bar(p: &egui::Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), top);
    m.colored_vertex(r.right_top(), top);
    m.colored_vertex(r.right_bottom(), bottom);
    m.colored_vertex(r.left_bottom(), bottom);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

pub(crate) fn hsl(h: f32, s: f32, l: f32) -> Color32 {
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let f = |t: f32| {
        let t = t.rem_euclid(1.0);
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v * 255.0).round() as u8
    };
    Color32::from_rgb(f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0))
}

pub(crate) fn speed_word(v: f32) -> &'static str {
    if v <= 0.05 {
        ""
    } else if v < 5.0 {
        // i18n: Calm: how fast downloads are going, beside the speed: slow and even
        "Steady"
    } else if v < 11.0 {
        // i18n: Calm: how fast downloads are going: quick
        "Fast"
    } else if v < 17.0 {
        // i18n: Calm: how fast downloads are going: very quick
        "Very fast"
    } else {
        // i18n: Calm: how fast downloads are going: as fast as it gets
        "Blazing"
    }
}

impl App {
    /// The main window in the Calm layout (View → Interface → Calm).
    pub(super) fn paint_calm(&mut self, ui: &mut Ui, full: Rect) {
        let ctx = ui.ctx().clone();
        let p = pal();
        let painter = ui.painter().clone();
        let mut chosen: Option<(Cmd, Option<u64>)> = None;
        let mut popup_at: Option<(Popup, Pos2)> = None;
        let mut open_bar = false;
        let now = Instant::now();

        // State kept between frames, and the speed sampled for the wave.
        let sid = Id::unique("calm-state");
        let mut st: CalmState = ctx.data_mut(|d| d.get_temp::<CalmState>(sid).unwrap_or_default());
        let running: Vec<&Item> = self.items.iter().filter(|i| i.live.is_some()).collect();
        let total_rate: f64 = running.iter().map(|i| i.rate()).sum();
        let total_mb = (total_rate / 1e6) as f32;
        if st
            .sampled
            .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(700))
        {
            st.sampled = Some(now);
            // Idle reads as a small resting value (as the prototype does), so the wave always shows.
            st.wave.push(if total_mb < 0.05 { 0.2 } else { total_mb });
            if st.wave.len() > 60 {
                st.wave.remove(0);
            }
            if st.wave.len() < 2 {
                let first = st.wave[0];
                st.wave.insert(0, first);
            }
        }
        st.shown += (total_mb - st.shown) * 0.12;
        if (st.shown - total_mb).abs() < 0.01 {
            st.shown = total_mb;
        }
        st.shown = st.shown.max(0.0);
        // Per-connection speeds of the running downloads (the bars beside the speed).
        let lanes: Vec<f32> = running
            .iter()
            .flat_map(|i| {
                i.snap
                    .as_ref()
                    .map(|s| {
                        s.connections
                            .iter()
                            .filter(|c| c.speed > 0)
                            .map(|c| c.speed as f32)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
            })
            .collect();
        let conns = lanes.len();
        let running_n = running.len();
        let left_all = running
            .iter()
            .filter_map(|i| i.seconds_left())
            .fold(0.0f64, f64::max);
        let (done_sum, size_sum) = running.iter().fold((0u64, 0u64), |(d, s), i| {
            (d + i.downloaded, s + i.size.unwrap_or(i.downloaded))
        });
        let overall = if size_sum > 0 {
            done_sum as f32 / size_sum as f32
        } else {
            0.0
        };
        drop(running);

        // Background.
        painter.rect_filled(full, CornerRadius::ZERO, p.bg);
        let mini = self.settings.calm_mini;
        if mini && !st.mini_sized {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(440.0, 600.0)));
        }
        st.mini_sized = true;
        let side_w = if self.show_categories && !mini {
            SIDE_W
        } else {
            0.0
        };
        let main = Rect::from_min_max(pos2(full.left() + side_w, full.top()), full.max);

        // ---- sidebar -----------------------------------------------------------------------
        if side_w > 0.0 {
            let side = Rect::from_min_max(full.min, pos2(full.left() + side_w, full.bottom()));
            painter.rect_filled(side, CornerRadius::ZERO, p.side);
            painter.line_segment(
                [side.right_top(), side.right_bottom()],
                Stroke::new(1.0, p.line),
            );
            // The logo with the "modern" sparkle, and the full name.
            // The top row: the window buttons on the left (macOS), hiding the sidebar on the right.
            let hide = Rect::from_center_size(
                pos2(side.right() - 24.0, side.top() + BAR_H / 2.0),
                vec2(28.0, 28.0),
            );
            let top_row = Rect::from_min_max(side.min, pos2(side.right(), side.top() + BAR_H));
            drag_window(ui, top_row, "calm-drag-side");
            let hr = ui.interact(hide, Id::unique("calm-hide-side"), Sense::click());
            if hr.hovered() {
                painter.rect_filled(hide, CornerRadius::same(8), p.line);
                tip(ui, &p, hide, crate::i18n::t("Hide the sidebar"));
            }
            paint_icon(
                ui,
                &painter,
                "side",
                ic::SIDE,
                if hr.hovered() { p.ink } else { p.ink3 },
                Rect::from_center_size(hide.center(), vec2(17.0, 17.0)),
                1.8,
            );
            if hr.clicked() {
                chosen = Some((Cmd::CalmSidebar, None));
            }
            let logo = Rect::from_min_size(
                pos2(side.left() + 14.0, side.top() + 48.0),
                vec2(26.0, 26.0),
            );
            let img = egui::Image::new(egui::include_image!("../../assets/icons/app/mdm-64.png"));
            if let Ok(egui::load::TexturePoll::Ready { texture }) =
                img.load_for_size(&ctx, logo.size())
            {
                painter.image(
                    texture.id,
                    logo,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            // The logo carries the "modern" sparkle itself.
            let name_w = side_w - 16.0 - 26.0 - 8.0 - 12.0;
            text_mid(
                &painter,
                logo.right() + 8.0,
                logo.center().y,
                &[("Mister Download Manager", 13.0, p.ink)],
                name_w,
                true,
            );
            let mut y = side.top() + 80.0;
            let section = |painter: &egui::Painter, y: &mut f32, label: &str| {
                tracked(
                    painter,
                    side.left() + 20.0,
                    *y + 19.0,
                    &label.to_uppercase(),
                    medium(11.0),
                    p.ink3,
                    0.06,
                );
                *y += 32.0;
            };
            let count = |v: View| self.items.iter().filter(|i| self.in_view(v, i)).count();
            let nav = |ui: &Ui,
                       y: &mut f32,
                       key: &str,
                       label: &str,
                       icon: &str,
                       ink: Option<Color32>,
                       view: Option<View>,
                       cmd: Option<Cmd>,
                       n: Option<usize>,
                       chosen: &mut Option<(Cmd, Option<u64>)>,
                       cur_view: &mut View| {
                let r =
                    Rect::from_min_size(pos2(side.left() + 10.0, *y), vec2(side_w - 20.0, 32.0));
                let resp = ui.interact(r, Id::unique(("calm-nav", key)), Sense::click());
                let current = view.is_some_and(|v| v == *cur_view);
                if current {
                    painter.rect_filled(r, CornerRadius::same(8), p.soft);
                } else if resp.hovered() {
                    painter.rect_filled(r, CornerRadius::same(8), p.line);
                }
                let fg = if current {
                    p.accent_text
                } else if resp.hovered() {
                    p.ink
                } else {
                    p.ink2
                };
                let ic_ink = ink.unwrap_or(if current { p.accent_text } else { p.ink3 });
                paint_icon(
                    ui,
                    &painter,
                    key,
                    icon,
                    ic_ink,
                    Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), vec2(16.5, 16.5)),
                    1.8,
                );
                text_mid(
                    &painter,
                    r.left() + 35.0,
                    r.center().y,
                    &[(label, 13.5, fg)],
                    r.width() - 70.0,
                    current,
                );
                if let Some(n) = n {
                    painter.text(
                        pos2(r.right() - 10.0, r.center().y),
                        Align2::RIGHT_CENTER,
                        n.to_string(),
                        font(12.0),
                        if current { p.accent_text } else { p.ink3 },
                    );
                }
                if resp.clicked() {
                    if let Some(v) = view {
                        *cur_view = v;
                    }
                    if let Some(c) = cmd {
                        *chosen = Some((c, None));
                    }
                }
                *y += 33.0;
            };
            let mut cur = self.view;
            // i18n: Calm sidebar: section heading for the views of the list
            section(&painter, &mut y, crate::i18n::t("Library"));
            let lib = [
                ("all", crate::i18n::t("All"), ic::ALL, View::All),
                // The prototype's "Downloading": everything not finished (counted without the
                // ones waiting in the queue, which Up next counts).
                (
                    "unfinished",
                    crate::i18n::t("Downloading"),
                    ic::BOLT,
                    View::Unfinished(None),
                ),
                // i18n: Calm sidebar: downloads waiting in the main queue
                (
                    "queue",
                    crate::i18n::t("Up next"),
                    ic::CLOCK,
                    View::Queue(0),
                ),
                // i18n: Calm sidebar: finished downloads
                (
                    "finished",
                    crate::i18n::t("Finished"),
                    ic::CHECK,
                    View::Finished(None),
                ),
            ];
            let lib_counts: Vec<usize> = lib
                .iter()
                .map(|(.., v)| match v {
                    View::Unfinished(None) => self
                        .items
                        .iter()
                        .filter(|i| !matches!(i.status, Status::Complete | Status::Queued))
                        .count(),
                    _ => count(*v),
                })
                .collect();
            for ((k, l, i, v), n) in lib.iter().zip(lib_counts) {
                nav(
                    ui,
                    &mut y,
                    k,
                    l,
                    i,
                    None,
                    Some(*v),
                    None,
                    Some(n),
                    &mut chosen,
                    &mut cur,
                );
            }
            // i18n: Calm sidebar: section heading for file types
            section(&painter, &mut y, crate::i18n::t("Types"));
            let types = [
                (
                    "t-video",
                    crate::i18n::t("Video"),
                    ic::VIDEO,
                    Category::Video,
                ),
                (
                    "t-music",
                    crate::i18n::t("Music"),
                    ic::MUSIC,
                    Category::Music,
                ),
                (
                    "t-docs",
                    crate::i18n::t("Documents"),
                    ic::DOCS,
                    Category::Documents,
                ),
                (
                    "t-zip",
                    crate::i18n::t("Compressed"),
                    ic::ZIP,
                    Category::Compressed,
                ),
                (
                    "t-apps",
                    crate::i18n::t("Programs"),
                    ic::APPS,
                    Category::Programs,
                ),
            ];
            let type_counts: Vec<usize> =
                types.iter().map(|(.., c)| count(View::Cat(*c))).collect();
            for ((k, l, i, c), n) in types.iter().zip(type_counts) {
                nav(
                    ui,
                    &mut y,
                    k,
                    l,
                    i,
                    Some(type_color(&p, *c)),
                    Some(View::Cat(*c)),
                    None,
                    Some(n),
                    &mut chosen,
                    &mut cur,
                );
            }
            // i18n: Calm sidebar: section heading for the scheduler and settings
            section(&painter, &mut y, crate::i18n::t("Tools"));
            nav(
                ui,
                &mut y,
                "sched",
                crate::i18n::t("Scheduler"),
                ic::SCHEDULER,
                None,
                None,
                Some(Cmd::Scheduler),
                None,
                &mut chosen,
                &mut cur,
            );
            nav(
                ui,
                &mut y,
                "opts",
                crate::i18n::t("Settings"),
                ic::OPTIONS,
                None,
                None,
                Some(Cmd::Options),
                None,
                &mut chosen,
                &mut cur,
            );
            if cur != self.view {
                self.view = cur;
            }

            // Storage: the downloads' volume, its types, its free space.
            let free = self.free_space();
            let dir = self
                .settings
                .category_dir(Category::General, &self.downloads);
            if st
                .total_at
                .is_none_or(|t| now.duration_since(t) >= Duration::from_secs(10))
            {
                st.total_at = Some(now);
                let at = dir
                    .ancestors()
                    .find(|d| d.is_dir())
                    .map(std::path::Path::to_owned);
                #[cfg(unix)]
                {
                    st.disk = at.as_deref().and_then(crate::unix::volume_name);
                    st.total = at.and_then(|d| crate::unix::volume_total(&d));
                }
                #[cfg(windows)]
                {
                    st.total = at.and_then(|d| crate::win32::volume_total(&d));
                }
            }
            if let (Some(free), Some(total)) = (free, st.total.filter(|t| *t > 0))
                && side.bottom() - y > 90.0
            {
                let card = Rect::from_min_max(
                    pos2(side.left() + 12.0, side.bottom() - 73.0),
                    pos2(side.right() - 12.0, side.bottom() - 17.0),
                );
                // A soft card, as in the prototype.
                painter.rect(
                    card,
                    CornerRadius::same(12),
                    if p.dark {
                        p.line
                    } else {
                        Color32::from_white_alpha(153)
                    },
                    Stroke::new(1.0, p.line2),
                    egui::StrokeKind::Inside,
                );
                let used = total.saturating_sub(free);
                let pct = (used as f64 / total as f64 * 100.0).round() as u32;
                // i18n: Calm sidebar: the disk downloads go to
                let disk = st
                    .disk
                    .clone()
                    .unwrap_or_else(|| crate::i18n::t("Download disk").to_owned());
                text_mid(
                    &painter,
                    card.left() + 14.0,
                    card.top() + 8.5,
                    &[(disk.as_str(), 11.5, p.ink2)],
                    card.width() * 0.6,
                    false,
                );
                // i18n: Calm sidebar: how full the disk is; {n} is a whole number of percent
                let full_txt =
                    crate::i18n::fmt(crate::i18n::t("{n}% full"), &[("n", &pct.to_string())]);
                painter.text(
                    pos2(card.right() - 14.0, card.top() + 8.5),
                    Align2::RIGHT_CENTER,
                    full_txt,
                    bold(11.5),
                    p.accent_text,
                );
                // The bar: the space in use, then the free space. (No split by type: the list's
                // files are only a sliver of what's on a disk, so a split would mislead.)
                let bar = Rect::from_min_size(
                    pos2(card.left() + 14.0, card.top() + 25.0),
                    vec2(card.width() - 28.0, 8.0),
                );
                painter.rect_filled(bar, CornerRadius::same(4), p.line);
                let painter_clip = painter.with_clip_rect(bar);
                let x = bar.left() + (used as f64 / total as f64 * bar.width() as f64) as f32;
                painter_clip.rect_filled(
                    Rect::from_min_max(bar.min, pos2(x, bar.bottom())),
                    CornerRadius::same(4),
                    if pct >= 95 { p.warn } else { p.accent },
                );
                // The free space: fine stripes.
                let fr = Rect::from_min_max(pos2(x, bar.top()), bar.max);
                let mut sx = fr.left() - fr.height();
                while sx < fr.right() {
                    painter_clip.line_segment(
                        [pos2(sx, fr.bottom()), pos2(sx + fr.height(), fr.top())],
                        Stroke::new(1.5, p.line2),
                    );
                    sx += 5.0;
                }
                let gb = |b: u64| {
                    if b >= 1_000_000_000 {
                        (format!("{:.0}", b as f64 / 1e9), "GB")
                    } else {
                        bytes(b)
                    }
                };
                let (fnum, funit) = gb(free);
                let (tnum, tunit) = gb(total);
                let parts = [
                    (format!("{fnum} {funit}"), 11.0, p.ink2),
                    // i18n: Calm sidebar: between the free space and the disk's size ("142 GB free of 494 GB")
                    (format!("  {}  ", crate::i18n::t("free of")), 11.0, p.ink3),
                    (format!("{tnum} {tunit}"), 11.0, p.ink3),
                ];
                let refs: Vec<(&str, f32, Color32)> =
                    parts.iter().map(|(t, s, c)| (t.as_str(), *s, *c)).collect();
                let g = line_galley(&painter, &refs, card.width());
                painter.galley(
                    pos2(card.center().x - g.size().x / 2.0, card.top() + 40.0),
                    g,
                    p.ink3,
                );
            }
        }

        // ---- toolbar ------------------------------------------------------------------------
        let bar = Rect::from_min_size(main.min, vec2(main.width(), BAR_H));
        drag_window(ui, bar, "calm-drag-bar");
        // Clear of the window buttons when the sidebar is hidden (macOS).
        let mut x = bar.left()
            + if side_w == 0.0 && cfg!(target_os = "macos") {
                86.0
            } else {
                14.0
            };
        let cy = bar.top() + 25.0;
        let btn = |ui: &Ui,
                   x: &mut f32,
                   key: &str,
                   label: &str,
                   icon: &str,
                   ink: Color32,
                   enabled: bool|
         -> bool {
            let r = Rect::from_center_size(pos2(*x + 15.0, cy), vec2(30.0, 30.0));
            let resp = ui.interact(r, Id::unique(("calm-tb", key)), Sense::click());
            let hot = resp.hovered();
            if hot && enabled {
                painter.rect_filled(r, CornerRadius::same(9), p.line);
            }
            if hot {
                tip(ui, &p, r, label);
            }
            // As the prototype: every tool in its colour, whether or not it applies right now.
            paint_icon(ui, &painter, key, icon, ink, r.shrink(6.0), 1.8);
            *x += 32.0;
            enabled && resp.clicked()
        };
        if side_w == 0.0 && !mini {
            // i18n: Calm: tooltip of the button that brings the sidebar back
            if btn(
                ui,
                &mut x,
                "side",
                crate::i18n::t("Show the sidebar"),
                ic::SIDE,
                p.ink3,
                true,
            ) {
                chosen = Some((Cmd::CalmSidebar, None));
            }
        }
        // i18n: Calm: tooltip of the button listing every menu (Tasks, File, Downloads, View, Help)
        let menu_btn = Rect::from_center_size(pos2(x + 15.0, cy), vec2(30.0, 30.0));
        if !mini
            && btn(
                ui,
                &mut x,
                "menu",
                crate::i18n::t("Menu"),
                ic::MENU,
                p.ink2,
                true,
            )
        {
            // A second click closes it.
            if matches!(self.popup, Some((Popup::AppMenu, ..))) {
                self.popup = None;
            } else {
                popup_at = Some((Popup::AppMenu, pos2(x - 32.0, bar.bottom() - 6.0)));
            }
        }
        let sep = |x: &mut f32| {
            painter.line_segment(
                [pos2(*x + 3.0, cy - 8.0), pos2(*x + 3.0, cy + 8.0)],
                Stroke::new(1.0, p.line2),
            );
            *x += 8.0;
        };
        if !mini {
            sep(&mut x);
        }
        let picked = self.chosen(None);
        let running_sel = picked.iter().any(|i| i.live.is_some());
        let resumable = picked.iter().any(|i| i.can_start());
        let deletable = picked.iter().any(|i| i.live.is_none());
        let can_stop_all = self.can_stop_all();
        let any_complete = self.items.iter().any(|i| i.status == Status::Complete);
        let q_running = self.queues.first().is_some_and(|q| q.running);
        let q_exists = !self.queues.is_empty();
        drop(picked);
        #[allow(clippy::type_complexity)]
        let tools: [(&str, &str, &str, Color32, bool, Option<Cmd>); 15] = [
            (
                "add-url",
                crate::i18n::t("Add URL"),
                ic::ADD_URL,
                hex(0x4f8dff),
                true,
                Some(Cmd::AddUrl),
            ),
            (
                "add-torrent",
                crate::i18n::t("Add Torrent"),
                ic::MAGNET,
                hex(0x9b72ff),
                true,
                Some(Cmd::OpenTorrentFile),
            ),
            ("", "", "", p.ink, false, None),
            (
                "resume",
                crate::i18n::t("Resume"),
                ic::RESUME,
                hex(0x22c55e),
                resumable,
                Some(Cmd::Resume),
            ),
            (
                "stop",
                crate::i18n::t("Stop"),
                ic::STOP,
                hex(0xef4444),
                running_sel,
                Some(Cmd::Stop),
            ),
            (
                "stop-all",
                crate::i18n::t("Stop All"),
                ic::STOP_ALL,
                hex(0xef4444),
                can_stop_all,
                Some(Cmd::StopAll),
            ),
            ("", "", "", p.ink, false, None),
            (
                "delete",
                crate::i18n::t("Delete"),
                ic::DELETE,
                hex(0xf43f5e),
                deletable,
                Some(Cmd::Remove),
            ),
            (
                "delete-done",
                crate::i18n::t("Delete Completed"),
                ic::DELETE_DONE,
                hex(0xf59e0b),
                any_complete,
                Some(Cmd::DeleteCompleted),
            ),
            ("", "", "", p.ink, false, None),
            (
                "options",
                crate::i18n::t("Options"),
                ic::OPTIONS,
                p.ink2,
                true,
                Some(Cmd::Options),
            ),
            (
                "scheduler",
                crate::i18n::t("Scheduler"),
                ic::SCHEDULER,
                hex(0xf97316),
                true,
                Some(Cmd::Scheduler),
            ),
            ("", "", "", p.ink, false, None),
            (
                "start-queue",
                crate::i18n::t("Start Queue"),
                ic::START_QUEUE,
                hex(0x14b8a6),
                q_exists && !q_running,
                Some(Cmd::StartQueue(0)),
            ),
            (
                "stop-queue",
                crate::i18n::t("Stop Queue"),
                ic::STOP_QUEUE,
                hex(0x14b8a6),
                q_running,
                Some(Cmd::StopQueue(0)),
            ),
        ];
        for (k, l, i, c, e, cmd) in tools {
            // The mini window keeps the five it needs most.
            if mini && !matches!(k, "add-url" | "resume" | "stop" | "stop-all" | "delete") {
                continue;
            }
            if k.is_empty() {
                sep(&mut x);
                continue;
            }
            if btn(ui, &mut x, k, l, i, c, e) {
                chosen = cmd.map(|c| (c, None));
            }
        }
        // The mini window's switch, at the very end.
        let mr = Rect::from_center_size(pos2(bar.right() - 12.0 - 14.0, cy), vec2(28.0, 28.0));
        let mresp = ui.interact(mr, Id::unique("calm-mini"), Sense::click());
        if mresp.hovered() {
            painter.rect_filled(mr, CornerRadius::same(8), p.line);
            tip(
                ui,
                &p,
                mr,
                if mini {
                    // i18n: Calm: tooltip of the button that brings back the full window
                    crate::i18n::t("Full window")
                } else {
                    // i18n: Calm: tooltip of the button that shrinks the window to the list alone
                    crate::i18n::t("Mini window")
                },
            );
        }
        paint_icon(
            ui,
            &painter,
            if mini { "max" } else { "mini" },
            if mini { ic::MAX } else { ic::MINI },
            if mresp.hovered() { p.ink } else { p.ink3 },
            Rect::from_center_size(mr.center(), vec2(16.0, 16.0)),
            1.8,
        );
        if mresp.clicked() {
            let now_size = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size()));
            if mini {
                let to = st.full_size.take().unwrap_or(vec2(1160.0, 720.0));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(to));
            } else {
                st.full_size = now_size;
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(440.0, 600.0)));
            }
            self.settings.calm_mini = !mini;
            self.dirty = true;
            ctx.request_repaint();
        }
        // Search: a slim field before it, as much as is left (Find); in the mini window a
        // button.
        let s_right = mr.left() - 6.0;
        let s_left = if mini {
            s_right - 28.0
        } else {
            (x + 20.0).max(s_right - 190.0)
        };
        if s_right - s_left >= 28.0 {
            let half = if mini { 14.0 } else { 15.0 };
            let sr = Rect::from_min_max(pos2(s_left, cy - half), pos2(s_right, cy + half));
            let resp = ui.interact(sr, Id::unique("calm-search"), Sense::click());
            painter.rect_filled(
                sr,
                CornerRadius::same(9),
                if resp.hovered() { p.line2 } else { p.line },
            );
            paint_icon(
                ui,
                &painter,
                "search",
                ic::SEARCH,
                p.ink3,
                Rect::from_center_size(
                    pos2(
                        if mini {
                            sr.center().x
                        } else {
                            sr.left() + 16.0
                        },
                        cy,
                    ),
                    vec2(15.0, 15.0),
                ),
                1.8,
            );
            if sr.width() > 70.0 {
                // i18n: Calm: the search field's placeholder (finds downloads by name)
                text_mid(
                    &painter,
                    sr.left() + 30.0,
                    cy,
                    &[(crate::i18n::t("Search…"), 12.5, p.ink3)],
                    sr.width() - 40.0,
                    false,
                );
            }
            if sr.width() > 120.0 {
                let k = if cfg!(target_os = "macos") {
                    "⌘K"
                } else {
                    "Ctrl+K"
                };
                let kw = text_width(&painter, k, 10.5) + 10.0;
                let kr =
                    Rect::from_center_size(pos2(sr.right() - 8.0 - kw / 2.0, cy), vec2(kw, 18.0));
                painter.rect_stroke(
                    kr,
                    CornerRadius::same(5),
                    Stroke::new(1.0, p.line2),
                    StrokeKind::Inside,
                );
                painter.text(kr.center(), Align2::CENTER_CENTER, k, font(10.5), p.ink3);
            }
            if resp.clicked() {
                open_bar = true;
            }
        }

        // ---- island -------------------------------------------------------------------------
        let island_y = bar.top() + 48.0;
        let island_rect;
        let mut speed_rect = Rect::NOTHING;
        {
            let (t, s) = if running_n > 0 {
                let done_by = chrono_like_clock(left_all);
                (
                    crate::i18n::tn(running_n as u64, "{n} downloading", "{n} downloading"),
                    format!("{} MB/s · {}", mb(total_rate), done_by),
                )
            } else {
                // i18n: Calm: the island when nothing is downloading
                (
                    crate::i18n::t("All caught up").to_owned(),
                    crate::i18n::t("Nothing downloading").to_owned(),
                )
            };
            let tw = painter
                .layout_no_wrap(t.clone(), medium(13.0), Color32::WHITE)
                .size()
                .x;
            let sw = text_width(&painter, &s, 12.0);
            // Idle, the prototype's island has no ring: 14 of padding each side, 35 high.
            let idle = running_n == 0;
            let (w, h) = if idle {
                (14.0 + tw + 12.0 + sw + 14.0, 35.0)
            } else {
                (6.0 + 28.0 + 12.0 + tw + 12.0 + sw + 13.0, 38.0)
            };
            let r = Rect::from_min_size(
                pos2(main.center().x - w.min(main.width() - 40.0) / 2.0, island_y),
                vec2(w.min(main.width() - 40.0), h),
            );
            island_rect = r;
            let ir = ui.interact(r, Id::unique("calm-island"), Sense::click());
            if ir.hovered() && running_n > 0 {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if ir.clicked() && running_n > 0 {
                st.pop = if st.pop == 1 { 0 } else { 1 };
            }
            painter.rect_filled(
                r.translate(vec2(0.0, 3.0)),
                CornerRadius::same((h / 2.0) as u8),
                alpha(Color32::BLACK, if p.dark { 0.35 } else { 0.18 }),
            );
            painter.rect_filled(r, CornerRadius::same((h / 2.0) as u8), p.island);
            let rc = pos2(r.left() + 6.0 + 14.0, r.center().y);
            if !idle {
                painter.circle_stroke(rc, 12.0, Stroke::new(4.0, alpha(p.island_ink2, 0.30)));
            }
            if running_n > 0 && overall > 0.0 {
                let pts = arc_points(
                    rc,
                    12.0,
                    -std::f32::consts::FRAC_PI_2,
                    std::f32::consts::TAU * overall.clamp(0.0, 1.0),
                );
                painter.add(egui::Shape::line(pts, Stroke::new(4.0, p.accent)));
            }
            // The arrow into the tray inside the ring (the prototype's).
            if running_n > 0 {
                paint_icon(
                    ui,
                    &painter,
                    "isl-drop",
                    ic::DROP,
                    p.accent,
                    Rect::from_center_size(rc, vec2(13.0, 13.0)),
                    2.2,
                );
            }
            let tx = r.left() + if idle { 14.0 } else { 6.0 + 28.0 + 12.0 };
            text_mid(
                &painter,
                tx,
                r.center().y,
                &[(t.as_str(), 13.0, p.island_ink)],
                tw + 2.0,
                Weight::Medium,
            );
            text_mid(
                &painter,
                tx + tw + 12.0,
                r.center().y,
                &[(s.as_str(), 12.0, p.island_ink2)],
                r.right() - (tx + tw + 12.0) - 10.0,
                false,
            );
        }

        if !mini {
            // ---- title, summary and speed ------------------------------------------------------
            let head_top = island_y + 34.0; // the prototype's head: its title centred 94 below the toolbar's top
            let title = self.view_title();
            tracked(
                &painter,
                main.left() + 26.0,
                head_top + 12.5,
                &title,
                bold(24.0),
                p.ink,
                -0.03,
            );
            let summary = self.calm_summary(running_n, &lanes);
            text_mid(
                &painter,
                main.left() + 26.0,
                head_top + 39.5,
                &[(summary.as_str(), 12.0, p.ink3)],
                main.width() - 300.0,
                false,
            );
            // The speed, its colour and its connections.
            let v = st.shown;
            let sc = if v > 0.05 {
                speed_color(v, p.dark)
            } else {
                p.ink2
            };
            let num = format!("{v:.1}");
            let unit_w = text_width(&painter, "MB/s", 12.0);
            let num_w = painter
                .layout_no_wrap(num.clone(), bold(24.0), Color32::WHITE)
                .size()
                .x;
            let right = main.right() - 26.0;
            let num_x = right - unit_w - 6.0 - num_w;
            let (s1, s2) = speed_pair(v, p.dark);
            if v > 0.05 {
                gradient_text(
                    ui,
                    &painter,
                    num_x,
                    head_top + 13.5,
                    &num,
                    bold(24.0),
                    s1,
                    s2,
                );
            } else {
                painter.text(
                    pos2(num_x, head_top + 13.5),
                    Align2::LEFT_CENTER,
                    &num,
                    bold(24.0),
                    sc,
                );
            }
            painter.text(
                pos2(right, head_top + 17.0),
                Align2::RIGHT_CENTER,
                "MB/s",
                font(12.0),
                p.ink3,
            );
            let word = speed_word(v);
            let conns_txt = crate::i18n::tn(conns as u64, "{n} connection", "{n} connections");
            let word_w = if word.is_empty() {
                0.0
            } else {
                painter
                    .layout_no_wrap(crate::i18n::t(word).to_owned(), bold(11.5), Color32::WHITE)
                    .size()
                    .x
                    + 14.0
            };
            let cap_y = head_top + 44.0;
            // The number and its caption make one block; the bars stand left of it.
            let cap_w = word_w + text_width(&painter, &conns_txt, 11.5);
            let block_left = num_x.min(right - cap_w);
            // The speed block opens the connections pop-over.
            speed_rect = Rect::from_min_max(
                pos2(block_left - 14.0 - 40.0 * 5.0, head_top + 2.0),
                pos2(right + 8.0, head_top + 54.0),
            );
            let sresp = ui.interact(
                Rect::from_min_max(
                    pos2(block_left - 8.0, head_top + 2.0),
                    pos2(right + 8.0, head_top + 54.0),
                ),
                Id::unique("calm-speed"),
                Sense::click(),
            );
            if sresp.hovered() {
                painter.rect_filled(sresp.rect, CornerRadius::same(12), p.line);
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if sresp.clicked() {
                st.pop = if st.pop == 2 { 0 } else { 2 };
            }
            painter.text(
                pos2(right - word_w, cap_y),
                Align2::RIGHT_CENTER,
                &conns_txt,
                font(11.5),
                p.ink3,
            );
            if !word.is_empty() {
                painter.text(
                    pos2(right, cap_y),
                    Align2::RIGHT_CENTER,
                    crate::i18n::t(word),
                    bold(11.5),
                    sc,
                );
                painter.text(
                    pos2(right - word_w + 7.0, cap_y),
                    Align2::CENTER_CENTER,
                    "·",
                    font(11.5),
                    p.ink3,
                );
            }
            // The connections as bars, each one's height its speed.
            if !lanes.is_empty() {
                let maxl = lanes.iter().cloned().fold(1.0, f32::max);
                let n = lanes.len().min(40);
                let bw = 3.0;
                let gap = 2.0;
                let lx = block_left - 14.0 - n as f32 * (bw + gap);
                for (k, l) in lanes.iter().take(n).enumerate() {
                    let h = 5.0 + 21.0 * (l / maxl).clamp(0.15, 1.0);
                    let r = Rect::from_min_max(
                        pos2(lx + k as f32 * (bw + gap), head_top + 48.0 - h),
                        pos2(lx + k as f32 * (bw + gap) + bw, head_top + 48.0),
                    );
                    let (t1, b1) = (
                        s2,
                        if p.dark {
                            hsl(speed_hue(v) / 360.0, 0.88, 0.60)
                        } else {
                            hsl(speed_hue(v) / 360.0, 0.88, 0.40)
                        },
                    );
                    gradient_bar(&painter, r, t1, b1);
                }
            }

            // ---- speed wave ---------------------------------------------------------------------
            let wave =
                Rect::from_min_size(pos2(main.left(), head_top + 50.0), vec2(main.width(), 44.0));
            if st.wave.len() >= 2 {
                let mx = st.wave.iter().cloned().fold(0.2, f32::max) * 1.25;
                let n = st.wave.len();
                let mut pts = Vec::with_capacity(n * 4);
                for k in 0..n - 1 {
                    for j in 0..4 {
                        let t = j as f32 / 4.0;
                        let tt = (1.0 - (t * std::f32::consts::PI).cos()) / 2.0;
                        let v = st.wave[k] * (1.0 - tt) + st.wave[k + 1] * tt;
                        let x = wave.left() + (k as f32 + t) / (n - 1) as f32 * wave.width();
                        pts.push(pos2(
                            x,
                            wave.bottom() - 2.0 - v / mx * (wave.height() - 6.0),
                        ));
                    }
                }
                pts.push(pos2(
                    wave.right(),
                    wave.bottom() - 2.0 - st.wave[n - 1] / mx * (wave.height() - 6.0),
                ));
                let mut m = egui::Mesh::default();
                for (k, pt) in pts.iter().enumerate() {
                    m.colored_vertex(*pt, alpha(p.accent, 0.26));
                    m.colored_vertex(pos2(pt.x, wave.bottom()), alpha(p.accent, 0.0));
                    if k > 0 {
                        let a = (k * 2) as u32;
                        m.add_triangle(a - 2, a - 1, a);
                        m.add_triangle(a - 1, a, a + 1);
                    }
                }
                painter.add(m);
                painter.add(egui::Shape::line(pts, Stroke::new(1.8, p.accent)));
            }
        }

        // ---- the list -----------------------------------------------------------------------
        // Below the island, the head and the wave (the mini window: the island alone).
        let list_top = if mini {
            island_y + 42.0 // the island and a little room
        } else {
            island_y + 34.0 + 94.0 // under the head and the wave
        };
        let list_rect = Rect::from_min_max(
            pos2(main.left(), list_top),
            pos2(main.right(), main.bottom()),
        );
        let shown: Vec<&Item> = self.view_items();
        let mut infos: Vec<RowInfo> = shown
            .iter()
            .map(|it| RowInfo {
                id: it.id,
                name: it.file_name.clone(),
                status: it.status,
                live: it.live.is_some(),
                frac: it.fraction(),
                size: it.size,
                done: it.downloaded,
                rate: it.rate(),
                left: it.seconds_left(),
                finished: it.finished.as_deref().map(when_text).unwrap_or_default(),
                url: it.url.to_string(),
                error: it.error.clone().unwrap_or_default(),
            })
            .collect();
        drop(shown);
        // Unsorted, the newest first (the prototype's "Date added ↓").
        if self.list.sort.is_none() {
            infos.reverse();
        }
        let ids: Vec<u64> = infos.iter().map(|r| r.id).collect();
        self.selection.retain(&ids);
        let groups = [Group::Active, Group::Next, Group::Done];
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(list_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.set_clip_rect(list_rect);
        let mut row_events: Vec<(u64, RowEvent)> = Vec::new();
        // Each row's place this frame, for selecting by dragging a box over them (as IDM's list).
        let mut row_rects: Vec<(u64, Rect)> = Vec::new();
        let mut band_pick: Option<(Vec<u64>, bool)> = None;
        let mut sort_at: Option<Pos2> = None;
        let (sort_col, sort_asc) = self.list.sort.unwrap_or((super::list::ADDED, false));
        let sort_name = match sort_col {
            0 => crate::i18n::t("Name"),
            2 => crate::i18n::t("Size"),
            3 => crate::i18n::t("Progress"),
            4 => crate::i18n::t("Time left"),
            5 => crate::i18n::t("Speed"),
            _ => crate::i18n::t("Date added"),
        };
        egui::ScrollArea::vertical()
            .id_salt("calm-list")
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                // The box selection's layer, under the rows: a row takes clicks (and right-clicks),
                // a press and drag anywhere falls through to it.
                let content_top = ui.cursor().min;
                let band = ui.interact(ui.clip_rect(), Id::unique("calm-band"), Sense::drag());
                let w = ui.available_width();
                let lp = ui.painter().clone();
                let mut first = true;
                for g in groups {
                    let rows: Vec<&RowInfo> =
                        infos.iter().filter(|r| group_of(r.status) == g).collect();
                    if rows.is_empty() {
                        continue;
                    }
                    // The first heading has the list's top room above it (and the sort button).
                    let (gh, label_y) = if first { (44.0, 27.0) } else { (35.0, 21.5) };
                    let (gr, _) = ui.allocate_exact_size(vec2(w, gh), Sense::hover());
                    // The sort button, at the first heading's right.
                    if first && !mini {
                        let arrow = if sort_asc { "↑" } else { "↓" };
                        let tw =
                            text_width(&lp, sort_name, 11.5) + 6.0 + text_width(&lp, arrow, 11.5);
                        let br = Rect::from_min_max(
                            pos2(
                                gr.right() - 14.0 - 8.0 - tw - 17.0 - 8.0,
                                gr.top() + label_y - 11.0,
                            ),
                            pos2(gr.right() - 14.0, gr.top() + label_y + 11.0),
                        );
                        let resp = ui.interact(br, Id::unique("calm-sort"), Sense::click());
                        let ink = if resp.hovered() { p.ink } else { p.ink3 };
                        if resp.hovered() {
                            lp.rect_filled(br, CornerRadius::same(7), p.line);
                        }
                        paint_icon(
                            ui,
                            &lp,
                            "sort",
                            ic::SORT,
                            ink,
                            Rect::from_center_size(
                                pos2(br.left() + 14.0, br.center().y),
                                vec2(12.0, 12.0),
                            ),
                            2.0,
                        );
                        let tx = br.left() + 25.0;
                        let nw = text_mid(
                            &lp,
                            tx,
                            br.center().y,
                            &[(sort_name, 11.5, ink)],
                            200.0,
                            false,
                        );
                        text_mid(
                            &lp,
                            tx + nw + 5.0,
                            br.center().y,
                            &[(arrow, 11.5, ink)],
                            20.0,
                            false,
                        );
                        if resp.clicked() {
                            sort_at = Some(br.left_bottom() + vec2(0.0, 4.0));
                        }
                    }
                    first = false;
                    let label = match g {
                        // i18n: Calm list: heading of the running, stopped and failed downloads
                        Group::Active => crate::i18n::t("Downloading"),
                        // i18n: Calm list: heading of the downloads waiting their turn
                        Group::Next => crate::i18n::t("Up next"),
                        // i18n: Calm list: heading of the finished downloads
                        Group::Done => crate::i18n::t("Finished"),
                    };
                    let lw = tracked(
                        &lp,
                        gr.left() + 22.0,
                        gr.top() + label_y,
                        &label.to_uppercase(),
                        font(10.5),
                        p.ink3,
                        0.08,
                    );
                    lp.text(
                        pos2(gr.left() + 22.0 + lw + 8.0, gr.top() + label_y),
                        Align2::LEFT_CENTER,
                        rows.len().to_string(),
                        font(10.5),
                        alpha(p.ink3, 0.8),
                    );
                    for (k, r) in rows.iter().enumerate() {
                        let card = g == Group::Active;
                        let (outer, _) = ui.allocate_exact_size(
                            vec2(w, if card { CARD_H + 5.0 } else { ROW_H }),
                            Sense::hover(),
                        );
                        let rr = Rect::from_min_max(
                            pos2(outer.left() + 14.0, outer.top()),
                            pos2(
                                outer.right() - 14.0,
                                outer.top() + if card { CARD_H } else { ROW_H },
                            ),
                        );
                        if let Some(ev) = draw_row(
                            ui,
                            &lp,
                            &p,
                            rr,
                            r,
                            card,
                            k % 2 == 1,
                            k > 0 && !card,
                            self.selection.contains(r.id),
                            mini,
                        ) {
                            row_events.push((r.id, ev));
                        }
                        row_rects.push((r.id, rr));
                    }
                }
                if infos.is_empty() {
                    let (er, _) = ui.allocate_exact_size(vec2(w, 120.0), Sense::hover());
                    // i18n: Calm: the empty list's message
                    lp.text(
                        er.center(),
                        Align2::CENTER_CENTER,
                        crate::i18n::t("Nothing here yet. Add a URL to start."),
                        font(13.0),
                        p.ink3,
                    );
                }
                ui.add_space(12.0);
                // Selecting by dragging: a press anywhere in the list (a row takes only clicks)
                // and a drag draw a box; every row it touches is selected (with ⌘/Ctrl or Shift,
                // added to what was).
                let band_id = Id::unique("calm-band-from");
                if band.drag_started_by(egui::PointerButton::Primary)
                    && let Some(q) = band.interact_pointer_pos()
                {
                    // Kept in the list's own coordinates, so scrolling while dragging is fine.
                    let from = q - content_top;
                    ui.data_mut(|d| d.insert_temp(band_id, from));
                }
                if band.dragged_by(egui::PointerButton::Primary)
                    && let (Some(from), Some(q)) = (
                        ui.data(|d| d.get_temp::<egui::Vec2>(band_id)),
                        band.interact_pointer_pos(),
                    )
                {
                    let r = Rect::from_two_pos(content_top + from, q);
                    let picked: Vec<u64> = row_rects
                        .iter()
                        .filter(|(_, rr)| rr.intersects(r))
                        .map(|(id, _)| *id)
                        .collect();
                    let add = ui.input(|i| i.modifiers.command || i.modifiers.shift);
                    band_pick = Some((picked, add));
                    let clip = ui.painter().with_clip_rect(ui.clip_rect());
                    clip.rect(
                        r,
                        CornerRadius::same(4),
                        alpha(p.accent, 0.12),
                        Stroke::new(1.0, alpha(p.accent, 0.6)),
                        StrokeKind::Inside,
                    );
                    // Near the list's top or bottom edge, it scrolls on.
                    let edge = ui.clip_rect();
                    if q.y > edge.bottom() - 24.0 {
                        ui.scroll_with_delta(vec2(0.0, -12.0));
                    } else if q.y < edge.top() + 24.0 {
                        ui.scroll_with_delta(vec2(0.0, 12.0));
                    }
                    ui.ctx().request_repaint();
                }
                if band.drag_stopped() {
                    ui.data_mut(|d| d.remove::<egui::Vec2>(band_id));
                }
            });
        if let Some((picked, add)) = band_pick {
            if add {
                let mut all: Vec<u64> = self.selection.ids().to_vec();
                for id in picked {
                    if !all.contains(&id) {
                        all.push(id);
                    }
                }
                self.selection.set_many(&all);
            } else {
                self.selection.set_many(&picked);
            }
        }
        if let Some(at) = sort_at {
            popup_at = Some((Popup::CalmSort, at));
        }
        for (id, ev) in row_events {
            match ev {
                RowEvent::Click(toggle) => {
                    if toggle {
                        if let Some(i) = ids.iter().position(|x| *x == id) {
                            self.selection
                                .apply(crate::selection::Pick::Toggle(i), &ids);
                        }
                    } else {
                        self.selection.set(id);
                    }
                }
                RowEvent::Double => {
                    self.selection.set(id);
                    let complete = self
                        .items
                        .iter()
                        .any(|it| it.id == id && it.status == Status::Complete);
                    if complete && !self.settings.double_click_open {
                        self.properties(id);
                    } else {
                        self.open_item(id);
                    }
                }
                RowEvent::Context(at) => {
                    if !self.selection.contains(id) {
                        self.selection.set(id);
                    }
                    popup_at = Some((Popup::Item(Some(id)), at));
                }
                RowEvent::Action(cmd) => chosen = Some((cmd, Some(id))),
            }
        }

        // ---- pop-overs ----------------------------------------------------------------------
        if st.pop == 1 && running_n == 0 {
            st.pop = 0;
        }
        if st.pop == 1 {
            let rows: Vec<(String, f32, String)> = self
                .items
                .iter()
                .filter(|i| i.live.is_some())
                .map(|i| {
                    (
                        i.file_name.clone(),
                        i.fraction().unwrap_or(0.0) as f32,
                        i.seconds_left().map(eta).unwrap_or_default(),
                    )
                })
                .collect();
            let (keep, cmd) = island_pop(&ctx, &p, island_rect, &rows);
            if !keep {
                st.pop = 0;
            }
            if cmd.is_some() {
                chosen = cmd.map(|c| (c, None));
                st.pop = 0;
            }
        } else if st.pop == 2 {
            let limit = self.settings.connection_limit();
            let mut n = self.settings.max_connections.clamp(1, limit);
            let keep = conns_pop(&ctx, &p, speed_rect, &mut n, limit);
            if n != self.settings.max_connections {
                self.settings.max_connections = n;
                self.dirty = true;
            }
            if !keep {
                st.pop = 0;
            }
        }

        ctx.data_mut(|d| d.insert_temp(sid, st));
        if running_n > 0 {
            ctx.request_repaint_after(Duration::from_millis(60));
        }

        // ---- the finished toast (the prototype's): a download done, in the window's corner ---
        if !mini && let Some((tid, since)) = self.calm_toast {
            let now_t = ctx.input(|i| i.time);
            // Its time starts when it is first seen (a window in the Dock or the tray draws
            // nothing until it is looked at).
            let since = if since.is_nan() { now_t } else { since };
            self.calm_toast = Some((tid, since));
            let found = self
                .items
                .iter()
                .find(|i| i.id == tid)
                .map(|i| (i.file_name.clone(), i.size.unwrap_or(i.downloaded)));
            let age = now_t - since;
            match found {
                Some((name, size)) if age < 8.0 => {
                    let painter = ctx.layer_painter(egui::LayerId::new(
                        egui::Order::Foreground,
                        Id::unique("calm-toast"),
                    ));
                    let (n, u) = bytes(size);
                    // i18n: Calm's finished toast: under the file's name, before its size
                    let sub = format!("{} · {n} {u}", crate::i18n::t("Downloaded"));
                    // i18n: Calm's finished toast: opens the file
                    let open_l = crate::i18n::t("Open");
                    let name_w =
                        text_width(&painter, &name, 13.0).max(text_width(&painter, &sub, 12.0));
                    let open_w = text_width(&painter, open_l, 13.0) + 20.0;
                    let w = (12.0
                        + 30.0
                        + 12.0
                        + name_w.min(360.0)
                        + 12.0
                        + open_w
                        + 8.0
                        + 34.0
                        + 10.0)
                        .min(main.width() - 40.0);
                    let h = 54.0;
                    let r = Rect::from_min_size(
                        pos2(main.right() - 20.0 - w, main.bottom() - 24.0 - h),
                        vec2(w, h),
                    );
                    let resp = ui.interact(r, Id::unique("calm-toast-area"), Sense::click());
                    // Pointed at, it stays.
                    if resp.hovered() {
                        self.calm_toast = Some((tid, now_t - 1.0));
                    }
                    painter.rect_filled(
                        r.translate(vec2(0.0, 8.0)),
                        CornerRadius::same(16),
                        alpha(Color32::BLACK, if p.dark { 0.35 } else { 0.18 }),
                    );
                    painter.rect(
                        r,
                        CornerRadius::same(16),
                        p.island,
                        Stroke::new(1.0, p.line2),
                        StrokeKind::Inside,
                    );
                    let okc = pos2(r.left() + 12.0 + 15.0, r.center().y);
                    painter.circle_filled(okc, 15.0, p.ok);
                    paint_icon(
                        ui,
                        &painter,
                        "toast-ok",
                        ic::CHECK,
                        Color32::WHITE,
                        Rect::from_center_size(okc, vec2(16.0, 16.0)),
                        2.6,
                    );
                    let tx = okc.x + 15.0 + 12.0;
                    let folder_r = Rect::from_min_size(
                        pos2(r.right() - 10.0 - 34.0, r.center().y - 15.0),
                        vec2(34.0, 30.0),
                    );
                    let open_r = Rect::from_min_size(
                        pos2(folder_r.left() - 8.0 - open_w, r.center().y - 15.0),
                        vec2(open_w, 30.0),
                    );
                    let tw = open_r.left() - 12.0 - tx;
                    text_mid_w(
                        &painter,
                        tx,
                        r.center().y - 8.5,
                        &[(name.as_str(), 13.0, p.island_ink, Weight::Medium)],
                        tw,
                    );
                    text_mid(
                        &painter,
                        tx,
                        r.center().y + 9.0,
                        &[(sub.as_str(), 12.0, p.island_ink2)],
                        tw,
                        false,
                    );
                    let mut clicked_btn = None;
                    for (k, br) in [(0, open_r), (1, folder_r)] {
                        let b = ui.interact(br, Id::unique(("calm-toast-btn", k)), Sense::click());
                        let fill = if b.hovered() { 0.28 } else { 0.18 };
                        painter.rect_filled(
                            br,
                            CornerRadius::same(9),
                            alpha(Color32::from_gray(127), fill),
                        );
                        if b.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if b.clicked() {
                            clicked_btn = Some(k);
                        }
                    }
                    text_mid_w(
                        &painter,
                        open_r.center().x - (open_w - 20.0) / 2.0,
                        open_r.center().y,
                        &[(open_l, 13.0, p.island_ink, Weight::Medium)],
                        open_w,
                    );
                    paint_icon(
                        ui,
                        &painter,
                        "toast-folder",
                        ic::FOLDER,
                        p.island_ink,
                        Rect::from_center_size(folder_r.center(), vec2(16.0, 16.0)),
                        1.8,
                    );
                    match clicked_btn {
                        Some(0) => {
                            chosen = Some((Cmd::Open, Some(tid)));
                            self.calm_toast = None;
                        }
                        Some(_) => {
                            chosen = Some((Cmd::OpenFolder, Some(tid)));
                            self.calm_toast = None;
                        }
                        None => ctx.request_repaint_after(Duration::from_millis(250)),
                    }
                }
                _ => self.calm_toast = None,
            }
        }

        // ---- menus, keys and the chosen command --------------------------------------------
        if let Some((kind, at)) = popup_at {
            self.open_popup_asked(kind, at, &ctx);
        }
        if let Some((kind, pos, serial)) = self.popup {
            let (entries, target) = self.popup_entries(kind);
            // The menu button's menu belongs to its button: a press on it isn't "outside", and
            // the menu closes once the pointer has left both for a moment.
            let owner = if matches!(kind, Popup::AppMenu) {
                Some(menu_btn)
            } else {
                None
            };
            match calm_popup(
                &ctx,
                &format!("popup-{serial}"),
                pos,
                &entries,
                &|c: &Cmd| c.hint(),
                owner,
            ) {
                crate::chrome::PopupResult::Open | crate::chrome::PopupResult::Neighbor(_) => {}
                crate::chrome::PopupResult::Chosen(c) => {
                    chosen = Some((c, target));
                    self.popup = None;
                }
                crate::chrome::PopupResult::Dismissed => self.popup = None,
            }
        }
        // Something being dragged over the window: Drop to download (what's dropped is taken
        // by `main_drops`, as in Classic).
        if self.drops.over() || ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            drop_sheet(&ctx, &p, full);
        }
        // The command bar (⌘K, or the search field), over everything.
        let bar_id = Id::unique("calm-bar");
        if open_bar || ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
            ctx.data_mut(|d| {
                d.insert_temp(
                    bar_id,
                    BarState {
                        open: true,
                        ..BarState::default()
                    },
                )
            });
        }
        let bar_open = ctx
            .data(|d| d.get_temp::<BarState>(bar_id))
            .is_some_and(|b| b.open);
        if bar_open && let Some(c) = self.command_bar(&ctx, &p, full) {
            chosen = Some(c);
        }
        // The keyboard shortcuts sheet (?), over everything.
        let keys_id = Id::unique("calm-keys");
        let mut keys_open = ctx.data(|d| d.get_temp::<bool>(keys_id)).unwrap_or(false);
        if keys_open {
            keys_open = keys_sheet(&ctx, &p, full);
            ctx.data_mut(|d| d.insert_temp(keys_id, keys_open));
        }
        if chosen.is_none()
            && !keys_open
            && !bar_open
            && self.popup.is_none()
            && ctx.memory(|m| m.focused().is_none())
        {
            let question = ctx.input_mut(|i| {
                let at = i
                    .events
                    .iter()
                    .position(|e| matches!(e, egui::Event::Text(t) if t == "?"));
                at.map(|k| i.events.remove(k)).is_some()
            });
            if question {
                ctx.data_mut(|d| d.insert_temp(keys_id, true));
                ctx.request_repaint();
            }
            let (find, add, clip, del, shift_del) = ctx.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::COMMAND, egui::Key::F),
                    i.consume_key(egui::Modifiers::COMMAND, egui::Key::N),
                    i.consume_key(egui::Modifiers::COMMAND, egui::Key::B),
                    i.key_pressed(egui::Key::Delete) && !i.modifiers.shift,
                    i.modifiers.shift && i.key_pressed(egui::Key::Delete),
                )
            });
            chosen = if find {
                Some((Cmd::Find, None))
            } else if add {
                Some((Cmd::AddUrl, None))
            } else if clip {
                Some((Cmd::BatchClipboard, None))
            } else if shift_del {
                Some((Cmd::RemoveWithFiles, None))
            } else if del {
                Some((Cmd::Remove, None))
            } else {
                None
            };
        }
        if let Some((c, target)) = chosen {
            self.run(c, target, &ctx);
        }
    }

    /// The list's title: the view the sidebar picked.
    fn view_title(&self) -> String {
        match self.view {
            View::All => crate::i18n::t("All").to_owned(),
            View::Unfinished(None) => crate::i18n::t("Downloading").to_owned(),
            View::Finished(None) => crate::i18n::t("Finished").to_owned(),
            View::Unfinished(Some(c)) | View::Finished(Some(c)) | View::Cat(c) => {
                category_name(c).to_owned()
            }
            View::Queue(q) => self
                .queues
                .get(q)
                .map(|q| q.name.clone())
                .unwrap_or_else(|| crate::i18n::t("Up next").to_owned()),
        }
    }

    /// The line under the title, as the prototype says it: the time of day, what came in today,
    /// and how much the connections gain over one ("Up late · 4.17 GB downloaded today · about
    /// 11× faster than a single connection").
    fn calm_summary(&self, running: usize, lanes: &[f32]) -> String {
        use chrono::Timelike;
        let now = crate::clock::now();
        let mut parts = Vec::new();
        parts.push(
            match now.hour() {
                // i18n: Calm: the line under the title, early in the day
                5..=11 => crate::i18n::t("Good morning"),
                // i18n: Calm: the line under the title, in the afternoon
                12..=17 => crate::i18n::t("Good afternoon"),
                // i18n: Calm: the line under the title, in the evening
                18..=22 => crate::i18n::t("Good evening"),
                // i18n: Calm: the line under the title, past midnight
                _ => crate::i18n::t("Up late"),
            }
            .to_owned(),
        );
        let today = now.date_naive();
        let got: u64 = self
            .items
            .iter()
            .filter(|i| {
                i.live.is_some()
                    || i.finished
                        .as_deref()
                        .and_then(model::stamp_time)
                        .is_some_and(|t| t.date() == today)
            })
            .map(|i| i.downloaded)
            .sum();
        if got > 0 {
            let (n, u) = bytes(got);
            // i18n: Calm: the line under the title; {size} is like "4.17 GB"
            parts.push(crate::i18n::fmt(
                crate::i18n::t("{size} downloaded today"),
                &[("size", &format!("{n} {u}"))],
            ));
        }
        let top = lanes.iter().cloned().fold(0.0f32, f32::max);
        let sum: f32 = lanes.iter().sum();
        if running > 0 && top > 0.0 && sum / top >= 1.5 {
            // i18n: Calm: the line under the title; {n} is how many times faster the download runs than one connection would
            parts.push(crate::i18n::fmt(
                crate::i18n::t("about {n}× faster than a single connection"),
                &[("n", &format!("{:.0}", sum / top))],
            ));
        }
        parts.join(" · ")
    }
}

/// When a download finished, the way the list says it: "Today, 10:42", "Yesterday", "Nov 2".
pub(crate) fn when_text(stamp: &str) -> String {
    let Some(t) = model::stamp_time(stamp) else {
        return stamp.to_owned();
    };
    let today = crate::clock::now().date_naive();
    let days = (today - t.date()).num_days();
    if days == 0 {
        use chrono::Timelike;
        // i18n: Calm list: a download finished today; {time} is a clock time
        crate::i18n::fmt(
            crate::i18n::t("Today, {time}"),
            &[("time", &crate::regional::clock_time(t.hour(), t.minute()))],
        )
    } else if days == 1 {
        crate::i18n::t("Yesterday").to_owned()
    } else {
        t.format("%b %-d").to_string()
    }
}

enum RowEvent {
    Click(bool),
    Double,
    Context(Pos2),
    Action(Cmd),
}

fn category_name(c: Category) -> &'static str {
    match c {
        Category::Video => crate::i18n::t("Video"),
        Category::Music => crate::i18n::t("Music"),
        Category::Documents => crate::i18n::t("Documents"),
        Category::Compressed => crate::i18n::t("Compressed"),
        Category::Programs => crate::i18n::t("Programs"),
        Category::Torrents => crate::i18n::t("Torrents"),
        _ => crate::i18n::t("General"),
    }
}

/// Calm's menus (right-click, the menu button, sort): the prototype's card, 25-point rows that
/// light up in the accent, shortcuts on the right, submenus opening beside on hover. The same
/// entries and results as [`crate::chrome::popup`].
fn calm_popup(
    ctx: &egui::Context,
    id: &str,
    pos: Pos2,
    entries: &[crate::chrome::MenuEntry<Cmd>],
    hint: &dyn Fn(&Cmd) -> Option<&'static str>,
    owner: Option<Rect>,
) -> crate::chrome::PopupResult<Cmd> {
    use crate::chrome::{MenuEntry, PopupResult};
    let p = pal();
    let path_id = Id::unique(("calm-popup-path", id));
    let mut path: Vec<usize> = ctx.data(|d| d.get_temp(path_id)).unwrap_or_default();
    let mut result = PopupResult::Open;
    let mut cards: Vec<Rect> = Vec::new();
    let screen = ctx.content_rect();
    // Each level: its entries, where it opens.
    let mut level: &[MenuEntry<Cmd>] = entries;
    let mut at = pos;
    let mut depth = 0;
    loop {
        let shown = |l: &str| {
            crate::chrome::plain(crate::chrome::without_shortcut(crate::i18n::tc("menu", l))).0
        };
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::unique(("calm-popup", id, depth)),
        ));
        let mut w: f32 = 200.0;
        for e in level {
            if let MenuEntry::Item(l, c, ..) | MenuEntry::Radio(l, c, ..) = e {
                let hw = hint(c).map_or(0.0, |h| text_width(&painter, h, 11.5) + 18.0);
                w = w.max(text_width(&painter, &shown(l), 12.5) + hw + 52.0);
            } else if let MenuEntry::Sub(l, ..) = e {
                w = w.max(text_width(&painter, &shown(l), 12.5) + 60.0);
            }
        }
        w = w.min(360.0);
        let h: f32 = 8.0
            + level
                .iter()
                .map(|e| {
                    if matches!(e, MenuEntry::Sep) {
                        7.0
                    } else {
                        25.0
                    }
                })
                .sum::<f32>();
        let mut card = Rect::from_min_size(at, vec2(w, h));
        if card.right() > screen.right() - 4.0 {
            card = card.translate(vec2(screen.right() - 4.0 - card.right(), 0.0));
        }
        if card.bottom() > screen.bottom() - 4.0 {
            card = card.translate(vec2(
                0.0,
                (screen.bottom() - 4.0 - card.bottom()).max(screen.top() + 4.0 - card.top()),
            ));
        }
        cards.push(card);
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let clicked = ctx.input(|i| i.pointer.primary_released());
        let mut next: Option<(usize, Pos2)> = None;
        // The row under the pointer at this level, found first: a submenu stays open only while
        // no other row of its level is pointed at (moving up from Help to View opens View's).
        let hover_k = {
            let mut y = card.top() + 4.0;
            let mut found = None;
            for (k, e) in level.iter().enumerate() {
                let h = if matches!(e, MenuEntry::Sep) {
                    7.0
                } else {
                    25.0
                };
                let row = Rect::from_min_size(pos2(card.left() + 4.0, y), vec2(w - 8.0, h));
                if !matches!(e, MenuEntry::Sep) && pointer.is_some_and(|q| row.contains(q)) {
                    found = Some(k);
                }
                y += h;
            }
            found
        };
        // Its own layer, which takes the clicks (nothing under the menu gets them).
        egui::Area::new(Id::unique(("calm-popup-area", id, depth)))
            .order(egui::Order::Foreground)
            .fixed_pos(card.min)
            .show(ctx, |ui| {
                let _ = ui.allocate_rect(card, Sense::click());
                let painter = ui.painter().clone();
                painter.rect_filled(
                    card.translate(vec2(0.0, 6.0)),
                    CornerRadius::same(10),
                    alpha(Color32::BLACK, if p.dark { 0.35 } else { 0.15 }),
                );
                painter.rect_filled(card, CornerRadius::same(10), p.bg);
                painter.rect_stroke(
                    card,
                    CornerRadius::same(10),
                    Stroke::new(1.0, p.line2),
                    StrokeKind::Inside,
                );
                let mut y = card.top() + 4.0;
                for (k, e) in level.iter().enumerate() {
                    if matches!(e, MenuEntry::Sep) {
                        painter.line_segment(
                            [
                                pos2(card.left() + 10.0, y + 3.5),
                                pos2(card.right() - 10.0, y + 3.5),
                            ],
                            Stroke::new(1.0, p.line),
                        );
                        y += 7.0;
                        continue;
                    }
                    let row = Rect::from_min_size(pos2(card.left() + 4.0, y), vec2(w - 8.0, 25.0));
                    y += 25.0;
                    let (label, enabled, checked, sub) = match e {
                        MenuEntry::Item(l, _, en, ch) | MenuEntry::Radio(l, _, en, ch) => {
                            (*l, *en, *ch, false)
                        }
                        MenuEntry::Sub(l, en, _) => (*l, *en, false, true),
                        MenuEntry::Sep => unreachable!(),
                    };
                    let over = enabled && pointer.is_some_and(|q| row.contains(q));
                    let open_here =
                        sub && path.get(depth) == Some(&k) && hover_k.is_none_or(|h| h == k);
                    if over || open_here {
                        painter.rect_filled(row, CornerRadius::same(6), p.accent);
                    }
                    let ink = if !enabled {
                        alpha(p.ink3, 0.6)
                    } else if over || open_here {
                        Color32::WHITE
                    } else {
                        p.ink
                    };
                    let soft = if over || open_here {
                        Color32::WHITE
                    } else {
                        p.ink3
                    };
                    if checked {
                        paint_icon(
                            ui,
                            &painter,
                            "check",
                            ic::CHECK,
                            ink,
                            Rect::from_center_size(
                                pos2(row.left() + 12.0, row.center().y),
                                vec2(12.0, 12.0),
                            ),
                            2.4,
                        );
                    }
                    text_mid(
                        &painter,
                        row.left() + 24.0,
                        row.center().y,
                        &[(shown(label).as_str(), 12.5, ink)],
                        w - 70.0,
                        false,
                    );
                    match e {
                        MenuEntry::Item(_, c, ..) | MenuEntry::Radio(_, c, ..) => {
                            if let Some(hk) = hint(c) {
                                painter.text(
                                    pos2(row.right() - 8.0, row.center().y),
                                    Align2::RIGHT_CENTER,
                                    mac_keys(hk),
                                    font(11.5),
                                    soft,
                                );
                            }
                            if over && clicked {
                                result = PopupResult::Chosen(*c);
                            }
                        }
                        MenuEntry::Sub(..) => {
                            painter.text(
                                pos2(row.right() - 8.0, row.center().y),
                                Align2::RIGHT_CENTER,
                                "›",
                                font(14.0),
                                soft,
                            );
                            if over || open_here {
                                next = Some((k, pos2(card.right() - 4.0, row.top() - 4.0)));
                            }
                        }
                        MenuEntry::Sep => {}
                    }
                }
            });
        // Hovering a row of this level closes deeper levels than its own.
        if let Some((k, _)) = next {
            path.truncate(depth);
            path.push(k);
        } else if pointer.is_some_and(|q| card.contains(q)) {
            path.truncate(depth);
        }
        match next {
            Some((k, there)) => {
                if let MenuEntry::Sub(_, true, children) = &level[k] {
                    level = children;
                    at = there;
                    depth += 1;
                } else {
                    break;
                }
            }
            None => break,
        }
    }
    let mine =
        |q: Pos2| cards.iter().any(|c| c.contains(q)) || owner.is_some_and(|o| o.contains(q));
    let outside = ctx.input(|i| {
        (i.pointer.any_pressed() || i.pointer.secondary_clicked())
            && i.pointer.interact_pos().is_some_and(|q| !mine(q))
    });
    if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        result = PopupResult::Dismissed;
    }
    // Away from the menu, its submenus close; a button's menu closes too after a moment.
    let away = ctx
        .input(|i| i.pointer.hover_pos())
        .is_none_or(|q| !mine(q));
    let left_id = Id::unique(("calm-popup-left", id));
    if away {
        path.clear();
        if owner.is_some() {
            let now = ctx.input(|i| i.time);
            let since: f64 = ctx.data_mut(|d| *d.get_temp_mut_or(left_id, now));
            if now - since > 0.35 {
                result = PopupResult::Dismissed;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
            }
        }
    } else {
        ctx.data_mut(|d| d.remove::<f64>(left_id));
    }
    if !matches!(result, PopupResult::Open) {
        ctx.data_mut(|d| d.remove::<f64>(left_id));
    }
    // Clicks inside the menu don't reach what's under it.
    if cards.iter().any(|c| {
        ctx.input(|i| i.pointer.hover_pos())
            .is_some_and(|q| c.contains(q))
    }) {
        ctx.set_cursor_icon(egui::CursorIcon::Default);
    }
    if matches!(result, PopupResult::Open) {
        ctx.data_mut(|d| d.insert_temp(path_id, path));
    } else {
        ctx.data_mut(|d| d.remove::<Vec<usize>>(path_id));
    }
    result
}

/// A shortcut as the Mac writes it ("Ctrl+Shift+M" → "⇧⌘M"); elsewhere as given.
fn mac_keys(hint: &str) -> String {
    if !cfg!(target_os = "macos") {
        return hint.to_owned();
    }
    let mut mods = String::new();
    let mut key = "";
    for part in hint.split('+') {
        match part {
            "Ctrl" => mods.push('⌘'),
            "Shift" => mods.insert(0, '⇧'),
            "Alt" => mods.insert(0, '⌥'),
            k => key = k,
        }
    }
    let key = match key {
        "Enter" => "↵",
        "Delete" => "⌫",
        "Esc" | "Escape" => "⎋",
        k => k,
    };
    format!("{mods}{key}")
}

/// A pop-over card: its shadow, fill and edge; and whether a click landed outside it (and outside
/// `owner`, which toggles it itself).
fn pop_card(ui: &Ui, p: &Pal, card: Rect, owner: Rect) -> bool {
    let pt = ui.painter();
    pt.rect_filled(
        card.translate(vec2(0.0, 8.0)),
        CornerRadius::same(16),
        alpha(Color32::BLACK, if p.dark { 0.35 } else { 0.15 }),
    );
    pt.rect_filled(card, CornerRadius::same(16), p.bg);
    pt.rect_stroke(
        card,
        CornerRadius::same(16),
        Stroke::new(1.0, p.line2),
        StrokeKind::Inside,
    );
    ui.input(|i| {
        i.pointer.any_click()
            && i.pointer
                .interact_pos()
                .is_some_and(|q| !card.contains(q) && !owner.contains(q))
    }) || ui.input(|i| i.key_pressed(egui::Key::Escape))
}

/// The island's pop-over: each running download with its time left and progress, Pause all and
/// Done. Returns whether it stays open, and a command chosen.
fn island_pop(
    ctx: &egui::Context,
    p: &Pal,
    island: Rect,
    rows: &[(String, f32, String)],
) -> (bool, Option<Cmd>) {
    let mut keep = true;
    let mut cmd = None;
    egui::Area::new(Id::unique("calm-island-pop"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(0.0, 0.0))
        .show(ctx, |ui| {
            let w = 340.0;
            let h = 14.0 + rows.len() as f32 * 44.0 + 52.0;
            let card = Rect::from_min_size(
                pos2(island.center().x - w / 2.0, island.bottom() + 8.0),
                vec2(w, h),
            );
            if pop_card(ui, p, card, island) {
                keep = false;
            }
            let pt = ui.painter();
            let mut y = card.top() + 12.0;
            for (name, f, left) in rows {
                let lw = text_width(pt, left, 11.5);
                text_mid(
                    pt,
                    card.left() + 16.0,
                    y + 10.0,
                    &[(name.as_str(), 12.5, p.ink)],
                    w - 48.0 - lw,
                    Weight::Medium,
                );
                pt.text(
                    pos2(card.right() - 16.0, y + 10.0),
                    Align2::RIGHT_CENTER,
                    left,
                    font(11.5),
                    p.ink3,
                );
                let track =
                    Rect::from_min_size(pos2(card.left() + 16.0, y + 26.0), vec2(w - 32.0, 5.0));
                pt.rect_filled(track, CornerRadius::same(3), p.line2);
                pt.rect_filled(
                    Rect::from_min_size(track.min, vec2(track.width() * f.clamp(0.0, 1.0), 5.0)),
                    CornerRadius::same(3),
                    p.accent,
                );
                y += 44.0;
            }
            let bw = (w - 32.0 - 8.0) / 2.0;
            // i18n: Calm's island pop-over: stops every running download
            for (k, label) in [crate::i18n::t("Pause all"), crate::i18n::t("Done")]
                .iter()
                .enumerate()
            {
                let b = Rect::from_min_size(
                    pos2(card.left() + 16.0 + k as f32 * (bw + 8.0), y + 6.0),
                    vec2(bw, 30.0),
                );
                let r = ui.interact(b, Id::unique(("calm-island-pop-b", k)), Sense::click());
                if r.hovered() {
                    pt.rect_filled(b, CornerRadius::same(9), p.line);
                }
                pt.rect_stroke(
                    b,
                    CornerRadius::same(9),
                    Stroke::new(1.0, p.line2),
                    StrokeKind::Inside,
                );
                if k == 0 {
                    paint_icon(
                        ui,
                        pt,
                        "pause",
                        ic::PAUSE,
                        p.ink,
                        Rect::from_center_size(
                            pos2(
                                b.center().x - text_width(pt, label, 12.5) / 2.0 - 10.0,
                                b.center().y,
                            ),
                            vec2(13.0, 13.0),
                        ),
                        2.0,
                    );
                    pt.text(
                        b.center() + vec2(8.0, 0.0),
                        Align2::CENTER_CENTER,
                        *label,
                        font(12.5),
                        p.ink,
                    );
                } else {
                    pt.text(b.center(), Align2::CENTER_CENTER, *label, font(12.5), p.ink);
                }
                if r.clicked() {
                    if k == 0 {
                        cmd = Some(Cmd::StopAll);
                    } else {
                        keep = false;
                    }
                }
            }
        });
    (keep, cmd)
}

/// The connections pop-over under the speed: connections per download (Options → Connection's
/// default number), a slider and presets. Returns whether it stays open.
fn conns_pop(ctx: &egui::Context, p: &Pal, owner: Rect, n: &mut u32, limit: u32) -> bool {
    let mut keep = true;
    egui::Area::new(Id::unique("calm-conns-pop"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(0.0, 0.0))
        .show(ctx, |ui| {
            let w = 290.0;
            let card = Rect::from_min_size(
                pos2(owner.right() - w, owner.bottom() + 6.0),
                vec2(w, 152.0),
            );
            if pop_card(ui, p, card, owner) {
                keep = false;
            }
            let pt = ui.painter();
            // i18n: Calm's connections pop-over: its title
            text_mid(
                pt,
                card.left() + 16.0,
                card.top() + 22.0,
                &[(crate::i18n::t("Connections per download"), 13.0, p.ink)],
                220.0,
                true,
            );
            pt.text(
                pos2(card.right() - 16.0, card.top() + 22.0),
                Align2::RIGHT_CENTER,
                n.to_string(),
                bold(13.0),
                p.accent_text,
            );
            // i18n: Calm's connections pop-over: the note under its title
            let note = pt.layout(
                crate::i18n::t(
                    "More connections are faster on most servers. Some sites allow only a few.",
                )
                .to_owned(),
                font(11.5),
                p.ink3,
                w - 32.0,
            );
            pt.galley(pos2(card.left() + 16.0, card.top() + 36.0), note, p.ink3);
            // The slider.
            let track = Rect::from_min_size(
                pos2(card.left() + 16.0, card.top() + 76.0),
                vec2(w - 32.0, 18.0),
            );
            let sr = ui.interact(
                track,
                Id::unique("calm-conns-slider"),
                Sense::click_and_drag(),
            );
            if let Some(q) = sr
                .interact_pointer_pos()
                .filter(|_| sr.dragged() || sr.clicked())
            {
                let t = ((q.x - track.left()) / track.width()).clamp(0.0, 1.0);
                *n = (1.0 + t * (limit - 1) as f32).round() as u32;
            }
            let t = (*n - 1) as f32 / (limit - 1).max(1) as f32;
            let line = Rect::from_center_size(track.center(), vec2(track.width(), 4.0));
            pt.rect_filled(line, CornerRadius::same(2), p.line2);
            pt.rect_filled(
                Rect::from_min_size(line.min, vec2(line.width() * t, 4.0)),
                CornerRadius::same(2),
                p.accent,
            );
            let knob = pos2(line.left() + line.width() * t, line.center().y);
            pt.circle_filled(knob + vec2(0.0, 1.0), 8.0, alpha(Color32::BLACK, 0.25));
            pt.circle_filled(knob, 8.0, Color32::WHITE);
            // The presets.
            let presets: Vec<u32> = [4, 8, 16, 32, 64]
                .into_iter()
                .filter(|v| *v <= limit)
                .collect();
            let seg = Rect::from_min_size(
                pos2(card.left() + 16.0, card.top() + 106.0),
                vec2(w - 32.0, 30.0),
            );
            pt.rect_filled(seg, CornerRadius::same(8), p.line);
            let bw = (seg.width() - 4.0) / presets.len() as f32;
            for (k, v) in presets.iter().enumerate() {
                let b = Rect::from_min_size(
                    pos2(seg.left() + 2.0 + k as f32 * bw, seg.top() + 2.0),
                    vec2(bw, 26.0),
                );
                let r = ui.interact(b, Id::unique(("calm-conns-preset", k)), Sense::click());
                let on = *n == *v;
                if on {
                    pt.rect_filled(b, CornerRadius::same(6), p.bg);
                }
                pt.text(
                    b.center(),
                    Align2::CENTER_CENTER,
                    v.to_string(),
                    font(12.0),
                    if on { p.ink } else { p.ink2 },
                );
                if r.clicked() {
                    *n = *v;
                }
            }
        });
    keep
}

/// What the command bar offers for a query: a download to start, commands, and downloads whose
/// name has the words.
#[derive(Clone)]
enum BarHit {
    /// A link: open New download with it.
    Link(String),
    Run(Cmd, &'static str, &'static str),
    /// A download of the list: show it.
    Item(u64, String),
}

/// The command bar's state (⌘K): open, what is typed, which result is lit.
#[derive(Clone, Default)]
struct BarState {
    open: bool,
    query: String,
    lit: usize,
}

impl App {
    /// The command bar's results for `q` (the prototype's: a link to download, the commands
    /// whose words match, the downloads whose name has them).
    fn bar_hits(&self, q: &str) -> Vec<BarHit> {
        let q = q.trim();
        let l = q.to_lowercase();
        let mut out = Vec::new();
        if let Ok(u) = url::Url::parse(q)
            && (mdm_engine::supported(&u) || u.scheme() == "magnet")
        {
            out.push(BarHit::Link(q.to_owned()));
            return out;
        }
        // (command, its words, the label shown, keys to look for)
        let commands: [(Cmd, &'static str, &'static str, &str); 10] = [
            // i18n: Calm's command bar: a command
            (
                Cmd::AddUrl,
                crate::i18n::t("Add a URL"),
                "Ctrl+N",
                "add url link new download",
            ),
            // i18n: Calm's command bar: a command
            (
                Cmd::OpenTorrentFile,
                crate::i18n::t("Add a torrent file"),
                "",
                "torrent magnet add",
            ),
            // i18n: Calm's command bar: a command
            (
                Cmd::StopAll,
                crate::i18n::t("Pause every download"),
                "",
                "pause stop all",
            ),
            // i18n: Calm's command bar: a command
            (
                Cmd::StartQueue(0),
                crate::i18n::t("Start the queue"),
                "",
                "start queue resume run go",
            ),
            // i18n: Calm's command bar: a command
            (
                Cmd::DeleteCompleted,
                crate::i18n::t("Clear the finished downloads"),
                "",
                "clear delete finished done remove",
            ),
            // i18n: Calm's command bar: a command
            (
                Cmd::Scheduler,
                crate::i18n::t("Open the Scheduler"),
                "",
                "scheduler schedule tonight night later sleep",
            ),
            // i18n: Calm's command bar: a command
            (
                Cmd::Options,
                crate::i18n::t("Open Settings"),
                "",
                "settings options preferences connection proxy",
            ),
            // i18n: Calm's command bar: a command
            (
                Cmd::Find,
                crate::i18n::t("Find in the list"),
                "Ctrl+F",
                "find search",
            ),
            // i18n: Calm's command bar: a command
            (
                Cmd::BatchClipboard,
                crate::i18n::t("Add the links on the clipboard"),
                "Ctrl+B",
                "clipboard paste batch links",
            ),
            // i18n: Calm's command bar: a command
            (
                Cmd::CalmSidebar,
                crate::i18n::t("Show or hide the sidebar"),
                "",
                "sidebar hide show",
            ),
        ];
        for (cmd, label, keys, words) in commands {
            if l.is_empty()
                || l.split_whitespace()
                    .all(|w| words.contains(w) || label.to_lowercase().contains(w))
            {
                out.push(BarHit::Run(cmd, label, keys));
            }
        }
        if !l.is_empty() {
            out.extend(
                self.items
                    .iter()
                    .rev()
                    .filter(|i| {
                        l.split_whitespace()
                            .all(|w| i.file_name.to_lowercase().contains(w))
                    })
                    .take(6)
                    .map(|i| BarHit::Item(i.id, i.file_name.clone())),
            );
        }
        out
    }

    /// The command bar (⌘K): a box at the top of the window and what it finds. Returns a command
    /// chosen.
    fn command_bar(
        &mut self,
        ctx: &egui::Context,
        p: &Pal,
        full: Rect,
    ) -> Option<(Cmd, Option<u64>)> {
        let id = Id::unique("calm-bar");
        let mut st: BarState = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
        if !st.open {
            return None;
        }
        let hits = self.bar_hits(&st.query);
        st.lit = st.lit.min(hits.len().saturating_sub(1));
        let mut chosen: Option<BarHit> = None;
        let mut close = false;
        let (down, up, enter, esc) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if down && !hits.is_empty() {
            st.lit = (st.lit + 1) % hits.len();
        }
        if up && !hits.is_empty() {
            st.lit = (st.lit + hits.len() - 1) % hits.len();
        }
        if enter {
            chosen = hits.get(st.lit).cloned();
        }
        if esc {
            close = true;
        }
        egui::Area::new(Id::unique("calm-bar-area"))
            .order(egui::Order::Foreground)
            .fixed_pos(full.min)
            .show(ctx, |ui| {
                let scrim = ui.interact(full, Id::unique("calm-bar-scrim"), Sense::click());
                let pt = ui.painter().clone();
                pt.rect_filled(
                    full,
                    CornerRadius::ZERO,
                    alpha(Color32::BLACK, if p.dark { 0.40 } else { 0.20 }),
                );
                let w = 560.0f32.min(full.width() - 40.0);
                let row_h = 40.0;
                let h = 54.0 + 8.0 + hits.len().max(1) as f32 * row_h + 8.0;
                let card = Rect::from_min_size(
                    pos2(full.center().x - w / 2.0, full.top() + 80.0),
                    vec2(w, h),
                );
                pt.rect_filled(
                    card.translate(vec2(0.0, 10.0)),
                    CornerRadius::same(18),
                    alpha(Color32::BLACK, 0.28),
                );
                pt.rect_filled(card, CornerRadius::same(18), p.bg);
                pt.rect_stroke(
                    card,
                    CornerRadius::same(18),
                    Stroke::new(1.0, p.line2),
                    StrokeKind::Inside,
                );
                // The box.
                paint_icon(
                    ui,
                    &pt,
                    "bar-search",
                    ic::SEARCH,
                    p.ink3,
                    Rect::from_center_size(
                        pos2(card.left() + 26.0, card.top() + 27.0),
                        vec2(18.0, 18.0),
                    ),
                    1.9,
                );
                let field = Rect::from_min_max(
                    pos2(card.left() + 46.0, card.top() + 12.0),
                    pos2(card.right() - 16.0, card.top() + 42.0),
                );
                let edit = egui::TextEdit::singleline(&mut st.query)
                    .frame(egui::Frame::NONE)
                    .font(font(15.0))
                    .text_color(p.ink)
                    // i18n: Calm's command bar: the box's placeholder
                    .hint_text(crate::i18n::t(
                        "Paste a link, or type a command or a file name",
                    ))
                    .desired_width(field.width());
                let r = ui.put(field, edit);
                r.request_focus();
                if r.changed() {
                    st.lit = 0;
                }
                pt.line_segment(
                    [
                        pos2(card.left(), card.top() + 54.0),
                        pos2(card.right(), card.top() + 54.0),
                    ],
                    Stroke::new(1.0, p.line),
                );
                // The results.
                let mut y = card.top() + 62.0;
                if hits.is_empty() {
                    // i18n: Calm's command bar: nothing matches what was typed
                    text_mid(
                        &pt,
                        card.left() + 20.0,
                        y + row_h / 2.0,
                        &[(crate::i18n::t("Nothing matches"), 13.0, p.ink3)],
                        w - 40.0,
                        false,
                    );
                }
                for (k, hit) in hits.iter().enumerate() {
                    let row =
                        Rect::from_min_size(pos2(card.left() + 8.0, y), vec2(w - 16.0, row_h));
                    let rr = ui.interact(row, Id::unique(("calm-bar-row", k)), Sense::click());
                    if rr.hovered() {
                        st.lit = k;
                    }
                    let lit = k == st.lit;
                    if lit {
                        pt.rect_filled(row, CornerRadius::same(10), p.soft2);
                    }
                    let tx = row.left() + 44.0;
                    match hit {
                        BarHit::Link(link) => {
                            let name = link
                                .rsplit('/')
                                .next()
                                .filter(|n| !n.is_empty())
                                .unwrap_or(link);
                            let name = name.split('?').next().unwrap_or(name);
                            paint_file_icon(
                                ui,
                                &pt,
                                Rect::from_center_size(
                                    pos2(row.left() + 22.0, row.center().y),
                                    vec2(18.0, 22.0),
                                ),
                                name,
                            );
                            text_mid(
                                &pt,
                                tx,
                                row.center().y - 7.0,
                                &[(name, 13.0, p.ink)],
                                w - 140.0,
                                Weight::Medium,
                            );
                            // i18n: Calm's command bar: under a pasted link's file name
                            text_mid(
                                &pt,
                                tx,
                                row.center().y + 9.0,
                                &[(
                                    crate::i18n::t(
                                        "Download it: opens New download with this address",
                                    ),
                                    11.5,
                                    p.ink3,
                                )],
                                w - 140.0,
                                false,
                            );
                        }
                        BarHit::Run(_, label, keys) => {
                            paint_icon(
                                ui,
                                &pt,
                                "bar-run",
                                ic::BOLT,
                                if lit { p.accent_text } else { p.ink3 },
                                Rect::from_center_size(
                                    pos2(row.left() + 22.0, row.center().y),
                                    vec2(16.0, 16.0),
                                ),
                                1.9,
                            );
                            text_mid(
                                &pt,
                                tx,
                                row.center().y,
                                &[(*label, 13.0, p.ink)],
                                w - 160.0,
                                false,
                            );
                            if !keys.is_empty() {
                                let k = mac_keys(keys);
                                let kw = text_width(&pt, &k, 11.0) + 12.0;
                                let kr = Rect::from_center_size(
                                    pos2(row.right() - 12.0 - kw / 2.0, row.center().y),
                                    vec2(kw, 20.0),
                                );
                                pt.rect_stroke(
                                    kr,
                                    CornerRadius::same(5),
                                    Stroke::new(1.0, p.line2),
                                    StrokeKind::Inside,
                                );
                                pt.text(kr.center(), Align2::CENTER_CENTER, k, font(11.0), p.ink3);
                            }
                        }
                        BarHit::Item(_, name) => {
                            paint_file_icon(
                                ui,
                                &pt,
                                Rect::from_center_size(
                                    pos2(row.left() + 22.0, row.center().y),
                                    vec2(18.0, 22.0),
                                ),
                                name,
                            );
                            text_mid(
                                &pt,
                                tx,
                                row.center().y,
                                &[(name.as_str(), 13.0, p.ink)],
                                w - 140.0,
                                false,
                            );
                        }
                    }
                    if lit {
                        pt.text(
                            pos2(row.right() - 12.0, row.center().y),
                            Align2::RIGHT_CENTER,
                            if matches!(hit, BarHit::Run(_, _, k) if !k.is_empty()) {
                                ""
                            } else {
                                "↵"
                            },
                            font(12.0),
                            p.ink3,
                        );
                    }
                    if rr.clicked() {
                        chosen = Some(hit.clone());
                    }
                    y += row_h;
                }
                if scrim.clicked()
                    && !scrim
                        .interact_pointer_pos()
                        .is_some_and(|q| card.contains(q))
                {
                    close = true;
                }
            });
        let mut out = None;
        if let Some(hit) = chosen {
            close = true;
            match hit {
                BarHit::Link(link) => {
                    self.add_url = Some(crate::dialogs::AddUrl::with_address(
                        &self.settings.url_history,
                        &link,
                    ));
                }
                BarHit::Run(cmd, ..) => out = Some((cmd, None)),
                BarHit::Item(item, _) => {
                    self.view = View::All;
                    self.selection.set(item);
                }
            }
        }
        if close {
            st = BarState::default();
        }
        ctx.data_mut(|d| d.insert_temp(id, st));
        ctx.request_repaint();
        out
    }
}

/// The drop sheet: the window frosted, a dashed edge, a bobbing circle and what may be dropped.
fn drop_sheet(ctx: &egui::Context, p: &Pal, full: Rect) {
    egui::Area::new(Id::unique("calm-drop"))
        .order(egui::Order::Foreground)
        .fixed_pos(full.min)
        .interactable(false)
        .show(ctx, |ui| {
            let pt = ui.painter();
            pt.rect_filled(full, CornerRadius::ZERO, alpha(p.bg, 0.93));
            let edge = full.shrink(12.0);
            // A dashed edge: short strokes along the rounded rectangle's sides.
            let dash = |a: Pos2, b: Pos2| {
                let len = a.distance(b);
                let dir = (b - a) / len.max(1.0);
                let mut t = 0.0;
                while t < len {
                    let e = (t + 6.0).min(len);
                    pt.line_segment(
                        [a + dir * t, a + dir * e],
                        Stroke::new(1.5, alpha(p.accent, 0.6)),
                    );
                    t += 11.0;
                }
            };
            let r = 14.0;
            dash(
                edge.left_top() + vec2(r, 0.0),
                edge.right_top() - vec2(r, 0.0),
            );
            dash(
                edge.left_bottom() + vec2(r, 0.0),
                edge.right_bottom() - vec2(r, 0.0),
            );
            dash(
                edge.left_top() + vec2(0.0, r),
                edge.left_bottom() - vec2(0.0, r),
            );
            dash(
                edge.right_top() + vec2(0.0, r),
                edge.right_bottom() - vec2(0.0, r),
            );
            for (c, from) in [
                (edge.left_top() + vec2(r, r), std::f32::consts::PI),
                (edge.right_top() + vec2(-r, r), -std::f32::consts::FRAC_PI_2),
                (edge.right_bottom() + vec2(-r, -r), 0.0),
                (
                    edge.left_bottom() + vec2(r, -r),
                    std::f32::consts::FRAC_PI_2,
                ),
            ] {
                pt.add(egui::Shape::line(
                    arc_points(c, r, from, std::f32::consts::FRAC_PI_2),
                    Stroke::new(1.5, alpha(p.accent, 0.6)),
                ));
            }
            let t = ui.input(|i| i.time) as f32;
            let bob = (t * std::f32::consts::TAU / 1.6).sin() * 4.0;
            let c = full.center() + vec2(0.0, -30.0 + bob);
            pt.circle_filled(c, 28.0, p.accent);
            paint_icon(
                ui,
                pt,
                "drop-down",
                ic::ALL,
                Color32::WHITE,
                Rect::from_center_size(c, vec2(26.0, 26.0)),
                2.0,
            );
            // i18n: Calm: the sheet shown while something is dragged over the window
            pt.text(
                full.center() + vec2(0.0, 18.0),
                Align2::CENTER_CENTER,
                crate::i18n::t("Drop to download"),
                bold(18.0),
                p.ink,
            );
            // i18n: Calm: under "Drop to download"
            pt.text(
                full.center() + vec2(0.0, 42.0),
                Align2::CENTER_CENTER,
                crate::i18n::t("Links, .torrent files or a text file of links"),
                font(13.0),
                p.ink2,
            );
            ui.ctx().request_repaint();
        });
}

/// Calm's keyboard shortcuts sheet (the prototype's): a card over a dimmed window, closed by
/// Escape, its button or a click beside it. Returns whether it stays open.
fn keys_sheet(ctx: &egui::Context, p: &Pal, full: Rect) -> bool {
    let mac = cfg!(target_os = "macos");
    let rows: [(&str, &str); 6] = [
        (
            if mac { "⌘F" } else { "Ctrl+F" },
            crate::i18n::t("Find a download"),
        ),
        (
            if mac { "⌘N" } else { "Ctrl+N" },
            crate::i18n::t("Add a URL"),
        ),
        // i18n: Calm's shortcuts sheet: adds the links copied to the clipboard
        (
            if mac { "⌘B" } else { "Ctrl+B" },
            crate::i18n::t("Add the links on the clipboard"),
        ),
        // i18n: Calm's shortcuts sheet: removes the selected downloads from the list (the files stay)
        (
            if mac { "⌫" } else { "Delete" },
            crate::i18n::t("Remove from the list"),
        ),
        // i18n: Calm's shortcuts sheet: removes the selected downloads and deletes their files
        (
            if mac { "⇧⌫" } else { "Shift+Delete" },
            crate::i18n::t("Remove with the files"),
        ),
        // i18n: Calm's shortcuts sheet: the key that shows this list
        ("?", crate::i18n::t("This list")),
    ];
    let mut open = true;
    egui::Area::new(Id::unique("calm-keys-sheet"))
        .order(egui::Order::Foreground)
        .fixed_pos(full.min)
        .show(ctx, |ui| {
            let scrim = ui.interact(full, Id::unique("calm-keys-scrim"), Sense::click());
            let pt = ui.painter();
            pt.rect_filled(
                full,
                CornerRadius::ZERO,
                alpha(Color32::BLACK, if p.dark { 0.45 } else { 0.25 }),
            );
            let h = 64.0 + rows.len() as f32 * 37.0 + 14.0;
            let card = Rect::from_center_size(full.center(), vec2(420.0, h));
            pt.rect_filled(
                card.translate(vec2(0.0, 8.0)),
                CornerRadius::same(18),
                alpha(Color32::BLACK, 0.25),
            );
            pt.rect_filled(card, CornerRadius::same(18), p.bg);
            pt.rect_stroke(
                card,
                CornerRadius::same(18),
                Stroke::new(1.0, p.line),
                StrokeKind::Inside,
            );
            // i18n: Calm's shortcuts sheet: its title
            text_mid(
                pt,
                card.left() + 20.0,
                card.top() + 34.0,
                &[(crate::i18n::t("Keyboard shortcuts"), 14.0, p.ink)],
                300.0,
                true,
            );
            let x = Rect::from_center_size(
                pos2(card.right() - 33.0, card.top() + 34.0),
                vec2(26.0, 26.0),
            );
            let xr = ui.interact(x, Id::unique("calm-keys-x"), Sense::click());
            if xr.hovered() {
                pt.rect_filled(x, CornerRadius::same(7), p.line);
            }
            paint_icon(
                ui,
                pt,
                "x",
                ic::CLOSE,
                if xr.hovered() { p.ink } else { p.ink3 },
                x.shrink(6.0),
                1.9,
            );
            let mut y = card.top() + 62.0;
            for (k, (key, what)) in rows.iter().enumerate() {
                let cy = y + 18.5;
                if k > 0 {
                    pt.line_segment(
                        [pos2(card.left() + 20.0, y), pos2(card.right() - 20.0, y)],
                        Stroke::new(1.0, p.line),
                    );
                }
                text_mid(
                    pt,
                    card.left() + 20.0,
                    cy,
                    &[(*what, 13.0, p.ink2)],
                    280.0,
                    false,
                );
                let kw = text_width(pt, key, 11.5) + 12.0;
                let kr = Rect::from_center_size(
                    pos2(card.right() - 20.0 - kw / 2.0, cy),
                    vec2(kw, 22.0),
                );
                pt.rect_stroke(
                    kr,
                    CornerRadius::same(6),
                    Stroke::new(1.0, p.line2),
                    StrokeKind::Inside,
                );
                pt.text(kr.center(), Align2::CENTER_CENTER, *key, font(11.5), p.ink2);
                y += 37.0;
            }
            let outside = scrim.clicked()
                && !scrim
                    .interact_pointer_pos()
                    .is_some_and(|q| card.contains(q));
            if xr.clicked() || outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                open = false;
            }
        });
    open
}

/// "all done by 10:52": the clock time `secs` from now.
fn chrono_like_clock(secs: f64) -> String {
    use chrono::Timelike;
    let at =
        crate::clock::now() + chrono::Duration::seconds(secs.clamp(0.0, 86_400.0 * 30.0) as i64);
    let local = crate::regional::clock_time(at.hour(), at.minute());
    // i18n: Calm island: when every running download will have finished; {time} is a clock time
    crate::i18n::fmt(crate::i18n::t("all done by {time}"), &[("time", &local)])
}

#[allow(clippy::too_many_arguments)]
fn draw_row(
    ui: &Ui,
    lp: &egui::Painter,
    p: &Pal,
    rr: Rect,
    r: &RowInfo,
    card: bool,
    alt: bool,
    sep: bool,
    selected: bool,
    mini: bool,
) -> Option<RowEvent> {
    let resp = ui.interact(rr, Id::unique(("calm-row", r.id)), Sense::click());
    let hovered = resp.hovered() || ui.rect_contains_pointer(rr);
    let radius = CornerRadius::same(10);
    if card {
        lp.rect_filled(
            rr,
            radius,
            if selected {
                alpha(p.accent, 0.10)
            } else {
                p.card
            },
        );
        lp.rect_stroke(
            rr,
            radius,
            Stroke::new(
                1.0,
                if hovered {
                    alpha(p.accent, 0.35)
                } else {
                    p.line
                },
            ),
            StrokeKind::Inside,
        );
        if let Some(f) = r.frac.filter(|_| r.status != Status::Error) {
            let fw = (rr.width() * f as f32).min(rr.width()).max(0.0);
            if fw > 1.0 {
                let fill = Rect::from_min_size(rr.min, vec2(fw, rr.height()));
                let fc = if alt { alpha(p.accent, 0.15) } else { p.soft };
                lp.with_clip_rect(rr.shrink(0.5))
                    .rect_filled(fill, radius, fc);
            }
        }
    } else {
        if selected {
            lp.rect_filled(rr, radius, p.soft);
        } else if hovered {
            lp.rect_filled(rr, radius, p.line);
        }
        if sep && !selected && !hovered {
            fade_line(
                lp,
                rr.left() + 44.0,
                rr.right() - 10.0,
                rr.top(),
                alpha(p.ink, 0.07),
            );
        }
    }
    // File icon.
    // The prototype's tile: 25.7 × 30, 9 from the row's left, centred.
    let icon = Rect::from_min_size(
        pos2(rr.left() + 9.0, rr.center().y - 16.0),
        vec2(27.4, 32.0),
    );
    paint_file_icon(ui, lp, icon, &r.name);
    // Status column and the row's buttons.
    // The mini window has no room for the buttons' own column: they cover the status.
    let acts_w = if mini { 0.0 } else { 60.0 };
    // As the prototype's grid: the buttons' 60, a 10 gap, the row's 8 padding.
    let status_right = rr.right() - acts_w - if mini { 10.0 } else { 18.0 };
    let text_left = rr.left() + 48.0;
    let text_right = status_right - if mini { 96.0 } else { 150.0 };
    let cy = rr.center().y;
    let name_w = (text_right - text_left).max(40.0);
    text_mid(
        lp,
        text_left,
        cy - 9.5,
        &[(r.name.as_str(), 14.0, p.ink)],
        name_w,
        Weight::Medium,
    );
    // The details line: numbers bright, units faint, then the source.
    let (host, path) = host_and_path(&r.url);
    let mut meta: Vec<(String, f32, Color32)> = Vec::new();
    let num = |meta: &mut Vec<(String, f32, Color32)>, b: u64| {
        let (n, u) = bytes(b);
        meta.push((n, 12.5, p.ink2));
        meta.push((format!(" {u}"), 11.0, p.ink3));
    };
    let dot = |meta: &mut Vec<(String, f32, Color32)>| {
        meta.push(("  ·  ".into(), 12.5, alpha(p.ink3, 0.7)))
    };
    // The prototype's numbers (bright ones) are medium; units and words regular.
    match r.status {
        Status::Downloading | Status::Stopped => {
            num(&mut meta, r.done);
            if let Some(s) = r.size {
                meta.push((format!(" {} ", crate::i18n::t("of")), 12.0, p.ink3));
                num(&mut meta, s);
            }
            dot(&mut meta);
            if r.status == Status::Downloading && r.live {
                meta.push((mb(r.rate), 12.5, p.ink2));
                meta.push((" MB/s".into(), 11.0, p.ink3));
            } else {
                // i18n: Calm list: a stopped download's details
                meta.push((crate::i18n::t("paused").to_owned(), 12.0, p.ink3));
            }
        }
        Status::Error => meta.push((r.error.clone(), 11.5, p.bad)),
        Status::Queued => {
            if let Some(s) = r.size {
                num(&mut meta, s);
                dot(&mut meta);
            }
            // i18n: Calm list: a queued download's details
            meta.push((
                crate::i18n::t("starts after the current ones").to_owned(),
                11.5,
                p.ink3,
            ));
        }
        Status::Complete => {
            num(&mut meta, r.size.unwrap_or(r.done));
            if !r.finished.is_empty() {
                dot(&mut meta);
                meta.push((r.finished.clone(), 12.0, p.ink3));
            }
        }
    }
    if !mini {
        dot(&mut meta);
    }
    let refs: Vec<(&str, f32, Color32, Weight)> = meta
        .iter()
        .map(|(t, s, c)| {
            let w = if *c == p.ink2 {
                Weight::Medium
            } else {
                Weight::Regular
            };
            (t.as_str(), *s, *c, w)
        })
        .collect();
    let meta_w = text_mid_w(lp, text_left, cy + 10.5, &refs, name_w * 0.7);
    // The source: a lock for https on a running row, a badge, the domain (and the path while
    // it downloads), copied on click.
    let mut sx = text_left + meta_w;
    let src_room = text_right - sx;
    if src_room > 40.0 && !host.is_empty() && !mini {
        if card && r.url.starts_with("https") {
            paint_icon(
                ui,
                lp,
                "lock",
                ic::LOCK,
                p.ok,
                Rect::from_center_size(pos2(sx + 6.0, cy + 10.5), vec2(11.0, 11.0)),
                2.0,
            );
            sx += 15.0;
        }
        let badge = Rect::from_center_size(pos2(sx + 6.5, cy + 10.5), vec2(13.0, 13.0));
        lp.rect_filled(badge, CornerRadius::same(4), p.accent);
        paint_icon(
            ui,
            lp,
            "link",
            ic::LINK,
            Color32::WHITE,
            badge.shrink(2.0),
            2.4,
        );
        sx += 18.0;
        let parts: Vec<(&str, f32, Color32, Weight)> = if card {
            vec![
                (host.as_str(), 12.0, p.ink2, Weight::Medium),
                (path.as_str(), 12.0, p.ink3, Weight::Regular),
            ]
        } else {
            vec![(host.as_str(), 12.0, p.ink3, Weight::Regular)]
        };
        let sw = text_mid_w(lp, sx, cy + 10.5, &parts, text_right - sx);
        let src_r = Rect::from_min_max(pos2(badge.left(), cy + 3.5), pos2(sx + sw, cy + 17.5));
        let sresp = ui.interact(src_r, Id::unique(("calm-src", r.id)), Sense::click());
        if sresp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            tip(
                ui,
                p,
                src_r,
                &format!("{} · {}", r.url, crate::i18n::t("click to copy")),
            );
        }
        if sresp.clicked() {
            ui.ctx().copy_text(r.url.clone());
        }
    }
    // Status: a dot or tick and words, all in one style.
    let (dotc, words): (Option<Color32>, Vec<(String, Color32)>) = match r.status {
        Status::Downloading if r.live => {
            let pct = r
                .frac
                .map(|f| format!("{}%", (f * 100.0).floor() as u32))
                .unwrap_or_default();
            let mut w = vec![(pct, p.accent_text)];
            if let Some(s) = r.left {
                w.push((format!(" · {}", eta(s)), p.ink2));
            }
            (Some(p.accent), w)
        }
        Status::Downloading => (
            Some(p.accent),
            vec![(crate::i18n::t("Starting…").to_owned(), p.ink2)],
        ),
        Status::Stopped => (
            Some(p.warn),
            vec![(crate::i18n::t("Paused").to_owned(), p.ink2)],
        ),
        Status::Queued => (
            Some(p.ink3),
            vec![(crate::i18n::t("Up next").to_owned(), p.ink2)],
        ),
        Status::Error => (
            Some(p.bad),
            vec![(crate::i18n::t("Failed").to_owned(), p.bad)],
        ),
        Status::Complete => (None, vec![(crate::i18n::t("Done").to_owned(), p.ok)]),
    };
    let refs: Vec<(&str, f32, Color32)> =
        words.iter().map(|(t, c)| (t.as_str(), 11.5, *c)).collect();
    let g = line_galley(lp, &refs, 130.0);
    let gx = status_right - g.size().x;
    lp.galley(pos2(gx, cy - g.size().y / 2.0), g, p.ink2);
    match dotc {
        Some(c) => {
            lp.circle_filled(pos2(gx - 9.0, cy), 3.0, c);
        }
        None => paint_icon(
            ui,
            lp,
            "check",
            ic::CHECK,
            p.ok,
            Rect::from_center_size(pos2(gx - 10.0, cy), vec2(12.0, 12.0)),
            2.6,
        ),
    }
    // The row's buttons on hover or selection: its main action, and its menu.
    let mut ev = None;
    if hovered || (selected && !mini) {
        if mini {
            let cover = Rect::from_min_max(
                pos2(rr.right() - 64.0, cy - 15.0),
                pos2(rr.right() - 4.0, cy + 15.0),
            );
            lp.rect_filled(cover, CornerRadius::same(8), p.bg);
            lp.rect_stroke(
                cover,
                CornerRadius::same(8),
                Stroke::new(1.0, p.line2),
                StrokeKind::Inside,
            );
        }
        let (icon, cmd, label) = match r.status {
            Status::Downloading if r.live => (ic::PAUSE, Cmd::Stop, crate::i18n::t("Pause")),
            Status::Complete => (
                ic::FOLDER,
                Cmd::OpenFolder,
                crate::i18n::t("Show in folder"),
            ),
            _ => (ic::PLAY, Cmd::Resume, crate::i18n::t("Resume")),
        };
        let b1 = Rect::from_center_size(pos2(rr.right() - 46.0, cy), vec2(26.0, 26.0));
        let b2 = Rect::from_center_size(pos2(rr.right() - 18.0, cy), vec2(26.0, 26.0));
        for (k, (b, i, name)) in [(b1, icon, "act"), (b2, ic::DOTS, "more")]
            .into_iter()
            .enumerate()
        {
            let br = ui.interact(b, Id::unique(("calm-rowbtn", r.id, k)), Sense::click());
            if br.hovered() {
                lp.rect_filled(b, CornerRadius::same(8), p.line2);
                tip(
                    ui,
                    p,
                    b,
                    if k == 0 {
                        label
                    } else {
                        crate::i18n::t("More")
                    },
                );
            }
            paint_icon(
                ui,
                lp,
                name,
                i,
                if br.hovered() { p.ink } else { p.ink2 },
                b.shrink(6.0),
                1.9,
            );
            if br.clicked() {
                ev = Some(if k == 0 {
                    RowEvent::Action(cmd)
                } else {
                    RowEvent::Context(b.left_bottom())
                });
            }
        }
    }
    if ev.is_some() {
        return ev;
    }
    if resp.double_clicked() {
        return Some(RowEvent::Double);
    }
    if resp.secondary_clicked() {
        return resp.interact_pointer_pos().map(RowEvent::Context);
    }
    if resp.clicked() {
        let toggle = ui.input(|i| i.modifiers.command);
        return Some(RowEvent::Click(toggle));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tip for a very long address in a narrow window used to panic in `clamp`.
    #[test]
    fn a_long_tip_in_a_narrow_window_does_not_panic() {
        let ctx = egui::Context::default();
        let p = pal();
        let long = format!("https://example.com/{}", "a".repeat(4000));
        for width in [120.0, 300.0, 900.0] {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 200.0))),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let anchor = Rect::from_min_size(pos2(10.0, 10.0), vec2(40.0, 16.0));
                tip(ui, &p, anchor, &long);
                tip(ui, &p, anchor, "short");
            });
            out.textures_delta.clear();
        }
    }
    /// The menu button's menu: a press on its button isn't "outside" (so a second click can
    /// close it), and it closes once the pointer has been away from both for a moment.
    #[test]
    fn the_button_menu_closes_when_the_pointer_leaves() {
        use crate::chrome::{MenuEntry, PopupResult};
        let ctx = egui::Context::default();
        let entries = vec![
            MenuEntry::Item("Find", Cmd::Find, true, false),
            MenuEntry::Sub(
                "Tasks",
                true,
                vec![MenuEntry::Item("Batch", Cmd::Batch, true, false)],
            ),
        ];
        let owner = Rect::from_min_size(pos2(10.0, 10.0), vec2(30.0, 30.0));
        let frame = |t: f64, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                time: Some(t),
                events,
                ..Default::default()
            };
            let mut res = PopupResult::Open;
            let mut out = ctx.run_ui(input, |ui| {
                res = calm_popup(
                    ui.ctx(),
                    "t",
                    pos2(10.0, 44.0),
                    &entries,
                    &|_| None,
                    Some(owner),
                );
            });
            out.textures_delta.clear();
            res
        };
        let at = |x: f32, y: f32| egui::Event::PointerMoved(pos2(x, y));
        let press = |x: f32, y: f32, down: bool| egui::Event::PointerButton {
            pos: pos2(x, y),
            button: egui::PointerButton::Primary,
            pressed: down,
            modifiers: egui::Modifiers::NONE,
        };
        // Over the button, then a press on it: still open (the button's own click decides).
        assert!(matches!(
            frame(0.0, vec![at(20.0, 20.0)]),
            PopupResult::Open
        ));
        assert!(matches!(
            frame(0.1, vec![press(20.0, 20.0, true)]),
            PopupResult::Open
        ));
        assert!(matches!(
            frame(0.15, vec![press(20.0, 20.0, false)]),
            PopupResult::Open
        ));
        // Over the menu: open, however long.
        assert!(matches!(
            frame(0.2, vec![at(40.0, 60.0)]),
            PopupResult::Open
        ));
        assert!(matches!(frame(2.0, vec![]), PopupResult::Open));
        // Away: open for a moment, then closed.
        assert!(matches!(
            frame(2.1, vec![at(600.0, 500.0)]),
            PopupResult::Open
        ));
        assert!(matches!(frame(2.3, vec![]), PopupResult::Open));
        assert!(matches!(frame(2.6, vec![]), PopupResult::Dismissed));
    }

    /// Moving up a menu from an open submenu's row to the row above opens the upper row's
    /// submenu (it used to keep the lower one open, both rows lit).
    #[test]
    fn moving_up_switches_the_open_submenu() {
        use crate::chrome::{MenuEntry, PopupResult};
        let ctx = egui::Context::default();
        let path_id = Id::unique(("calm-popup-path", "u"));
        let entries = vec![
            MenuEntry::Sub(
                "View",
                true,
                vec![MenuEntry::Item("Find", Cmd::Find, true, false)],
            ),
            MenuEntry::Sub(
                "Help",
                true,
                vec![MenuEntry::Item("Batch", Cmd::Batch, true, false)],
            ),
        ];
        let frame = |t: f64, at: Pos2| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                time: Some(t),
                events: vec![egui::Event::PointerMoved(at)],
                ..Default::default()
            };
            let mut res = PopupResult::Open;
            let mut out = ctx.run_ui(input, |ui| {
                res = calm_popup(ui.ctx(), "u", pos2(10.0, 10.0), &entries, &|_| None, None);
            });
            out.textures_delta.clear();
            assert!(matches!(res, PopupResult::Open));
            ctx.data(|d| d.get_temp::<Vec<usize>>(path_id))
                .unwrap_or_default()
        };
        // Rows: View at y 14..39, Help at 39..64.
        assert_eq!(frame(0.0, pos2(40.0, 50.0)), vec![1]);
        assert_eq!(frame(0.1, pos2(40.0, 25.0)), vec![0]);
        assert_eq!(frame(0.2, pos2(40.0, 50.0)), vec![1]);
    }
}
