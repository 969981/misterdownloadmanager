//! The small message boxes and questions in the Calm design (View → Interface → Calm): Confirm
//! deletion of downloads, Duplicate download link, Create folder, the notices… Each stays its
//! own window and keeps its answers, keys and boxes; only the drawing is Calm's: a header with
//! an icon in an accent tile and the title in semibold, the message under it, Calm check boxes
//! and choices, and the buttons at the bottom right (the default one, which Enter presses, in
//! the accent; red where it deletes). On macOS the title bar is merged into the sheet, which
//! draws its own ×.

use std::path::Path;

use egui::{Color32, CornerRadius, Id, Rect, Sense, Stroke, Ui, pos2, vec2};

use super::{
    Confirm, ConfirmDelete, CreateFolder, DeleteCategory, Duplicate, ExistingFiles, LimitNotice,
    Nth, Outcome, TurnOffCountdown, dialog_window,
};
use crate::app::calm::{Pal, alpha, bold, font, ic, paint_file_icon, paint_icon, pal, tip};
use crate::calm_form::{self as sheet, Sheet, foot_button, medium_w};
use crate::calm_sheet::{Tick, paint_box};
use crate::winui;

/// A box's width (the prototype's sheets).
pub(super) const W: f32 = 440.0;
/// The sides' margin.
const PAD: f32 = 20.0;
/// The header's tile, and where the text column starts (under the title).
const TILE: f32 = 32.0;
const TEXT_X: f32 = PAD + TILE + 14.0;
/// The header's middle, and where the message starts under it.
const HEAD_CY: f32 = 36.0;
const BODY_TOP: f32 = 60.0;
/// The message's size and its lines' height.
const TEXT_SIZE: f32 = 13.0;
const LINE_H: f32 = 19.5;
/// The buttons: their height, the room above them and under them.
const BTN_H: f32 = 32.0;
const ABOVE_BTNS: f32 = 24.0;
const BELOW_BTNS: f32 = 20.0;

const IC_WARN: &str = r#"<path d="M10.3 4.2 2.6 17.5A2 2 0 0 0 4.3 20.5h15.4a2 2 0 0 0 1.7-3L13.7 4.2a2 2 0 0 0-3.4 0z"/><path d="M12 9.5v4.5"/><circle cx="12" cy="17.2" r=".6" fill="currentColor"/>"#;
const IC_ASK: &str = r#"<circle cx="12" cy="12" r="9"/><path d="M9.6 9.3a2.5 2.5 0 0 1 4.8 1c0 1.7-2.4 2.2-2.4 3.7"/><circle cx="12" cy="17.2" r=".6" fill="currentColor"/>"#;
const IC_INFO: &str = r#"<circle cx="12" cy="12" r="9"/><path d="M12 11v5.5"/><circle cx="12" cy="7.8" r=".6" fill="currentColor"/>"#;
const IC_POWER: &str = r#"<path d="M12 3v8"/><path d="M6.6 6.6a7.5 7.5 0 1 0 10.8 0"/>"#;

/// The header's icon.
#[derive(Clone, Copy)]
pub(super) enum Icon {
    Info,
    Warn,
    Ask,
    Delete,
    Folder,
    Clock,
    Lock,
    Link,
    Power,
}

impl Icon {
    fn svg(self) -> (&'static str, &'static str) {
        match self {
            Icon::Info => ("msg-info", IC_INFO),
            Icon::Warn => ("msg-warn", IC_WARN),
            Icon::Ask => ("msg-ask", IC_ASK),
            Icon::Delete => ("msg-delete", ic::DELETE),
            Icon::Folder => ("msg-folder", ic::FOLDER),
            Icon::Clock => ("msg-clock", ic::CLOCK),
            Icon::Lock => ("msg-lock", ic::LOCK),
            Icon::Link => ("msg-link", ic::LINK),
            Icon::Power => ("msg-power", IC_POWER),
        }
    }
}

/// A button's look: the default one (Enter) in the accent, or in red where it deletes; the
/// others plain words that are lit on hover.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    Ghost,
    Primary,
    Danger,
}

