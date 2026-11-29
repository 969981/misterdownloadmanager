//! The workspace main window. The app still owns download commands and the list state.

use std::collections::VecDeque;
use std::time::Duration;

use egui::{Color32, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::app::View;
use crate::i18n::{self, t};
use crate::list::ListState;
use crate::model::{self, Category, Item, Status};
use crate::queue::Queue;
use crate::winui;

pub const MARGIN: f32 = 18.0;
pub const BAR_H: f32 = 58.0;
pub const HEADING_H: f32 = 56.0;
pub const MIN_DOCK_WIDTH: f32 = 1000.0;

#[cfg(any(windows, test))]
pub fn caption_menu(caption: Rect, menu_width: f32) -> Option<Rect> {
    // Three Windows caption buttons trail the menu. On smaller windows shorten the
    // title first, then use the separate menu row if there is too little room.
    let start =
        (caption.width() - 3.0 * winui::caption::CAPTION_BUTTON_W - menu_width - 12.0).min(273.0);
    (start >= 128.0).then(|| {
        Rect::from_center_size(
            pos2(
                caption.left() + start + menu_width * 0.5,
                caption.center().y,
            ),
            vec2(menu_width, 33.0),
        )
    })
}

pub fn settings_label() -> &'static str {
    t("Settings...").trim_end_matches(['.', '…'])
}

#[derive(Default)]
pub struct State {
    pub query: String,
    pub details_closed: bool,
    classic: Option<ListState>,
    workspace: Option<ListState>,
    series: VecDeque<(f64, f64)>,
    pub inspected: Option<u64>,
}

impl State {
    pub fn use_list(&mut self, list: &mut ListState, workspace: bool) -> bool {
        if workspace == self.classic.is_some() {
            return false;
        }
        if workspace {
            let next = self.workspace.take().unwrap_or_else(ListState::workspace);
            self.classic = Some(std::mem::replace(list, next));
        } else if let Some(classic) = self.classic.take() {
            self.workspace = Some(std::mem::replace(list, classic));
        }
        true
    }

    pub fn saved_layout(&self, list: &ListState) -> crate::list::Layout {
        self.classic.as_ref().unwrap_or(list).layout()
    }

