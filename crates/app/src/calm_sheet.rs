//! The Calm look for a dialog window (View → Interface → Calm), the prototype's "sheet": a header
//! with the file's tile, its title and a summary line; rows with Calm check boxes; small
//! segmented filters; switches; soft fields; ghost and primary buttons. Link grabber and Add
//! torrent draw their Calm layout with these; the window stays the system's own (on macOS its
//! title bar merged into the page, as Calm's Options).

use egui::{
    Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

use crate::app::calm::{
    Pal, alpha, bold, font, ic, line_galley, paint_file_icon, paint_icon, text_width,
};
use crate::winui;

/// The header's height.
pub(crate) const HEAD_H: f32 = 60.0;
/// The sides' margin (`.sheet-b`'s 20 px).
pub(crate) const PAD: f32 = 20.0;
/// A footer's height (`.sheet-f`: 14 px above the buttons, 20 below).
pub(crate) const FOOT_H: f32 = 62.0;
/// A button's height (`.sheet .btn`).
pub(crate) const BTN_H: f32 = 28.0;

pub(crate) const CHEVRON: &str = r#"<path d="m9 6 6 6-6 6"/>"#;
pub(crate) const CHEVRON_DOWN: &str = r#"<path d="m6 9 6 6 6-6"/>"#;
const DASH: &str = r#"<path d="M7 12h10"/>"#;

/// The window's page: its rect (the whole window when macOS merged the title bar into it, the
/// client area under the system's title bar elsewhere) and whether the title bar is merged.
/// `title` is the window's title as the system has it; `merged_before` keeps whether it was
/// merged, so a window drawn classic again (the interface changed while it was open) gets its
/// title bar back.
pub(crate) fn page(ui: &Ui, title: &str, o: Pos2, client: [f32; 2]) -> (Rect, bool) {
    #[cfg(target_os = "macos")]
    let merged = crate::unix::macos_unified_titlebar_of(title, true);
    #[cfg(not(target_os = "macos"))]
    let merged = {
        let _ = title;
        false
    };
    let full = if merged {
        ui.ctx().content_rect()
    } else {
        Rect::from_min_size(o, vec2(client[0], client[1]))
    };
    (full, merged)
}

/// The classic layout again in a window the Calm one merged (the interface changed while it was
/// open): its title bar back, once.
pub(crate) fn unmerge(title: &str, merged: &mut bool) {
    if std::mem::take(merged) {
        #[cfg(target_os = "macos")]
        crate::unix::macos_unified_titlebar_of(title, false);
        #[cfg(not(target_os = "macos"))]
        let _ = title;
    }
}

/// What the header's tile shows.
pub(crate) enum Tile<'a> {
    /// An outline icon (its name, its path data) on a soft accent square (`.tile` in
    /// `--soft2` with `--accent-text`).
    Icon(&'static str, &'static str),
    /// A file's paper icon.
    File(&'a str),
}

/// The header (`.sheet-h`): the tile, the title and the summary under it. Dragging it moves the
/// window when its title bar is merged (the window buttons are then at its left).
#[allow(clippy::too_many_arguments)]
pub(crate) fn header(
    ui: &mut Ui,
    p: &Pal,
    full: Rect,
    merged: bool,
    tile: Tile,
    title: &str,
    meta: &[(&str, Color32)],
    id: &str,
) {
    let painter = ui.painter().clone();
    let band = Rect::from_min_size(full.min, vec2(full.width(), HEAD_H));
    if merged {
        let resp = ui.interact(band, Id::unique(("calm-sheet-drag", id)), Sense::drag());
        if resp.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
    }
    // Under the window buttons (they sit in the first 52 points' middle) the row starts after them.
    let cy = full.top() + if merged { 27.0 } else { 32.0 };
    let x0 = full.left() + if merged { 86.0 } else { PAD };
    let t = Rect::from_center_size(pos2(x0 + 17.0, cy), vec2(34.0, 34.0));
    match tile {
        Tile::Icon(name, body) => {
            painter.rect_filled(t, CornerRadius::same(10), p.soft2);
            paint_icon(
                ui,
                &painter,
                name,
                body,
                p.accent_text,
                Rect::from_center_size(t.center(), vec2(17.0, 17.0)),
                1.8,
            );
        }
        Tile::File(name) => paint_file_icon(
            ui,
            &painter,
            Rect::from_center_size(t.center(), vec2(24.0, 29.0)),
            name,
        ),
    }
    let tx = t.right() + 12.0;
    let w = full.right() - PAD - tx;
    let g = painter.layout_job(title_job(title, w, p.ink));
    painter.galley(pos2(tx, (cy - 9.0 - g.size().y / 2.0).round()), g, p.ink);
    let parts: Vec<(&str, f32, Color32)> = meta.iter().map(|(s, c)| (*s, 12.5, *c)).collect();
    let g = line_galley(&painter, &parts, w);
    painter.galley(pos2(tx, (cy + 9.0 - g.size().y / 2.0).round()), g, p.ink2);
}

fn title_job(title: &str, w: f32, ink: Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let mut f = egui::TextFormat::simple(bold(14.0), ink);
    f.extra_letter_spacing = -0.14;
    job.append(title, 0.0, f);
    job.wrap = egui::text::TextWrapping {
        max_width: w.max(4.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    job
}

/// One line of text at `x`, its middle at `cy`, cut with "…" past `max_w`; the whole of it in a
/// label under it while the pointer is over a cut one. Returns its width.
#[allow(clippy::too_many_arguments)]
pub(crate) fn line(
    ui: &Ui,
    p: &Pal,
    x: f32,
    cy: f32,
    text: &str,
    size: f32,
    ink: Color32,
    max_w: f32,
) -> f32 {
    let painter = ui.painter();
    let g = line_galley(painter, &[(text, size, ink)], max_w);
    let r = Rect::from_min_size(pos2(x, (cy - g.size().y / 2.0).round()), g.size());
    let cut = g.elided;
    let w = g.size().x;
    painter.galley(r.min, g, ink);
    if cut && ui.rect_contains_pointer(r) {
        crate::app::calm::tip(ui, p, r, text);
    }
    w
}

/// Text right-aligned at `right`, its middle at `cy`.
pub(crate) fn text_right(
    painter: &egui::Painter,
    right: f32,
    cy: f32,
    text: &str,
    size: f32,
    ink: Color32,
) {
    painter.text(pos2(right, cy), Align2::RIGHT_CENTER, text, font(size), ink);
}

/// A check box's state: all, some (a package or folder partly ticked) or none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tick {
    On,
    Some,
    Off,
}

/// A Calm check box (`.box`) in the 16-point square `rc`: a click on it is its response's.
pub(crate) fn check_box(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    tick: Tick,
    enabled: bool,
    id: Id,
    label: &str,
) -> egui::Response {
    let resp = ui.interact(
        rc.expand(3.0),
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, tick == Tick::On, label)
    });
    paint_box(ui, p, rc, tick, enabled, resp.hovered(), resp.has_focus());
    resp
}