/// The box's window: a plain one, or a question that stays above the app's windows.
#[derive(Clone, Copy)]
pub(super) enum Ask {
    Plain,
    Question(Nth),
}

/// The titles of the windows whose title bar a box merged (macOS): given back when the same
/// window is drawn classic again (the interface changed while it was open).
static MERGED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// The classic window `title` (its English title, numbered as `nth`): its title bar back, once,
/// where a Calm box had merged it.
pub(super) fn leave(title: &str, nth: Nth) {
    let os = crate::i18n::os_text(&nth.title(title)).to_string();
    let was = {
        let mut merged = MERGED.lock().unwrap();
        let at = merged.iter().position(|t| *t == os);
        at.map(|i| merged.remove(i)).is_some()
    };
    if was {
        let mut on = true;
        crate::calm_sheet::unmerge(&os, &mut on);
        #[cfg(target_os = "macos")]
        crate::unix::macos_window_buttons_of(&os, true);
    }
}

/// The box's page under its header: the message, its boxes and choices from the top down, then
/// the buttons.
pub(super) struct Body<'a> {
    pub ui: &'a mut Ui,
    pub p: Pal,
    /// The text column: its left and right.
    pub x: f32,
    pub right: f32,
    /// Where the next part goes.
    pub y: f32,
    full: Rect,
    key: Id,
}