    pub fn sample(&mut self, id: u64, live: bool, rate: f64, now: f64, ctx: &egui::Context) {
        if self.inspected != Some(id) {
            self.inspected = Some(id);
            self.series.clear();
        }
        while self.series.front().is_some_and(|&(at, _)| at < now - 60.0) {
            self.series.pop_front();
        }
        if live {
            if self.series.back().is_none_or(|&(at, _)| now - at >= 0.5) {
                self.series.push_back((now, rate.max(0.0)));
            }
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
}

/// Keep settings and rendering independent of whether the desktop is set to reduced motion.
pub fn motion() -> bool {
    #[cfg(windows)]
    {
        crate::win32::client_animations()
    }
    #[cfg(not(windows))]
    {
        true
    }
}

pub fn smooth(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

pub fn reveal(ui: &Ui, wanted: bool) -> f32 {
    if motion() {
        ui.ctx().animate_bool_with_time_and_easing(
            Id::unique("workspace-dock"),
            wanted,
            0.24,
            smooth,
        )
    } else if wanted {
        1.0
    } else {
        0.0
    }
}

pub fn progress(item: &Item) -> Option<f32> {
    if item.status == Status::Complete {
        return Some(1.0);
    }
    item.list_fraction().map(|fraction| fraction as f32)
}

pub fn status_ink(status: &str) -> Color32 {
    let c = crate::theme::colors();
    match status {
        "Downloading" => c.accent,
        "Complete" => c.success,
        "Stopped" => c.warning,
        "Error" => c.error,
        _ => c.muted,
    }
}

pub fn status_label(status: Status) -> &'static str {
    match status {
        Status::Downloading => t("Downloading"),
        Status::Queued => t("Waiting"),
        Status::Stopped => t("Paused"),
        Status::Complete => t("Complete"),
        Status::Error => t("Error"),
    }
}

pub fn progress_bar(p: &egui::Painter, r: Rect, fraction: f32, color: Color32) {
    p.rect_filled(
        winui::rect(r),
        r.height() / 2.0,
        crate::theme::colors().progress_track,
    );
    let fill = Rect::from_min_size(
        r.min,
        vec2(r.width() * fraction.clamp(0.0, 1.0), r.height()),
    );
    p.rect_filled(winui::rect(fill), r.height() / 2.0, color);
}

#[derive(Clone, Copy)]
pub enum Glyph {
    Plus,
    Magnet,
    Queue,
    Search,
    Dock,
    All,
    Down,
    Pause,
    Done,
    Alert,
    Folder,
    Options,
    Close,
    Play,
    File,
    Music,
    Video,
    Archive,
    Program,
    Disc,
    Sort,
}

fn glyph(p: &egui::Painter, logical: Rect, glyph: Glyph, color: Color32) {
    let r = winui::rect(logical);
    let at = |(x, y)| r.min + vec2(x, y) * (r.width() / 24.0);
    let stroke = Stroke::new(1.45, color);
    let line = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::line(
            pts.iter().copied().map(at).collect(),
            stroke,
        ));
    };
    let frame = |a, b| {
        p.rect_stroke(
            Rect::from_min_max(at(a), at(b)),
            2.0,
            stroke,
            StrokeKind::Inside,
        );
    };
    match glyph {
        Glyph::Plus => {
            line(&[(5., 12.), (19., 12.)]);
            line(&[(12., 5.), (12., 19.)]);
        }
        Glyph::Magnet => {
            line(&[
                (5., 5.),
                (5., 14.),
                (7., 18.),
                (12., 20.),
                (17., 18.),
                (19., 14.),
                (19., 5.),
                (15., 5.),
                (15., 14.),
                (12., 16.),
                (9., 14.),
                (9., 5.),
                (5., 5.),
            ]);
            line(&[(5., 8.5), (9., 8.5)]);
            line(&[(15., 8.5), (19., 8.5)]);
        }
        Glyph::Queue => {
            line(&[(4., 6.), (20., 6.)]);
            line(&[(4., 11.), (15., 11.)]);
            line(&[(4., 17.), (13., 17.)]);
            line(&[(17., 14.), (21., 17.), (17., 20.), (17., 14.)]);
        }
        Glyph::Search => {
            p.circle_stroke(at((10., 10.)), r.width() * 0.24, stroke);
            line(&[(14., 14.), (20., 20.)]);
        }
        Glyph::Dock => {
            frame((4., 5.), (20., 19.));
            line(&[(14., 5.), (14., 19.)]);
        }
        Glyph::All => {
            frame((4., 5.), (20., 19.));
            line(&[(4., 9.), (20., 9.)]);
            line(&[(8., 14.), (16., 14.)]);
        }
        Glyph::Down | Glyph::Done => {
            line(&[(4., 15.), (4., 20.), (20., 20.), (20., 15.)]);
            if matches!(glyph, Glyph::Down) {
                line(&[(12., 4.), (12., 15.)]);
                line(&[(8., 11.), (12., 15.), (16., 11.)]);
            } else {
                line(&[(6., 9.), (10., 13.), (17., 6.)]);
            }
        }
        Glyph::Pause => {
            line(&[(8., 5.), (8., 19.)]);
            line(&[(16., 5.), (16., 19.)]);
        }
        Glyph::Alert => {
            p.circle_stroke(at((12., 12.)), r.width() / 3.0, stroke);
            line(&[(12., 7.), (12., 12.)]);
            p.circle_filled(at((12., 16.)), 0.9, color);
        }
        Glyph::Folder => line(&[
            (4., 19.),
            (4., 6.),
            (10., 6.),
            (12., 9.),
            (20., 9.),
            (20., 19.),
            (4., 19.),
        ]),
        Glyph::Options => {
            for (x, y) in [(9., 7.), (15., 16.)] {
                line(&[(4., y), (x - 2.5, y)]);
                line(&[(x + 2.5, y), (20., y)]);
                p.circle_stroke(at((x, y)), r.width() * 0.09, stroke);
            }
        }
        Glyph::Close => {
            line(&[(6., 6.), (18., 18.)]);
            line(&[(18., 6.), (6., 18.)]);
        }
        Glyph::Play => line(&[(8., 5.), (20., 12.), (8., 19.), (8., 5.)]),
        Glyph::File => {
            line(&[
                (6., 4.),
                (14., 4.),
                (19., 9.),
                (19., 20.),
                (6., 20.),
                (6., 4.),
            ]);
            line(&[(14., 4.), (14., 9.), (19., 9.)]);
            line(&[(9., 13.), (16., 13.)]);
        }
        Glyph::Music => {
            line(&[(9., 17.), (9., 7.), (18., 4.), (18., 14.)]);
            p.circle_stroke(at((7., 17.)), 1.6, stroke);
            p.circle_stroke(at((16., 14.)), 1.6, stroke);
        }
        Glyph::Video => {
            frame((4., 5.), (20., 19.));
            line(&[(10., 9.), (15., 12.), (10., 15.), (10., 9.)]);
        }
        Glyph::Archive => {
            frame((4., 5.), (20., 19.));
            line(&[(4., 9.), (20., 9.)]);
            line(&[(10., 13.), (14., 13.)]);
        }
        Glyph::Program => {
            frame((4., 5.), (20., 19.));
            line(&[(4., 9.), (20., 9.)]);
            line(&[(11., 12.), (8., 15.), (11., 17.)]);
        }
        Glyph::Disc => {
            p.circle_stroke(at((12., 12.)), r.width() * 0.32, stroke);
            p.circle_stroke(at((12., 12.)), r.width() * 0.095, stroke);
            line(&[(15., 7.), (17., 9.)]);
        }
        Glyph::Sort => {
            line(&[(4., 7.), (20., 7.)]);
            line(&[(4., 12.), (16., 12.)]);
            line(&[(4., 17.), (11., 17.)]);
        }
    }
}

pub fn file_icon(p: &egui::Painter, at: Pos2, name: &str) {
    let c = crate::theme::colors();
    let extension = std::path::Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let (kind, ink) = match extension.as_str() {
        "iso" | "img" | "dmg" => (Glyph::Disc, c.accent),
        "zip" | "rar" | "7z" | "tar" | "zst" | "gz" => (Glyph::Archive, c.warning),
        "mp4" | "mov" | "webm" | "mkv" => (Glyph::Video, c.accent),
        "mp3" | "m4a" | "wav" | "flac" => (Glyph::Music, c.success),
        "exe" | "msi" | "appimage" => (Glyph::Program, c.accent),
        "torrent" => (Glyph::Magnet, c.accent),
        "pdf" => (Glyph::File, c.error),
        _ => (Glyph::File, c.muted),
    };
    let r = Rect::from_min_size(at, vec2(32.0, 32.0));
    p.rect_filled(winui::rect(r), 7.0, tint(c.list, ink, 0.17));
    glyph(p, r.shrink(6.0), kind, ink);
}

fn tint(start: Color32, end: Color32, t: f32) -> Color32 {
    crate::derive::mix(start, end, t)
}