/// The box's look alone.
pub(crate) fn paint_box(
    ui: &Ui,
    p: &Pal,
    rc: Rect,
    tick: Tick,
    enabled: bool,
    hot: bool,
    focus: bool,
) {
    let painter = ui.painter();
    let a = if enabled { 1.0 } else { 0.45 };
    match tick {
        Tick::Off => {
            let edge = if hot && enabled { p.ink3 } else { p.line2 };
            painter.rect(
                rc,
                CornerRadius::same(5),
                alpha(p.bg, 0.0),
                Stroke::new(1.5, edge.gamma_multiply(if enabled { 1.0 } else { 0.6 })),
                StrokeKind::Inside,
            );
        }
        Tick::On | Tick::Some => {
            painter.rect_filled(rc, CornerRadius::same(5), p.accent.gamma_multiply(a));
            let (name, body) = if tick == Tick::On {
                ("check", ic::CHECK)
            } else {
                ("dash", DASH)
            };
            paint_icon(
                ui,
                painter,
                name,
                body,
                Color32::WHITE,
                Rect::from_center_size(rc.center(), vec2(11.5, 11.5)),
                2.8,
            );
        }
    }
    if focus {
        painter.rect_stroke(
            rc.expand(2.5),
            CornerRadius::same(7),
            Stroke::new(2.0, alpha(p.accent, 0.6)),
            StrokeKind::Outside,
        );
    }
}