impl Body<'_> {
    /// Room between two parts.
    pub fn gap(&mut self, h: f32) {
        self.y += h;
    }

    /// The message: regular, in the second ink, wrapped to the column.
    pub fn text(&mut self, s: &str) -> Rect {
        let ink = self.p.ink2;
        self.text_in(s, ink)
    }

    /// A paragraph in `ink` (a warning in red, a note in the third ink); its rect.
    pub fn text_in(&mut self, s: &str, ink: Color32) -> Rect {
        let painter = self.ui.painter();
        // The classic boxes' English is hard-wrapped for their width: flowed again here.
        let s = winui::reflow(s);
        let mut job = egui::text::LayoutJob::default();
        let mut fmt = egui::TextFormat::simple(font(TEXT_SIZE), ink);
        fmt.line_height = Some(LINE_H);
        job.append(&s, 0.0, fmt);
        job.wrap.max_width = (self.right - self.x).max(4.0);
        let g = painter.layout_job(job);
        let rc = Rect::from_min_size(pos2(self.x, self.y), g.size());
        painter.galley(rc.min, g, ink);
        self.y = rc.bottom();
        rc
    }

    /// A path or an address on its own line in a soft box, cut with "…" (whole on hover);
    /// `file` puts that file's icon before it. Its rect.
    pub fn path(&mut self, s: &str, file: Option<&str>, n: usize) -> Rect {
        let p = self.p;
        let rc = Rect::from_min_max(pos2(self.x, self.y), pos2(self.right, self.y + 32.0));
        let painter = self.ui.painter().clone();
        painter.rect_filled(rc, CornerRadius::same(9), p.line);
        let mut tx = rc.left() + 11.0;
        if let Some(name) = file {
            paint_file_icon(
                self.ui,
                &painter,
                Rect::from_center_size(pos2(tx + 7.0, rc.center().y), vec2(14.0, 17.0)),
                name,
            );
            tx += 22.0;
        }
        let g =
            crate::app::calm::line_galley(&painter, &[(s, 12.5, p.ink)], rc.right() - 11.0 - tx);
        let cut = g.elided;
        let at = pos2(tx, (rc.center().y - g.size().y / 2.0).round());
        painter.galley(at, g, p.ink);
        let resp = self
            .ui
            .interact(rc, self.key.with(("path", n)), Sense::hover());
        if cut && resp.hovered() {
            tip(self.ui, &p, rc, s);
        }
        self.y = rc.bottom();
        rc
    }

    /// A Calm check box and its caption (wrapped); the caption is clickable too.
    pub fn check(&mut self, on: &mut bool, label: &str, n: usize) -> egui::Response {
        let (resp, rc) = self.choice_row(
            label,
            self.key.with(("check", n)),
            egui::Role::CheckBox,
            *on,
        );
        if resp.clicked() {
            *on = !*on;
        }
        let tick = if *on { Tick::On } else { Tick::Off };
        paint_box(
            self.ui,
            &self.p,
            rc,
            tick,
            true,
            resp.hovered(),
            resp.has_focus(),
        );
        resp
    }

    /// One of a group of choices (a round box), chosen or not; the caption (wrapped) is
    /// clickable too.
    pub fn radio(&mut self, on: bool, label: &str, n: usize) -> egui::Response {
        let p = self.p;
        let (resp, dot) = self.choice_row(
            label,
            self.key.with(("radio", n)),
            egui::Role::RadioButton,
            on,
        );
        let painter = self.ui.painter();
        let c = dot.center();
        if on {
            painter.circle_filled(c, 8.0, p.accent);
            painter.circle_filled(c, 3.2, Color32::WHITE);
        } else {
            let edge = if resp.hovered() { p.ink3 } else { p.line2 };
            painter.circle_stroke(c, 7.25, Stroke::new(1.5, edge));
        }
        if resp.has_focus() {
            painter.circle_stroke(c, 10.5, Stroke::new(2.0, alpha(p.accent, 0.6)));
        }
        resp
    }

    /// A box's row: its caption wrapped after the box, the whole row clickable. The response
    /// and where the 16-point box goes.
    fn choice_row(
        &mut self,
        label: &str,
        id: Id,
        role: egui::Role,
        on: bool,
    ) -> (egui::Response, Rect) {
        let p = self.p;
        let painter = self.ui.painter().clone();
        let mut job = egui::text::LayoutJob::default();
        let mut fmt = egui::TextFormat::simple(font(13.0), p.ink);
        fmt.line_height = Some(LINE_H);
        job.append(label, 0.0, fmt);
        job.wrap.max_width = (self.right - self.x - 25.0).max(4.0);
        let g = painter.layout_job(job);
        let top = self.y + 2.0;
        let rc = Rect::from_min_size(pos2(self.x, top + (LINE_H - 16.0) / 2.0), vec2(16.0, 16.0));
        let whole = Rect::from_min_size(
            pos2(self.x - 3.0, top - 1.0),
            vec2(28.0 + g.size().x, g.size().y.max(LINE_H) + 2.0),
        );
        let resp = self.ui.interact(whole, id, Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(role, true, on, label));
        let h = g.size().y.max(LINE_H);
        painter.galley(pos2(self.x + 25.0, top), g, p.ink);
        self.y = top + h + 3.0;
        (resp, rc)
    }

    /// The buttons at the bottom right, left to right as given (each label in the interface
    /// language); whether each was pressed. The window is sized to what is above them.
    pub fn buttons(&mut self, items: &[(&str, Look)]) -> Vec<bool> {
        let need = (self.y - self.full.top() + ABOVE_BTNS + BTN_H + BELOW_BTNS).ceil();
        let ctx = self.ui.ctx().clone();
        if ctx.data(|d| d.get_temp::<f32>(self.key)) != Some(need) {
            ctx.data_mut(|d| d.insert_temp(self.key, need));
            ctx.request_repaint();
        }
        let painter = self.ui.painter().clone();
        let widths: Vec<f32> = items
            .iter()
            .map(|(label, _)| (medium_w(&painter, label, 13.0) + 32.0).max(84.0).ceil())
            .collect();
        let total = widths.iter().sum::<f32>() + 8.0 * (items.len().saturating_sub(1)) as f32;
        let top = self.full.bottom() - BELOW_BTNS - BTN_H;
        let mut x = self.full.right() - PAD - total;
        let mut out = Vec::new();
        for (i, ((label, look), w)) in items.iter().zip(&widths).enumerate() {
            let rc = Rect::from_min_size(pos2(x, top), vec2(*w, BTN_H));
            let mut p = self.p;
            if *look == Look::Danger {
                // The light palette's red in both modes: white words stay readable on it.
                p.accent = crate::app::calm::hex(0xd93036);
            }
            let kind = if *look == Look::Ghost {
                sheet::Kind::Ghost
            } else {
                sheet::Kind::Primary
            };
            let resp = foot_button(
                self.ui,
                &p,
                rc,
                self.key.with(("button", i)),
                label,
                kind,
                true,
                None,
            );
            out.push(resp.clicked());
            x += w + 8.0;
        }
        out
    }
}