fn surface(p: &egui::Painter, r: Rect, top: Color32, bottom: Color32) {
    let r = winui::rect(r);
    let mut mesh = egui::Mesh::default();
    for (point, color) in [
        (r.left_top(), top),
        (r.right_top(), top),
        (r.right_bottom(), bottom),
        (r.left_bottom(), bottom),
    ] {
        mesh.colored_vertex(point, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(mesh));
}

fn tinted_surface(p: &egui::Painter, r: Rect, color: Color32) {
    let theme = crate::theme::current();
    if theme.id == "workspace-violet-glass" {
        surface(
            p,
            r,
            tint(color, theme.palette(crate::theme::dark()).accent, 0.08),
            color,
        );
    } else {
        p.rect_filled(winui::rect(r), 0.0, color);
    }
}

pub fn dialog_footer(p: &egui::Painter, area: Rect) {
    let c = crate::theme::colors();
    tinted_surface(p, area, c.caption);
    winui::fill_l(
        p,
        area.left(),
        area.top(),
        area.right() - 1.0,
        area.top(),
        c.tree_frame,
    );
}

pub fn completion_header(ui: &Ui, area: Rect, info: &str) {
    let p = ui.painter();
    let c = crate::theme::colors();
    let badge = Rect::from_min_size(area.min, vec2(42.0, 42.0));
    p.rect_filled(winui::rect(badge), 9.0, c.selection);
    glyph(p, badge.shrink(11.0), Glyph::Done, c.success);
    label(
        ui,
        p,
        Rect::from_min_max(
            area.min + vec2(55.0, 0.0),
            pos2(area.right(), area.top() + 24.0),
        ),
        t("Download complete"),
        17.0,
        c.text,
        true,
        Id::unique("download-complete-title"),
    );
    label(
        ui,
        p,
        Rect::from_min_max(
            area.min + vec2(55.0, 27.0),
            pos2(area.right(), area.top() + 46.0),
        ),
        info,
        12.0,
        c.muted,
        false,
        Id::unique("download-complete-info"),
    );
}

#[allow(clippy::too_many_arguments)]
fn label(
    ui: &Ui,
    p: &egui::Painter,
    bounds: Rect,
    text: &str,
    size: f32,
    color: Color32,
    bold: bool,
    id: Id,
) {
    let font = label_font(size, bold);
    let fitted = winui::ellipsize(p, &font, text, bounds.width());
    let baseline = bounds.center().y + size * 0.36;
    let drawn = winui::text_font(p, font, bounds.left(), baseline, &fitted, color);
    if fitted != text {
        winui::full_on_hover(ui, drawn, id, text);
    }
}

fn label_font(size: f32, bold: bool) -> egui::FontId {
    let mut font = if bold {
        winui::tahoma_bold()
    } else {
        winui::tahoma()
    };
    font.size = size;
    font
}

struct NavText {
    lines: Vec<String>,
    shortened: bool,
}

impl NavText {
    const LINE_H: f32 = 15.0;

    fn new(
        p: &egui::Painter,
        font: &egui::FontId,
        text: &str,
        width: f32,
        max_lines: usize,
    ) -> Self {
        let mut lines = winui::wrap_lines_font(p, font.clone(), text, width);
        let shortened = lines.len() > max_lines;
        if shortened {
            lines.truncate(max_lines);
            let last = lines.last_mut().expect("at least one navigation line");
            *last = winui::ellipsize(p, font, &format!("{last}…"), width);
        }
        Self { lines, shortened }
    }

    fn height(&self, min: f32) -> f32 {
        min.max(self.lines.len() as f32 * Self::LINE_H + 8.0)
    }

    #[allow(clippy::too_many_arguments)]
    fn paint(
        &self,
        ui: &Ui,
        p: &egui::Painter,
        bounds: Rect,
        font: egui::FontId,
        color: Color32,
        id: Id,
        full: &str,
    ) {
        let first = bounds.center().y + font.size * 0.36
            - (self.lines.len().saturating_sub(1) as f32 * Self::LINE_H / 2.0);
        for (i, line) in self.lines.iter().enumerate() {
            winui::text_font(
                p,
                font.clone(),
                bounds.left(),
                first + i as f32 * Self::LINE_H,
                line,
                color,
            );
        }
        if self.shortened {
            winui::full_on_hover(ui, winui::rect(bounds).intersect(p.clip_rect()), id, full);
        }
    }
}

fn button(ui: &Ui, bounds: Rect, id: Id, text: &str, symbol: Glyph, accent: bool) -> bool {
    let p = ui.painter();
    let c = crate::theme::colors();
    let tr = ui.interact(winui::rect(bounds), id, Sense::click());
    let hover = if motion() {
        ui.ctx()
            .animate_bool_with_time(id.with("hover"), tr.hovered(), 0.12)
    } else if tr.hovered() {
        1.0
    } else {
        0.0
    };
    let base = if accent { c.button_accent } else { c.button };
    let hot = if accent {
        c.button_accent_hot
    } else {
        c.toolbar_hot
    };
    let bg = if tr.is_pointer_button_down_on() {
        if accent {
            c.button_accent_pressed
        } else {
            c.toolbar_pressed
        }
    } else {
        tint(base, hot, hover)
    };
    let ink = if accent { c.button_accent_text } else { c.text };
    let r = winui::rect(bounds);
    let radius = crate::theme::metrics().control_radius;
    p.rect_filled(r, radius, bg);
    if !accent {
        p.rect_stroke(
            r,
            radius,
            Stroke::new(1.0, c.button_border),
            StrokeKind::Inside,
        );
    }
    if tr.has_focus() {
        winui::focus_ring(p, r.shrink(2.0));
    }
    let icon = Rect::from_center_size(
        pos2(
            bounds.left()
                + if bounds.width() <= 46.0 {
                    bounds.width() / 2.0
                } else {
                    18.0
                },
            bounds.center().y,
        ),
        vec2(19.0, 19.0),
    );
    glyph(p, icon, symbol, ink);
    if bounds.width() > 46.0 {
        label(
            ui,
            p,
            Rect::from_min_max(bounds.min + vec2(34.0, 0.0), bounds.max - vec2(6.0, 0.0)),
            text,
            13.0,
            ink,
            accent,
            id,
        );
    }
    winui::expose(&tr, egui::Role::Button, text, true, None);
    if bounds.width() <= 46.0 {
        tr.clone().on_hover_text(text);
    }
    tr.clicked()
}

#[allow(clippy::too_many_arguments)]
pub fn nav_item(
    ui: &mut Ui,
    bounds: Rect,
    id: Id,
    text: &str,
    symbol: Glyph,
    tab: bool,
    active: bool,
) -> egui::Response {
    let p = ui.painter();
    let c = crate::theme::colors();
    let rect = winui::rect(bounds);
    let sense = if !tab || active {
        Sense::click()
    } else {
        winui::pointer_only()
    };
    let response = ui.interact(rect, id, sense);
    winui::expose(
        &response,
        if tab {
            egui::Role::Tab
        } else {
            egui::Role::Button
        },
        text,
        true,
        tab.then_some(active),
    );
    let hover = if motion() {
        ui.ctx()
            .animate_bool_with_time(id.with("hover"), response.hovered(), 0.12)
    } else if response.hovered() {
        1.0
    } else {
        0.0
    };
    if active || hover > 0.0 {
        p.rect_filled(
            rect,
            crate::theme::metrics().control_radius,
            if active {
                c.selection
            } else {
                c.toolbar_hot.gamma_multiply(hover)
            },
        );
    }
    if active {
        let mark = Rect::from_min_size(
            pos2(bounds.left(), bounds.center().y - 8.0),
            vec2(3.0, 16.0),
        );
        p.rect_filled(winui::rect(mark), 1.5, c.accent);
    }
    if response.has_focus() {
        winui::focus_ring(p, rect.shrink(1.0));
    }
    glyph(
        p,
        Rect::from_min_size(
            pos2(bounds.left() + 12.0, bounds.center().y - 9.0),
            vec2(18.0, 18.0),
        ),
        symbol,
        if active { c.accent } else { c.muted },
    );
    let label = Rect::from_min_max(bounds.min + vec2(40.0, 0.0), bounds.max - vec2(8.0, 0.0));
    let font = label_font(13.0, active);
    NavText::new(p, &font, text, label.width(), 2).paint(ui, p, label, font, c.text, id, text);
    response
}

pub enum BarAction {
    New,
    Torrent,
    Scheduler,
    Details,
}

pub fn command_bar(
    ui: &mut Ui,
    rect: Rect,
    query: &mut String,
    focus_search: bool,
) -> Option<BarAction> {
    let p = ui.painter().clone();
    let c = crate::theme::colors();
    tinted_surface(&p, rect, c.caption);
    winui::fill_l(
        &p,
        rect.left(),
        rect.bottom() - 1.0,
        rect.right(),
        rect.bottom() - 1.0,
        c.tree_frame,
    );
    let mut x = rect.left() + MARGIN;
    let y = rect.top() + 10.0;
    let height = 36.0;
    let narrow = rect.width() < 770.0;
    let mut action = None;
    for (symbol, caption, normal, cmd, main) in [
        (
            Glyph::Plus,
            t("Add new download"),
            148.0_f32,
            BarAction::New,
            true,
        ),
        (
            Glyph::Magnet,
            i18n::tc("toolbar", "Add Torrent"),
            126.0,
            BarAction::Torrent,
            false,
        ),
        (
            Glyph::Queue,
            i18n::tc("toolbar", "Scheduler"),
            127.0,
            BarAction::Scheduler,
            false,
        ),
    ] {
        let w = if main {
            let label = winui::text_width_font(&p, label_font(13.0, true), caption).ceil();
            let reserved = if narrow { 278.0 } else { 450.0 };
            (rect.width() - reserved).clamp(36.0, normal.max(label + 44.0))
        } else if narrow {
            36.0
        } else {
            normal
        };
        if button(
            ui,
            Rect::from_min_size(pos2(x, y), vec2(w, height)),
            Id::unique(("workspace-command", x.to_bits())),
            caption,
            symbol,
            main,
        ) {
            action = Some(cmd);
        }
        x += w + 9.0;
    }
    let right = rect.right() - MARGIN;
    let toggle = Rect::from_min_size(pos2(right - 42.0, y), vec2(42.0, height));
    if button(
        ui,
        toggle,
        Id::unique("workspace-detail-toggle"),
        t("Task details"),
        Glyph::Dock,
        false,
    ) {
        action = Some(BarAction::Details);
    }
    let search_w = (toggle.left() - x - 10.0).clamp(90.0, 302.0);
    let search = Rect::from_min_size(
        pos2(toggle.left() - 10.0 - search_w, y),
        vec2(search_w, height),
    );
    let edit_id = Id::unique("workspace-search");
    let focused = ui.memory(|m| m.has_focus(edit_id) || m.had_focus_last_frame(edit_id));
    if focused && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        query.clear();
        ui.memory_mut(|m| m.surrender_focus(edit_id));
    }
    p.rect_filled(winui::rect(search), 7.0, c.field);
    p.rect_stroke(
        winui::rect(search),
        7.0,
        Stroke::new(
            1.0,
            if ui.memory(|m| m.has_focus(edit_id)) {
                c.accent
            } else {
                c.field_border
            },
        ),
        StrokeKind::Inside,
    );
    glyph(
        &p,
        Rect::from_min_size(search.min + vec2(10.0, 9.0), vec2(18.0, 18.0)),
        Glyph::Search,
        c.muted,
    );
    let show_shortcut = query.is_empty() && !focused && search_w >= 260.0;
    let end_inset = if !query.is_empty() {
        35.0
    } else if show_shortcut {
        65.0
    } else {
        12.0
    };
    let inner = Rect::from_min_max(
        search.min + vec2(32.0, 10.0),
        search.max - vec2(end_inset, 9.0),
    );
    let hint = t("Search file names or addresses");
    let short_hint = winui::ellipsize(&p, &winui::tahoma(), hint, inner.width() - 1.0);
    let response = ui.put(
        winui::rect(inner),
        egui::TextEdit::singleline(query)
            .id(edit_id)
            .hint_text(short_hint.as_str())
            .margin(egui::Margin::ZERO)
            .font(winui::tahoma())
            .frame(egui::Frame::NONE)
            .text_color(c.text)
            .desired_width(inner.width())
            .align(egui::Align2([winui::start_align(), egui::Align::TOP])),
    );
    if short_hint != hint {
        response.clone().on_hover_text(hint);
    }
    if show_shortcut {
        let badge = Rect::from_min_size(pos2(search.right() - 56.0, y + 8.0), vec2(47.0, 20.0));
        p.rect_filled(winui::rect(badge), 4.0, c.caption);
        p.rect_stroke(
            winui::rect(badge),
            4.0,
            Stroke::new(1.0, c.field_border),
            StrokeKind::Inside,
        );
        let keys = if cfg!(target_os = "macos") {
            "⌘F"
        } else {
            "Ctrl+F"
        };
        p.text(
            winui::rect(badge).center(),
            egui::Align2::CENTER_CENTER,
            keys,
            egui::FontId::proportional(10.0),
            c.muted,
        );
    }
    if focus_search {
        response.request_focus();
    }
    if !query.is_empty()
        && button(
            ui,
            Rect::from_min_size(
                pos2(search.right() - 31.0, search.top() + 4.0),
                vec2(27.0, 28.0),
            ),
            Id::unique("workspace-clear-search"),
            t("Clear"),
            Glyph::Close,
            false,
        )
    {
        query.clear();
        response.request_focus();
    }
    action
}