/// A check box and its caption at `at` (the box's top left), the caption clickable too; cut
/// before `right`. Returns whether it was flipped.
#[allow(clippy::too_many_arguments)]
pub(crate) fn check_row(
    ui: &mut Ui,
    p: &Pal,
    at: Pos2,
    on: &mut bool,
    label: &str,
    enabled: bool,
    right: f32,
    id: Id,
) -> egui::Response {
    let painter = ui.painter().clone();
    let ink = if enabled { p.ink } else { p.ink3 };
    let g = line_galley(&painter, &[(label, 13.0, ink)], right - at.x - 26.0);
    let whole = Rect::from_min_size(at - vec2(3.0, 3.0), vec2(26.0 + g.size().x, 22.0));
    let resp = ui.interact(
        whole,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, *on, label));
    if enabled && resp.clicked() {
        *on = !*on;
    }
    let rc = Rect::from_min_size(at, vec2(16.0, 16.0));
    let tick = if *on { Tick::On } else { Tick::Off };
    paint_box(ui, p, rc, tick, enabled, resp.hovered(), resp.has_focus());
    painter.galley(
        pos2(at.x + 25.0, (rc.center().y - g.size().y / 2.0).round()),
        g,
        ink,
    );
    resp
}

/// A button's kind (`.btn`, `.btn.primary`, `.btn.ghost`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Btn {
    Primary,
    Normal,
    Ghost,
}

/// The width a button needs for `label`.
pub(crate) fn button_w(ui: &Ui, label: &str) -> f32 {
    (text_width(ui.painter(), label, 13.0) + 28.0).ceil()
}