/// A box in the Calm design: window `id` titled `title` (English, as the classic window's),
/// `heading` at its top beside `icon` (the title in the interface language when `None`), and
/// `body`'s parts under it. As tall as its parts.
#[allow(clippy::too_many_arguments)]
pub(super) fn show<T>(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    heading: Option<&str>,
    ask: Ask,
    icon: Icon,
    width: f32,
    mut body: impl FnMut(&mut Body) -> Outcome<T>,
) -> Outcome<T> {
    let (kind, nth) = match ask {
        Ask::Plain => (super::Kind::Plain, Nth::FIRST),
        Ask::Question(nth) => (super::Kind::Question, nth),
    };
    let key = Id::unique(("calm-msg-h", nth.id(id)));
    let h = ctx.data(|d| d.get_temp::<f32>(key)).unwrap_or(170.0);
    let size = [width, h];
    let p = pal();
    let os_title = crate::i18n::os_text(&nth.title(title)).to_string();
    let heading = heading.map_or_else(|| nth.title(title), str::to_owned);
    dialog_window(ctx, id, title, size, false, p.bg, kind, nth, |ui, o| {
        let s = Sheet::of(ui, &os_title, o, size);
        // The sheet draws its own × where the title bar is merged into it.
        if s.merged {
            #[cfg(target_os = "macos")]
            crate::unix::macos_window_buttons_of(&os_title, false);
            let mut merged = MERGED.lock().unwrap();
            if !merged.contains(&os_title) {
                merged.push(os_title.clone());
            }
        }
        let full = s.full;
        let painter = ui.painter().clone();
        let close_rc = Rect::from_center_size(
            pos2(full.right() - PAD - 9.0, full.top() + HEAD_CY),
            vec2(26.0, 26.0),
        );
        if s.merged {
            // Its empty part moves the window, as the title bar it stands in for.
            let band = Rect::from_min_size(full.min, vec2(full.width(), BODY_TOP - 6.0));
            let drag = ui.interact(band, key.with("drag"), Sense::drag());
            if drag.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        }
        // ---- the header: the icon in its tile, the title -------------------------------
        let tile = Rect::from_center_size(
            pos2(full.left() + PAD + TILE / 2.0, full.top() + HEAD_CY),
            vec2(TILE, TILE),
        );
        let (danger, tint) = match icon {
            Icon::Delete | Icon::Warn | Icon::Power => (true, p.bad),
            _ => (false, p.accent_text),
        };
        let fill = if danger {
            alpha(p.bad, if p.dark { 0.18 } else { 0.11 })
        } else {
            p.soft2
        };
        painter.rect_filled(tile, CornerRadius::same(9), fill);
        let (name, svg) = icon.svg();
        paint_icon(
            ui,
            &painter,
            name,
            svg,
            tint,
            Rect::from_center_size(tile.center(), vec2(17.0, 17.0)),
            1.8,
        );
        let tx = full.left() + TEXT_X;
        let tw = if s.merged {
            close_rc.left() - 10.0 - tx
        } else {
            full.right() - PAD - tx
        };
        heading_text(&painter, tx, full.top() + HEAD_CY, &heading, p.ink, tw);
        let close = s.merged && sheet::close_x(ui, &p, close_rc, key.with("close"));
        // ---- the message and the buttons ----------------------------------------------
        let mut b = Body {
            ui,
            p,
            x: tx,
            right: full.right() - PAD,
            y: full.top() + BODY_TOP,
            full,
            key,
        };
        let out = body(&mut b);
        if close { Outcome::Closed } else { out }
    })
}