pub struct NavRow {
    pub label: String,
    pub icon: Glyph,
    pub view: View,
    pub count: Option<usize>,
}

pub fn nav_groups(
    queues: &[Queue],
    count: impl Fn(View) -> usize,
) -> [(&'static str, Vec<NavRow>); 3] {
    let statuses = [
        (View::All, t("All Downloads"), Glyph::All),
        (
            View::Status(Status::Downloading),
            t("Downloading"),
            Glyph::Down,
        ),
        (View::Status(Status::Stopped), t("Paused"), Glyph::Pause),
        (View::Finished(None), t("Finished"), Glyph::Done),
        (View::Status(Status::Error), t("Error"), Glyph::Alert),
    ]
    .into_iter()
    .map(|(view, label, icon)| NavRow {
        label: label.to_owned(),
        icon,
        view,
        count: Some(count(view)),
    })
    .collect();
    let categories = Category::named()
        .into_iter()
        .map(|category| NavRow {
            label: t(&category.label()).to_owned(),
            icon: match category {
                Category::Compressed => Glyph::Archive,
                Category::Documents => Glyph::File,
                Category::Music => Glyph::Music,
                Category::Programs => Glyph::Program,
                Category::Video => Glyph::Video,
                Category::Torrents => Glyph::Magnet,
                _ => Glyph::Folder,
            },
            view: View::Cat(category),
            count: None,
        })
        .collect();
    let queues = queues
        .iter()
        .enumerate()
        .map(|(index, queue)| NavRow {
            label: t(&queue.name).to_owned(),
            icon: Glyph::Queue,
            view: View::Queue(index),
            count: None,
        })
        .collect();
    [
        (t("Download tasks"), statuses),
        (t("Categories"), categories),
        (t("Queues"), queues),
    ]
}

const NAV_LEADING: f32 = 12.0;
const NAV_TRAILING: f32 = 18.0;
const NAV_LABEL_X: f32 = 40.0;
const NAV_LABEL_END: f32 = 8.0;
const NAV_COUNT_END: f32 = 9.0;

fn counter_space(p: &egui::Painter, number: Option<&str>) -> f32 {
    number.map_or(NAV_LABEL_END, |n| {
        winui::text_width(p, n).ceil() + NAV_COUNT_END + 8.0
    })
}

pub fn sidebar_width(p: &egui::Painter, window_width: f32, groups: &[(&str, Vec<NavRow>)]) -> f32 {
    let heading_font = label_font(12.0, true);
    let row_font = label_font(13.0, true);
    let measure = |font: &egui::FontId, text: &str| winui::text_width_font(p, font.clone(), text);
    let mut widest = NAV_LABEL_X + measure(&row_font, settings_label()) + NAV_LABEL_END;
    for (heading, rows) in groups.iter().filter(|(_, rows)| !rows.is_empty()) {
        widest = widest.max(22.0 + measure(&heading_font, heading));
        for row in rows {
            let count = row.count.map(|n| i18n::integer(n as u64));
            widest = widest.max(
                NAV_LABEL_X + measure(&row_font, &row.label) + counter_space(p, count.as_deref()),
            );
        }
    }
    let preferred = (window_width * 0.151).clamp(144.0, 218.0);
    // At smaller widths the rail starts wrapping while the list and command bar keep their room.
    let max = (window_width * 0.36).clamp(144.0, 320.0);
    ((widest + NAV_LEADING + NAV_TRAILING + 4.0).ceil()).clamp(preferred, max)
}

struct NavRowLayout {
    label: NavText,
    count: Option<String>,
    count_space: f32,
    height: f32,
}

struct NavGroupLayout {
    heading: NavText,
    heading_height: f32,
    rows: Vec<NavRowLayout>,
}

fn sidebar_groups(
    p: &egui::Painter,
    area_width: f32,
    groups: &[(&str, Vec<NavRow>)],
) -> Vec<NavGroupLayout> {
    let row_width = area_width - NAV_LEADING - NAV_TRAILING;
    let heading_font = label_font(12.0, true);
    let row_font = label_font(13.0, true);
    groups
        .iter()
        .enumerate()
        .map(|(group, (title, rows))| {
            let heading = NavText::new(p, &heading_font, title, row_width - 12.0, 3);
            let heading_height = heading.height(28.0);
            let rows = rows
                .iter()
                .map(|row| {
                    let count = row.count.map(|n| i18n::integer(n as u64));
                    let count_space = counter_space(p, count.as_deref());
                    let label = NavText::new(
                        p,
                        &row_font,
                        &row.label,
                        row_width - NAV_LABEL_X - count_space,
                        3,
                    );
                    let height = label.height(if group == 0 { 35.0 } else { 30.0 });
                    NavRowLayout {
                        label,
                        count,
                        count_space,
                        height,
                    }
                })
                .collect();
            NavGroupLayout {
                heading,
                heading_height,
                rows,
            }
        })
        .collect()
}

#[cfg(test)]
pub(crate) fn check_sidebar(p: &egui::Painter, width: f32, groups: &[(&str, Vec<NavRow>)]) {
    let row_width = width - NAV_LEADING - NAV_TRAILING;
    let code = i18n::code();
    let settings = NavText::new(
        p,
        &label_font(13.0, false),
        settings_label(),
        row_width - NAV_LABEL_X - NAV_LABEL_END,
        2,
    );
    assert!(!settings.shortened, "{code}: {}", settings_label());
    for ((heading, rows), layout) in groups.iter().zip(sidebar_groups(p, width, groups)) {
        assert!(!layout.heading.shortened, "{code}: {heading}");
        for (row, measure) in rows.iter().zip(&layout.rows) {
            assert!(!measure.label.shortened, "{code}: {}", row.label);
        }
    }
}

pub enum NavAction {
    View(View),
    Context(View, Pos2),
    Settings,
}

pub fn sidebar(
    ui: &mut Ui,
    area: Rect,
    groups: &[(&str, Vec<NavRow>)],
    selected: View,
) -> Option<NavAction> {
    let c = crate::theme::colors();
    let p = ui.painter().with_clip_rect(winui::rect(area));
    tinted_surface(&p, area, c.tree);
    winui::fill_l(
        &p,
        area.right() - 1.0,
        area.top(),
        area.right() - 1.0,
        area.bottom(),
        c.tree_frame,
    );
    let mut y = area.top() + 17.0;
    let row_left = area.left() + NAV_LEADING;
    let row_width = area.width() - NAV_LEADING - NAV_TRAILING;
    let settings_top = area.bottom() - 57.0;
    let body = Rect::from_min_max(area.min, pos2(area.right(), settings_top - 4.0));
    let p_body = p.with_clip_rect(winui::rect(body));
    let layout = sidebar_groups(&p, area.width(), groups);
    let groups_height: f32 = layout
        .iter()
        .filter(|group| !group.rows.is_empty())
        .map(|group| {
            group.heading_height
                + 5.0
                + 29.0
                + group.rows.iter().map(|row| row.height + 4.0).sum::<f32>()
        })
        .sum();
    let scroll_id = Id::unique("workspace-nav-scroll");
    let mut scroll = ui
        .data(|d| d.get_temp::<f32>(scroll_id))
        .unwrap_or_default();
    if ui.rect_contains_pointer(winui::rect(body)) {
        scroll -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    let total = (groups_height - 6.0).max(0.0);
    scroll = scroll.clamp(0.0, (total - body.height()).max(0.0));
    if total > body.height() {
        let track = Rect::from_min_max(
            pos2(area.right() - crate::scrollbar::THICK - 1.0, body.top()),
            pos2(area.right() - 1.0, body.bottom()),
        );
        crate::scrollbar::bar(
            ui,
            scroll_id.with("bar"),
            winui::rect(track),
            true,
            total,
            body.height(),
            34.0,
            &mut scroll,
        );
    }
    ui.data_mut(|d| d.insert_temp(scroll_id, scroll));
    y -= scroll;
    let mut result = None;
    let mut marker = None;
    let rule = |p: &egui::Painter, y| {
        winui::fill_l(
            p,
            area.left() + 21.0,
            y,
            area.right() - 22.0,
            y,
            c.tree_frame,
        );
    };
    let mut first = true;
    for (group, ((heading, rows), measures)) in groups.iter().zip(&layout).enumerate() {
        if rows.is_empty() {
            continue;
        }
        if !first {
            rule(&p_body, y - 12.0);
        }
        first = false;
        let heading_rect = Rect::from_min_size(
            pos2(row_left + 10.0, y),
            vec2(row_width - 12.0, measures.heading_height),
        );
        if heading_rect.intersects(body) {
            measures.heading.paint(
                ui,
                &p_body,
                heading_rect,
                label_font(12.0, true),
                c.muted,
                Id::unique(("workspace-nav-heading", group)),
                heading,
            );
        }
        y += measures.heading_height + 5.0;
        for (index, (row, measure)) in rows.iter().zip(&measures.rows).enumerate() {
            let r = Rect::from_min_size(pos2(row_left, y), vec2(row_width, measure.height));
            y += measure.height + 4.0;
            let active = selected == row.view;
            if active {
                marker = Some(r.center().y);
            }
            let visible = r.intersect(body);
            if visible.is_negative() {
                continue;
            }
            let id = Id::unique(("workspace-nav", group, index));
            let response = ui.interact(winui::rect(visible), id, Sense::click());
            winui::expose(
                &response,
                egui::Role::TreeItem,
                &row.label,
                true,
                Some(active),
            );
            if active || response.hovered() {
                p_body.rect_filled(
                    winui::rect(r),
                    crate::theme::metrics().control_radius,
                    if active { c.selection } else { c.toolbar_hot },
                );
            }
            if response.has_focus() {
                winui::focus_ring(&p_body, winui::rect(r.shrink(1.0)));
            }
            glyph(
                &p_body,
                Rect::from_min_size(pos2(r.left() + 12.0, r.center().y - 9.0), vec2(18.0, 18.0)),
                row.icon,
                if active { c.accent } else { c.muted },
            );
            measure.label.paint(
                ui,
                &p_body,
                Rect::from_min_max(
                    r.min + vec2(NAV_LABEL_X, 0.0),
                    r.max - vec2(measure.count_space, 0.0),
                ),
                label_font(13.0, active),
                c.text,
                id,
                &row.label,
            );
            if let Some(count) = &measure.count {
                winui::text_right(
                    &p_body,
                    r.right() - NAV_COUNT_END,
                    r.center().y + 4.0,
                    count,
                    c.muted,
                );
            }
            if response.clicked() {
                result = Some(NavAction::View(row.view));
            }
            if response.secondary_clicked()
                && let Some(at) = response.interact_pointer_pos()
            {
                result = Some(NavAction::Context(row.view, at));
            }
        }
        y += 29.0;
    }
    if let Some(target) = marker {
        let center = if motion()
            && scroll == ui.data(|d| d.get_temp::<f32>(scroll_id.with("last")).unwrap_or(scroll))
        {
            ui.ctx()
                .animate_value_with_time(scroll_id.with("marker"), target, 0.17)
        } else {
            target
        };
        p_body.rect_filled(
            winui::rect(Rect::from_min_size(
                pos2(row_left, center - 9.0),
                vec2(3.0, 18.0),
            )),
            1.5,
            c.accent,
        );
    }
    ui.data_mut(|d| d.insert_temp(scroll_id.with("last"), scroll));
    rule(&p, settings_top);
    if nav_item(
        ui,
        Rect::from_min_size(pos2(row_left, settings_top + 7.0), vec2(row_width, 40.0)),
        Id::unique("workspace-settings"),
        settings_label(),
        Glyph::Options,
        false,
        false,
    )
    .clicked()
    {
        result = Some(NavAction::Settings);
    }
    result
}

pub fn heading(ui: &Ui, area: Rect, title: &str) -> Option<Pos2> {
    let p = ui.painter();
    let c = crate::theme::colors();
    let sort = Rect::from_min_size(
        pos2(area.right() - 120.0, area.top() + 12.0),
        vec2(120.0, 30.0),
    );
    label(
        ui,
        p,
        Rect::from_min_max(area.min, pos2(sort.left() - 8.0, area.bottom())),
        title,
        24.0,
        c.text,
        true,
        Id::unique("workspace-heading"),
    );
    winui::fill_l(
        p,
        area.left(),
        area.bottom() - 1.0,
        area.right(),
        area.bottom() - 1.0,
        c.tree_frame,
    );
    button(
        ui,
        sort,
        Id::unique("workspace-sort"),
        t("Sort by"),
        Glyph::Sort,
        false,
    )
    .then_some(pos2(winui::mx(sort.left()), sort.bottom()))
}

pub enum DetailAction {
    Close,
    Properties,
    Folder,
    Pause,
    Resume,
}

pub fn details(
    ui: &mut Ui,
    open_rect: Rect,
    visible: Rect,
    item: &Item,
    state: &State,
    fraction: f32,
) -> Option<DetailAction> {
    let c = crate::theme::colors();
    let mut panel = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("workspace-details")
            .max_rect(winui::rect(open_rect)),
    );
    panel.set_clip_rect(winui::rect(visible));
    let p = panel.painter().clone();
    tinted_surface(&p, open_rect, c.tab_page);
    winui::fill_l(
        &p,
        open_rect.left(),
        open_rect.top(),
        open_rect.left(),
        open_rect.bottom(),
        c.tree_frame,
    );
    // Delay hit targets until the dock has settled so clicks can't land on moving controls.
    if fraction < 0.96 {
        panel.disable();
    }
    let left = open_rect.left() + 18.0;
    let right = open_rect.right() - 18.0;
    let top = open_rect.top();
    let wide = right - left;
    let draw = |y: f32, h: f32, value: &str, size: f32, ink: Color32, strong| {
        label(
            &panel,
            &p,
            Rect::from_min_size(pos2(left, top + y), vec2(wide, h)),
            value,
            size,
            ink,
            strong,
            Id::unique(("detail", (y as i32))),
        );
    };
    draw(10.0, 31.0, t("Task details"), 17.0, c.text, true);
    let mut action = None;
    if button(
        &panel,
        Rect::from_min_size(pos2(right - 30.0, top + 11.0), vec2(30.0, 28.0)),
        Id::unique("workspace-details-close"),
        t("Close"),
        Glyph::Close,
        false,
    ) {
        action = Some(DetailAction::Close);
    }
    draw(
        53.0,
        35.0,
        &i18n::isolate(&item.file_name),
        15.0,
        c.text,
        true,
    );
    draw(87.0, 22.0, status_label(item.status), 12.0, c.muted, false);
    draw(117.0, 24.0, t("Transfer rate"), 12.0, c.muted, false);
    let rate = if motion() {
        f64::from(ui.ctx().animate_value_with_time(
            Id::unique("workspace-rate").with(item.id),
            item.rate() as f32,
            0.18,
        ))
    } else {
        item.rate()
    };
    let rate_text = if item.live.is_some() {
        model::rate(rate)
    } else {
        "—".into()
    };
    draw(139.0, 38.0, &rate_text, 26.0, c.accent, true);
    let height = open_rect.height();
    let show_graph = height >= 465.0 && (item.live.is_some() || !state.series.is_empty());
    if show_graph {
        graph(
            &p,
            Rect::from_min_size(pos2(left, top + 190.0), vec2(wide, 72.0)),
            &state.series,
            ui.input(|i| i.time),
        );
        draw(265.0, 17.0, t("Last 60 seconds"), 11.0, c.muted, false);
    }
    let y = if show_graph { 297.0 } else { 188.0 };
    let actual = progress(item);
    let percent = actual.map_or_else(|| "—".into(), |value| i18n::percent(value as f64, 0));
    draw(y, 29.0, &percent, 17.0, c.text, true);
    let animated = actual.map_or(0.0, |v| {
        if motion() {
            ui.ctx().animate_value_with_time(
                Id::unique("workspace-detail-progress").with(item.id),
                v,
                0.28,
            )
        } else {
            v
        }
    });
    progress_bar(
        &p,
        Rect::from_min_size(pos2(left, top + y + 36.0), vec2(wide, 6.0)),
        animated,
        c.accent,
    );
    if height > 408.0 {
        let read = match item.size {
            Some(size) => format!("{} / {}", model::size(item.downloaded), model::size(size)),
            None => model::size(item.downloaded),
        };
        draw(y + 47.0, 22.0, &read, 12.0, c.muted, false);
        key_value(
            &panel,
            &p,
            Rect::from_min_size(pos2(left, top + y + 77.0), vec2(wide, 25.0)),
            t("Time left"),
            &item.time_left(),
            "time-left",
        );
    }
    if height > 542.0 {
        let path = item
            .dest
            .parent()
            .map(|p| p.to_string_lossy())
            .unwrap_or_default();
        key_value(
            &panel,
            &p,
            Rect::from_min_size(pos2(left, top + y + 107.0), vec2(wide, 25.0)),
            t("Save to"),
            &i18n::ltr(&path),
            "save-to",
        );
    }
    let props_y = open_rect.bottom() - 44.0;
    let column = (wide - 8.0) * 0.5;
    if height >= 317.0 {
        let button_y = props_y - 42.0;
        if item.live.is_some() || item.can_start() {
            let live = item.live.is_some();
            if button(
                &panel,
                Rect::from_min_size(pos2(left, button_y), vec2(column, 33.0)),
                Id::unique("workspace-details-transfer"),
                if live { t("Stop") } else { t("Resume") },
                if live { Glyph::Pause } else { Glyph::Play },
                true,
            ) {
                action = Some(if live {
                    DetailAction::Pause
                } else {
                    DetailAction::Resume
                });
            }
        }
        if button(
            &panel,
            Rect::from_min_size(pos2(right - column, button_y), vec2(column, 33.0)),
            Id::unique("workspace-details-folder"),
            t("Open folder"),
            Glyph::Folder,
            false,
        ) {
            action = Some(DetailAction::Folder);
        }
    }
    if button(
        &panel,
        Rect::from_min_size(pos2(left, props_y), vec2(wide, 32.0)),
        Id::unique("workspace-details-properties"),
        t("File Properties"),
        Glyph::File,
        false,
    ) {
        action = Some(DetailAction::Properties);
    }
    action
}

fn key_value(ui: &Ui, p: &egui::Painter, r: Rect, key: &str, value: &str, id: &str) {
    let c = crate::theme::colors();
    let split = r.left() + r.width() * 0.40;
    label(
        ui,
        p,
        Rect::from_min_max(r.min, pos2(split - 8.0, r.bottom())),
        key,
        12.0,
        c.muted,
        false,
        Id::unique((id, "key")),
    );
    label(
        ui,
        p,
        Rect::from_min_max(pos2(split, r.top()), r.max),
        value,
        12.0,
        c.text,
        false,
        Id::unique((id, "value")),
    );
}

fn graph(p: &egui::Painter, area: Rect, points: &VecDeque<(f64, f64)>, now: f64) {
    let c = crate::theme::colors();
    let p = p.with_clip_rect(winui::rect(area));
    for step in 0..4 {
        let y = area.top() + area.height() * step as f32 / 3.0;
        winui::fill_l(&p, area.left(), y, area.right(), y, c.list_grid);
    }
    if points.len() < 2 {
        return;
    }
    let max = points.iter().map(|&(_, rate)| rate).fold(1.0, f64::max) * 1.12;
    let mut curve = Vec::with_capacity(points.len());
    for &(sample, rate) in points {
        let age = ((now - sample) / 60.0).clamp(0.0, 1.0) as f32;
        curve.push(pos2(
            winui::mx(area.right() - age * area.width()),
            area.bottom() - (rate / max) as f32 * area.height(),
        ));
    }
    let mut mesh = egui::Mesh::default();
    for (idx, point) in curve.iter().enumerate() {
        mesh.colored_vertex(*point, c.accent.gamma_multiply(0.28));
        mesh.colored_vertex(pos2(point.x, area.bottom()), Color32::TRANSPARENT);
        if idx > 0 {
            let i = (idx * 2) as u32;
            mesh.add_triangle(i - 2, i - 1, i);
            mesh.add_triangle(i - 1, i + 1, i);
        }
    }
    p.add(egui::Shape::mesh(mesh));
    p.add(egui::Shape::line(curve, Stroke::new(1.7, c.accent)));
}