pub(crate) fn button(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    label: &str,
    kind: Btn,
    enabled: bool,
    id: Id,
) -> egui::Response {
    let resp = ui.interact(
        rc,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let painter = ui.painter();
    let hot = enabled && resp.hovered();
    let down = enabled && resp.is_pointer_button_down_on();
    let rc = if down { rc.shrink(0.5) } else { rc };
    let a = if enabled { 1.0 } else { 0.5 };
    let (fill, edge, ink) = match kind {
        Btn::Primary => (
            if hot {
                mix(p.accent, Color32::BLACK, 0.12)
            } else {
                p.accent
            },
            Color32::TRANSPARENT,
            Color32::WHITE,
        ),
        Btn::Normal => (
            if hot { p.line } else { Color32::TRANSPARENT },
            p.line2,
            p.ink,
        ),
        Btn::Ghost => (
            if hot { p.line } else { Color32::TRANSPARENT },
            Color32::TRANSPARENT,
            p.ink2,
        ),
    };
    painter.rect(
        rc,
        CornerRadius::same(8),
        fill.gamma_multiply(a),
        Stroke::new(1.0, edge.gamma_multiply(a)),
        StrokeKind::Inside,
    );
    let ink = ink.gamma_multiply(a);
    let g = line_galley(painter, &[(label, 13.0, ink)], rc.width() - 12.0);
    painter.galley((rc.center() - g.size() / 2.0).round(), g, ink);
    if resp.has_focus() {
        painter.rect_stroke(
            rc.expand(2.0),
            CornerRadius::same(10),
            Stroke::new(2.0, alpha(p.accent, 0.6)),
            StrokeKind::Outside,
        );
    }
    resp
}

/// A square button with an outline icon, its tip under it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn icon_button(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    name: &str,
    body: &str,
    tip: &str,
    enabled: bool,
    id: Id,
) -> egui::Response {
    let resp = ui.interact(
        rc,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
    let painter = ui.painter();
    if enabled && resp.hovered() {
        painter.rect_filled(rc, CornerRadius::same(8), p.line);
        crate::app::calm::tip(ui, p, rc, tip);
    }
    let ink = if enabled {
        p.ink2
    } else {
        p.ink3.gamma_multiply(0.6)
    };
    paint_icon(
        ui,
        painter,
        name,
        body,
        ink,
        Rect::from_center_size(rc.center(), vec2(16.0, 16.0)),
        1.8,
    );
    if resp.has_focus() {
        painter.rect_stroke(
            rc.expand(2.0),
            CornerRadius::same(10),
            Stroke::new(2.0, alpha(p.accent, 0.6)),
            StrokeKind::Outside,
        );
    }
    resp
}

/// A segmented control's width (`.segc`).
pub(crate) fn seg_w(ui: &Ui, items: &[String]) -> f32 {
    items
        .iter()
        .map(|s| text_width(ui.painter(), s, 12.5) + 22.0)
        .sum::<f32>()
        + 2.0 * items.len().saturating_sub(1) as f32
        + 4.0
}

/// A segmented control (`.segc`): the one at `at` pressed; the one clicked, when another.
pub(crate) fn seg(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    items: &[String],
    at: usize,
    id: Id,
) -> Option<usize> {
    let painter = ui.painter().clone();
    painter.rect_filled(rc, CornerRadius::same(8), p.line);
    let mut x = rc.left() + 2.0;
    let mut out = None;
    for (i, s) in items.iter().enumerate() {
        let w = text_width(&painter, s, 12.5) + 22.0;
        let r = Rect::from_min_size(pos2(x, rc.top() + 2.0), vec2(w, rc.height() - 4.0));
        let resp = ui.interact(r, id.with(i), Sense::click());
        let on = i == at;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, s));
        if on {
            painter.rect_filled(
                r.translate(vec2(0.0, 1.0)),
                CornerRadius::same(6),
                alpha(Color32::BLACK, 0.12),
            );
            painter.rect_filled(
                r,
                CornerRadius::same(6),
                if p.dark {
                    mix(p.bg, Color32::WHITE, 0.10)
                } else {
                    p.bg
                },
            );
        } else if resp.hovered() {
            painter.rect_filled(r, CornerRadius::same(6), p.line);
        }
        if resp.has_focus() {
            painter.rect_stroke(
                r.expand(1.0),
                CornerRadius::same(7),
                Stroke::new(2.0, alpha(p.accent, 0.6)),
                StrokeKind::Outside,
            );
        }
        painter.text(
            r.center(),
            Align2::CENTER_CENTER,
            s,
            font(12.5),
            if on { p.ink } else { p.ink2 },
        );
        if resp.clicked() && !on {
            out = Some(i);
        }
        x += w + 2.0;
    }
    out
}

/// A switch (`.sw`, 38 × 22): whether it was flipped.
pub(crate) fn switch(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    v: &mut bool,
    enabled: bool,
    id: Id,
    label: &str,
) -> bool {
    let resp = ui.interact(
        rc,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, *v, label));
    let mut flipped = false;
    if enabled && resp.clicked() {
        *v = !*v;
        flipped = true;
    }
    let t = ui.ctx().animate_bool_with_time(id.with("anim"), *v, 0.2);
    let a = if enabled { 1.0 } else { 0.45 };
    let painter = ui.painter();
    painter.rect_filled(
        rc,
        CornerRadius::same((rc.height() / 2.0) as u8),
        mix(p.line2, p.accent, t).gamma_multiply(a),
    );
    let r = rc.height() / 2.0 - 3.0;
    let knob = pos2(
        rc.left() + 3.0 + r + (rc.width() - 6.0 - 2.0 * r) * t,
        rc.center().y,
    );
    painter.circle_filled(
        knob + vec2(0.0, 1.0),
        r + 0.5,
        alpha(Color32::BLACK, 0.2 * a),
    );
    painter.circle_filled(
        knob,
        r,
        Color32::WHITE.gamma_multiply(if enabled { 1.0 } else { 0.8 }),
    );
    if resp.has_focus() {
        painter.rect_stroke(
            rc.expand(2.0),
            CornerRadius::same((rc.height() / 2.0 + 2.0) as u8),
            Stroke::new(2.0, alpha(p.accent, 0.6)),
            StrokeKind::Outside,
        );
    }
    flipped
}