/// The heading: semibold 15, letters a little closer, cut with "…".
fn heading_text(painter: &egui::Painter, x: f32, cy: f32, text: &str, ink: Color32, max_w: f32) {
    let mut job = egui::text::LayoutJob::default();
    let mut fmt = egui::TextFormat::simple(bold(15.0), ink);
    fmt.extra_letter_spacing = -0.15;
    job.append(text, 0.0, fmt);
    job.wrap = egui::text::TextWrapping {
        max_width: max_w.max(4.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let g = painter.layout_job(job);
    painter.galley(pos2(x, (cy - g.size().y / 2.0).round()), g, ink);
}

fn t(s: &str) -> &str {
    crate::i18n::t(s)
}

// ---- the boxes ----------------------------------------------------------------------------

/// A notice with OK ([`super::message`]).
pub(super) fn message(ctx: &egui::Context, id: &str, title: &str, text: &str) -> Outcome<()> {
    show(ctx, id, title, None, Ask::Plain, Icon::Info, W, |b| {
        b.text(text);
        let ok = b.buttons(&[(t("OK"), Look::Primary)])[0];
        let keys =
            b.ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape));
        if ok || keys {
            Outcome::Closed
        } else {
            Outcome::Open
        }
    })
}

impl LimitNotice {
    pub(super) fn calm(&mut self, ctx: &egui::Context) -> Outcome<()> {
        show(
            ctx,
            "limit-notice",
            "Download limits",
            None,
            Ask::Plain,
            Icon::Clock,
            W,
            |b| {
                b.text(&self.lines[0]);
                b.gap(4.0);
                b.text(&self.lines[1]);
                let ok = b.buttons(&[(t("OK"), Look::Primary)])[0];
                let keys = b
                    .ui
                    .input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape));
                if ok || keys {
                    Outcome::Closed
                } else {
                    Outcome::Open
                }
            },
        )
    }
}

impl TurnOffCountdown {
    pub(super) fn calm(&mut self, ctx: &egui::Context, line: &str, left_zero: bool) -> Outcome<()> {
        show(
            ctx,
            "turn-off",
            "Mister Download Manager",
            Some(t("The download queue is done.")),
            Ask::Question(Nth::FIRST),
            Icon::Power,
            W,
            |b| {
                b.text(line);
                // Enter: Cancel, the default button.
                let pressed = b.buttons(&[
                    (t("Turn off now"), Look::Ghost),
                    (t("Cancel"), Look::Primary),
                ]);
                if pressed[1] || winui::escape_pressed(b.ui) || winui::enter_pressed(b.ui) {
                    Outcome::Closed
                } else if pressed[0] || left_zero {
                    Outcome::Done(())
                } else {
                    Outcome::Open
                }
            },
        )
    }
}

impl ConfirmDelete {
    pub(super) fn calm(&mut self, ctx: &egui::Context) -> Outcome<(bool, bool)> {
        let asked = self.asked();
        let files = self.files_label();
        show(
            ctx,
            "confirm-delete",
            "Confirm deletion of downloads",
            None,
            Ask::Question(Nth::FIRST),
            Icon::Delete,
            W,
            |b| {
                b.text(&asked);
                b.gap(12.0);
                b.check(&mut self.files, &files, 0);
                // Ticked, the finished downloads' files go too: said, so none is lost by
                // surprise (#1563); under the box, beside its caption.
                if let Some(warn) = self.finished_line() {
                    let x = b.x;
                    b.x += 25.0;
                    let bad = b.p.bad;
                    b.text_in(&warn, bad);
                    b.x = x;
                    b.gap(4.0);
                }
                b.check(&mut self.dont_show, t("Don't show this dialog again"), 1);
                let pressed = b.buttons(&[(t("No"), Look::Ghost), (t("Yes"), Look::Danger)]);
                if pressed[0] || winui::escape_pressed(b.ui) {
                    Outcome::Closed
                } else if pressed[1] || winui::enter_pressed(b.ui) {
                    Outcome::Done((self.files, self.dont_show))
                } else {
                    Outcome::Open
                }
            },
        )
    }
}