/// A soft field (`.field`): `hint` in it while it is empty and hasn't the keys; red-edged when
/// `bad`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn input(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    v: &mut String,
    enabled: bool,
    masked: bool,
    bad: bool,
    hint: Option<&str>,
    id: Id,
    label: &str,
) -> egui::Response {
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    let painter = ui.painter().clone();
    if focused {
        painter.rect_filled(rc.expand(3.0), CornerRadius::same(12), p.soft);
    }
    let edge = if bad {
        p.bad
    } else if focused {
        p.accent
    } else {
        Color32::TRANSPARENT
    };
    painter.rect(
        rc,
        CornerRadius::same(9),
        if focused {
            if p.dark {
                mix(p.bg, Color32::WHITE, 0.04)
            } else {
                Color32::WHITE
            }
        } else {
            p.line.gamma_multiply(if enabled { 1.0 } else { 0.6 })
        },
        Stroke::new(1.0, edge),
        StrokeKind::Inside,
    );
    let edit = egui::TextEdit::singleline(v)
        .id(id)
        .frame(egui::Frame::NONE)
        .font(font(13.0))
        .text_color(if enabled { p.ink } else { p.ink3 })
        .align(Align2::LEFT_CENTER)
        .password(masked)
        .interactive(enabled)
        .desired_width(rc.width() - 22.0);
    let inner = rc.shrink2(vec2(11.0, 0.0));
    let resp = ui.put(inner, edit);
    ui.ctx()
        .accesskit_node_builder(resp.id, |n| n.set_label(label));
    if v.is_empty()
        && !resp.has_focus()
        && let Some(h) = hint
    {
        let g = line_galley(&painter, &[(h, 13.0, p.ink3)], inner.width());
        painter.galley(
            pos2(inner.left(), (inner.center().y - g.size().y / 2.0).round()),
            g,
            p.ink3,
        );
    }
    resp
}

/// A form row's label (`.frow > label`), its middle at `cy`, cut before `w`.
pub(crate) fn label(ui: &Ui, p: &Pal, x: f32, cy: f32, text: &str, w: f32) {
    line(ui, p, x, cy, text, 12.5, p.ink3, w);
}

/// The width a column of form labels needs (76 points at least, as `.frow`'s, 150 at most).
pub(crate) fn label_w(ui: &Ui, labels: &[&str]) -> f32 {
    labels
        .iter()
        .map(|s| text_width(ui.painter(), s, 12.5))
        .fold(76.0_f32, |a, b| a.max(b + 12.0))
        .min(150.0)
}