/// A question with Yes / No from a worker ([`super::show_confirmation`]): No is the default.
pub(super) fn confirmation(ctx: &egui::Context, title: &str, text: &str) -> Outcome<bool> {
    show(
        ctx,
        "torrent-file-permission",
        title,
        None,
        Ask::Question(Nth::FIRST),
        Icon::Ask,
        480.0,
        |b| {
            b.text(text);
            let pressed = b.buttons(&[(t("Yes"), Look::Ghost), (t("No"), Look::Primary)]);
            if pressed[0] {
                Outcome::Done(true)
            } else if pressed[1] || winui::escape_pressed(b.ui) || winui::enter_pressed(b.ui) {
                Outcome::Done(false)
            } else {
                Outcome::Open
            }
        },
    )
}

impl Duplicate {
    pub(super) fn calm(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        title: &str,
        said: &str,
        answers: usize,
    ) -> Outcome<usize> {
        let name = if self.file {
            crate::i18n::ltr(&self.name)
        } else {
            crate::i18n::isolate(&self.name)
        };
        let icon = if self.file { Icon::Warn } else { Icon::Link };
        show(
            ctx,
            id,
            title,
            None,
            Ask::Question(self.nth),
            icon,
            480.0,
            |b| {
                b.text(t(said));
                b.gap(8.0);
                let file = self.file.then_some(self.name.as_str());
                b.path(&name, file, 0);
                b.gap(12.0);
                let mut group = Vec::new();
                for (k, label) in crate::options::DUPLICATE
                    .iter()
                    .enumerate()
                    .skip(1)
                    .take(answers)
                {
                    let resp = b.radio(self.choice == k, t(label), k);
                    if resp.clicked() {
                        self.choice = k;
                    }
                    group.push(resp);
                }
                if let Some(j) = winui::radio_keys(b.ui, &group) {
                    self.choice = j + 1;
                }
                let pressed = b.buttons(&[(t("Cancel"), Look::Ghost), (t("OK"), Look::Primary)]);
                if pressed[0] || winui::escape_pressed(b.ui) {
                    Outcome::Closed
                } else if pressed[1] || winui::enter_pressed(b.ui) {
                    Outcome::Done(self.choice)
                } else {
                    Outcome::Open
                }
            },
        )
    }
}

impl Confirm {
    pub(super) fn calm(&mut self, ctx: &egui::Context, key: &str) -> Outcome<()> {
        // A question that deletes (a queue) says so in red.
        let deletes = self.title.starts_with("Delete");
        let (icon, yes) = if deletes {
            (Icon::Delete, Look::Danger)
        } else {
            (Icon::Ask, Look::Primary)
        };
        let text = self.text.clone();
        show(
            ctx,
            key,
            self.title,
            None,
            Ask::Question(Nth::FIRST),
            icon,
            W,
            |b| {
                b.text(&text);
                let pressed = b.buttons(&[(t("No"), Look::Ghost), (t("Yes"), yes)]);
                if pressed[0] || winui::escape_pressed(b.ui) {
                    Outcome::Closed
                } else if pressed[1] || winui::enter_pressed(b.ui) {
                    Outcome::Done(())
                } else {
                    Outcome::Open
                }
            },
        )
    }
}

impl DeleteCategory {
    pub(super) fn calm(&mut self, ctx: &egui::Context, text: &str) -> Outcome<bool> {
        show(
            ctx,
            "delete-category",
            "Delete category",
            None,
            Ask::Question(Nth::FIRST),
            Icon::Delete,
            480.0,
            |b| {
                b.text(text);
                b.gap(12.0);
                let to_general = t("Move its downloads to General");
                let off_list =
                    t("Remove its downloads from the list (running ones move to General)");
                let keep = b.radio(!self.remove, to_general, 0);
                if keep.clicked() {
                    self.remove = false;
                }
                let remove = b.radio(self.remove, off_list, 1);
                if remove.clicked() {
                    self.remove = true;
                }
                if let Some(i) = winui::radio_keys(b.ui, &[keep, remove]) {
                    self.remove = i == 1;
                }
                let pressed = b.buttons(&[(t("Cancel"), Look::Ghost), (t("Delete"), Look::Danger)]);
                if pressed[0] || winui::escape_pressed(b.ui) {
                    Outcome::Closed
                } else if pressed[1] || winui::enter_pressed(b.ui) {
                    Outcome::Done(self.remove)
                } else {
                    Outcome::Open
                }
            },
        )
    }
}