/// A turning ring in the accent colour (the loading sign).
pub(crate) fn spinner(ui: &Ui, p: &Pal, center: Pos2, radius: f32) {
    let t = ui.input(|i| i.time) as f32;
    let start = t * 5.0;
    let n = 24;
    let points: Vec<Pos2> = (0..=n)
        .map(|k| {
            let a = start + k as f32 / n as f32 * std::f32::consts::PI * 1.4;
            pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    let painter = ui.painter();
    painter.circle_stroke(center, radius, Stroke::new(2.0, p.line2));
    painter.line(points, Stroke::new(2.0, p.accent));
    ui.ctx().request_repaint();
}

/// The footer's line between the page and its buttons, and where its buttons go (their top).
pub(crate) fn footer(ui: &Ui, p: &Pal, full: Rect) -> f32 {
    let y = full.bottom() - FOOT_H;
    ui.painter().hline(
        full.left()..=full.right(),
        y + 0.5,
        Stroke::new(1.0, p.line),
    );
    full.bottom() - 20.0 - BTN_H
}

/// Buttons from the right edge `right`, in the order given (the first rightmost); each one's
/// response.
pub(crate) fn buttons_right(
    ui: &mut Ui,
    p: &Pal,
    right: f32,
    top: f32,
    items: &[(&str, Btn, bool)],
    id: &str,
) -> (Vec<egui::Response>, f32) {
    let mut x = right;
    let mut out = Vec::new();
    for (i, (label, kind, enabled)) in items.iter().enumerate() {
        let w = button_w(ui, label).max(76.0);
        let rc = Rect::from_min_size(pos2(x - w, top), vec2(w, BTN_H));
        out.push(button(
            ui,
            p,
            rc,
            label,
            *kind,
            *enabled,
            Id::unique((id, "btn", i)),
        ));
        x -= w + 8.0;
    }
    (out, x)
}

/// A card's fill and edge (`.scard`, the Options pages' cards).
pub(crate) fn card(painter: &egui::Painter, p: &Pal, rc: Rect) {
    let (fill, edge) = if p.dark {
        (alpha(Color32::WHITE, 0.03), p.line)
    } else {
        (alpha(Color32::WHITE, 0.55), p.line2)
    };
    painter.rect(
        rc,
        CornerRadius::same(12),
        fill,
        Stroke::new(1.0, edge),
        StrokeKind::Inside,
    );
}

pub(crate) fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}

// ---- a list of rows ---------------------------------------------------------------------------

/// A Calm list's scroll and selection, kept between frames.
#[derive(Default)]
pub(crate) struct ListState {
    pub(crate) selected: Option<usize>,
    /// The row the keys moved to: scrolled into view on the next frame.
    reveal: Option<usize>,
    offset: f32,
}

impl ListState {
    /// Row `i` selected and scrolled into view on the next frame.
    pub(crate) fn reveal(&mut self, i: usize) {
        self.selected = Some(i);
        self.reveal = Some(i);
    }
}

/// What happened in a list this frame.
#[derive(Default)]
pub(crate) struct ListEvents {
    pub(crate) double_clicked: Option<usize>,
    /// Space on the selected row.
    pub(crate) space: Option<usize>,
    /// Right and Left on the selected row (a tree opens and closes it).
    pub(crate) right: Option<usize>,
    pub(crate) left: Option<usize>,
    /// The list has the keys.
    pub(crate) focused: bool,
}

/// Rows of `row_h` in `rc`, scrolled when they don't all fit, only those in view drawn: the row
/// under the pointer tinted, the selected one in the accent's soft colour; a click selects (and
/// gives the list the keys), Up, Down, Home, End, Page Up and Page Down move the selection, Space,
/// Left and Right are reported. `paint` draws row `i` in its rect (and may put controls in it:
/// they take their own clicks), told whether it is selected.
#[allow(clippy::too_many_arguments)]
pub(crate) fn list(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    n: usize,
    row_h: f32,
    st: &mut ListState,
    id: &str,
    name: &str,
    mut paint: impl FnMut(&mut Ui, usize, Rect, bool),
) -> ListEvents {
    let mut ev = ListEvents::default();
    let lid = Id::unique(("calm-list", id));
    let resp = ui.interact(rc, lid, Sense::focusable_noninteractive());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ListBox, true, name));
    let focused = ui.ctx().memory(|m| m.has_focus(lid));
    ev.focused = focused;
    if focused {
        ui.ctx().memory_mut(|m| {
            m.set_focus_lock_filter(
                lid,
                egui::EventFilter {
                    vertical_arrows: true,
                    horizontal_arrows: true,
                    ..Default::default()
                },
            )
        });
    }
    let page = ((rc.height() / row_h).floor() as usize).max(1);
    if focused && n > 0 {
        let at = st.selected.map_or(-1, |s| s as isize);
        let last = n as isize - 1;
        let keys = [
            (egui::Key::ArrowDown, at + 1),
            (egui::Key::ArrowUp, (at - 1).max(0)),
            (egui::Key::Home, 0),
            (egui::Key::End, last),
            (egui::Key::PageDown, at + page as isize),
            (egui::Key::PageUp, at - page as isize),
        ];
        for (key, to) in keys {
            if winui::take_key(ui, key) {
                let to = to.clamp(0, last) as usize;
                st.selected = Some(to);
                st.reveal = Some(to);
            }
        }
        if let Some(s) = st.selected.filter(|s| *s < n) {
            if winui::take_key(ui, egui::Key::Space) {
                ev.space = Some(s);
            }
            if winui::take_key(ui, egui::Key::ArrowRight) {
                ev.right = Some(s);
            }
            if winui::take_key(ui, egui::Key::ArrowLeft) {
                ev.left = Some(s);
            }
        }
    }
    if let Some(r) = st.reveal.take() {
        let top = r as f32 * row_h;
        if top < st.offset {
            st.offset = top;
        } else if top + row_h > st.offset + rc.height() {
            st.offset = top + row_h - rc.height();
        }
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rc).id_salt(lid));
    child.set_clip_rect(rc.intersect(ui.clip_rect()));
    child.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
    let mut clicked = None;
    let out = egui::ScrollArea::vertical()
        .id_salt(lid.with("scroll"))
        .auto_shrink([false, false])
        .vertical_scroll_offset(st.offset)
        .show_rows(&mut child, row_h, n, |ui, range| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            for i in range {
                let (r, row) =
                    ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
                let selected = st.selected == Some(i);
                let painter = ui.painter();
                let bg = r.shrink2(vec2(0.0, 1.0));
                if selected {
                    painter.rect_filled(
                        bg,
                        CornerRadius::same(9),
                        if focused { p.soft2 } else { p.soft },
                    );
                } else if row.hovered() {
                    painter.rect_filled(bg, CornerRadius::same(9), p.line);
                }
                if row.clicked() || row.secondary_clicked() {
                    clicked = Some(i);
                }
                if row.double_clicked() {
                    ev.double_clicked = Some(i);
                }
                paint(ui, i, r, selected);
            }
        });
    st.offset = out.state.clamped_offset().y;
    if let Some(i) = clicked {
        st.selected = Some(i);
        ui.ctx().memory_mut(|m| m.request_focus(lid));
    }
    if focused {
        ui.painter().rect_stroke(
            rc.expand(1.0),
            CornerRadius::same(10),
            Stroke::new(1.0, alpha(p.accent, 0.35)),
            StrokeKind::Outside,
        );
    }
    ev
}

/// An empty list's two lines in the middle of `rc` (`title` above `line`).
pub(crate) fn empty(ui: &Ui, p: &Pal, rc: Rect, icon: (&str, &str), title: &str, text: &str) {
    let painter = ui.painter();
    let c = rc.center();
    let t = Rect::from_center_size(pos2(c.x, c.y - 34.0), vec2(40.0, 40.0));
    painter.rect_filled(t, CornerRadius::same(12), p.line);
    paint_icon(
        ui,
        painter,
        icon.0,
        icon.1,
        p.ink3,
        Rect::from_center_size(t.center(), vec2(19.0, 19.0)),
        1.8,
    );
    painter.text(
        pos2(c.x, c.y + 4.0),
        Align2::CENTER_CENTER,
        title,
        bold(13.5),
        p.ink,
    );
    let g = painter.layout(
        text.to_owned(),
        font(12.5),
        p.ink3,
        (rc.width() - 60.0).max(40.0),
    );
    let at = pos2(c.x - g.size().x / 2.0, c.y + 16.0);
    painter.galley(at, g, p.ink3);
}