impl CreateFolder {
    pub(super) fn calm(&mut self, ctx: &egui::Context) -> Outcome<()> {
        let folder = self.folder.display().to_string();
        show(
            ctx,
            "create-folder",
            "Create folder",
            None,
            Ask::Question(self.nth),
            Icon::Folder,
            W,
            |b| {
                b.text(t("This folder does not exist:"));
                b.gap(8.0);
                b.path(&folder, None, 0);
                b.gap(10.0);
                b.text(t("Do you want to create it?"));
                if let Some(e) = &self.error {
                    b.gap(6.0);
                    let bad = b.p.bad;
                    b.text_in(e, bad);
                }
                let pressed = b.buttons(&[(t("No"), Look::Ghost), (t("Yes"), Look::Primary)]);
                self.answered(b.ui, pressed[1], pressed[0])
            },
        )
    }
}

impl ExistingFiles {
    pub(super) fn calm(&mut self, ctx: &egui::Context, more: Option<&str>) -> Outcome<()> {
        let first = crate::i18n::ltr(&self.first);
        let name = Path::new(&self.first)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        show(
            ctx,
            "existing-files",
            "Files already there",
            None,
            Ask::Question(Nth::FIRST),
            Icon::Warn,
            480.0,
            |b| {
                b.text(t("Some of the torrent's files are already in this folder:"));
                b.gap(8.0);
                b.path(&first, Some(&name), 0);
                if let Some(more) = more {
                    b.gap(4.0);
                    let ink = b.p.ink3;
                    b.text_in(more, ink);
                }
                b.gap(10.0);
                b.text(t(
                    "Use them for this torrent? What matches it is kept, the rest replaced.",
                ));
                let ink = b.p.ink3;
                b.text_in(t("No goes back, to choose another folder."), ink);
                // No is the default: a file the user didn't mean to give up stays as it is.
                let pressed = b.buttons(&[(t("Yes"), Look::Ghost), (t("No"), Look::Primary)]);
                if pressed[0] {
                    Outcome::Done(())
                } else if pressed[1] || winui::escape_pressed(b.ui) || winui::enter_pressed(b.ui) {
                    Outcome::Closed
                } else {
                    Outcome::Open
                }
            },
        )
    }
}

/// The refused certificate's question ([`super::cert_warning`]): Cancel is the default.
pub(super) fn cert_warning(
    ctx: &egui::Context,
    site_line: &str,
    reason: &str,
    fp: &str,
    fp_line: &str,
    nth: Option<Nth>,
) -> Outcome<super::CertChoice> {
    use super::CertChoice;
    show(
        ctx,
        "cert-warning",
        "Security Alert",
        None,
        Ask::Question(nth.unwrap_or(Nth::FIRST)),
        Icon::Lock,
        480.0,
        |b| {
            b.text(site_line);
            b.gap(6.0);
            b.text(reason);
            b.gap(10.0);
            let ink = b.p.ink3;
            let rc = b.text_in(fp_line, ink);
            winui::copyable(b.ui, rc, b.key.with("fp"), fp, true);
            b.gap(10.0);
            b.text(t("Continue anyway?"));
            let pressed = b.buttons(&[
                (t("Continue once"), Look::Ghost),
                (t("Always for this site"), Look::Ghost),
                (t("Cancel"), Look::Primary),
            ]);
            if pressed[2] || winui::escape_pressed(b.ui) {
                Outcome::Done(CertChoice::Cancel)
            } else if pressed[0] {
                Outcome::Done(CertChoice::Once)
            } else if pressed[1] {
                Outcome::Done(CertChoice::Always)
            } else {
                Outcome::Open
            }
        },
    )
}
