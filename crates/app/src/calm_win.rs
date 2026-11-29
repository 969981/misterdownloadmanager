//! Controls the Calm dialogs (View → Interface → Calm) share beyond the sheet's own
//! (`calm_sheet.rs`, `calm_form.rs`): a drop-down list in a soft box, a time box, a round choice,
//! a link in a line of text, a tip on a greyed control, and the window's page with its header.
//! Each draws from the classic window's state; only the look is Calm's.

use egui::{Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::app::calm::{Pal, alpha, line_galley, paint_icon, text_width, tip};
use crate::calm_form::{self as form, Choice, IC_CHEVRON};
use crate::calm_sheet::{self as sheet, mix};
use crate::winui;

/// The window's page and header: the page's rect (the whole window where macOS merged the title
/// bar into it). `merged` keeps that it was merged, for [`leave`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn page(
    ui: &mut Ui,
    p: &Pal,
    os_title: &str,
    o: Pos2,
    size: [f32; 2],
    merged: &mut bool,
    tile: sheet::Tile,
    heading: &str,
    meta: &[(&str, Color32)],
    id: &str,
) -> Rect {
    let (full, m) = sheet::page(ui, os_title, o, size);
    *merged |= m;
    sheet::header(ui, p, full, m, tile, heading, meta, id);
    full
}

/// The classic window again after the Calm one: its title bar back, once.
pub(crate) fn leave(os_title: &str, merged: &mut bool) {
    sheet::unmerge(os_title, merged);
}

/// The soft box's look (`.field`): an accent edge and ring while it has the keys.
fn field_look(painter: &egui::Painter, p: &Pal, rc: Rect, enabled: bool, focused: bool) {
    if focused {
        painter.rect_filled(rc.expand(3.0), CornerRadius::same(12), p.soft);
    }
    painter.rect(
        rc,
        CornerRadius::same(9),
        p.line.gamma_multiply(if enabled { 1.0 } else { 0.6 }),
        Stroke::new(
            1.0,
            if focused {
                p.accent
            } else {
                Color32::TRANSPARENT
            },
        ),
        StrokeKind::Inside,
    );
}

/// A drop-down list in a soft box: the item at `at` and a chevron; a click, Space or Alt+Down
/// lists the items under it, Up and Down step through them while it has the keys. Returns the
/// item chosen when it is another.
#[allow(clippy::too_many_arguments)]
pub(crate) fn select(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    id: Id,
    items: &[String],
    at: usize,
    enabled: bool,
    name: &str,
) -> Option<usize> {
    let resp = ui.interact(
        rc,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let current = items.get(at).map(String::as_str).unwrap_or("");
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::ComboBox, enabled, format!("{name}: {current}"))
    });
    let open = enabled && form::is_open(ui.ctx(), id);
    let painter = ui.painter().clone();
    field_look(&painter, p, rc, enabled, open || resp.has_focus());
    let ink = if enabled { p.ink } else { p.ink3 };
    let g = line_galley(&painter, &[(current, 13.0, ink)], rc.width() - 40.0);
    let cut = g.elided;
    painter.galley(
        pos2(rc.left() + 11.0, (rc.center().y - g.size().y / 2.0).round()),
        g,
        ink,
    );
    paint_icon(
        ui,
        &painter,
        "sheet-chevron",
        IC_CHEVRON,
        if enabled { p.ink3 } else { alpha(p.ink3, 0.5) },
        Rect::from_center_size(pos2(rc.right() - 15.0, rc.center().y), vec2(14.0, 14.0)),
        1.8,
    );
    if cut && resp.hovered() && !open {
        tip(ui, p, rc, current);
    }
    let mut out = None;
    if enabled {
        if resp.has_focus() && !open {
            winui::keep_keys(ui, &resp, false, true, false);
            let keys = ui.input_mut(|i| {
                i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowDown)
                    || i.consume_key(egui::Modifiers::NONE, egui::Key::Space)
            });
            if keys {
                form::toggle(ui.ctx(), id);
            } else if !items.is_empty() {
                if winui::take_key(ui, egui::Key::ArrowDown) && at + 1 < items.len() {
                    out = Some(at + 1);
                } else if winui::take_key(ui, egui::Key::ArrowUp) && at > 0 {
                    out = Some(at - 1);
                }
            }
        }
        if resp.clicked() {
            form::toggle(ui.ctx(), id);
        }
        if form::is_open(ui.ctx(), id) {
            let choices: Vec<Choice> = items.iter().cloned().map(Choice::plain).collect();
            if let Some(i) = form::list(ui, p, rc, id, &choices, Some(at), "", rc) {
                out = Some(i);
            }
        }
    }
    out.filter(|i| *i != at)
}

/// Whether a drop-down list is open in this window (Escape and Enter are its own then).
pub(crate) fn list_open(ctx: &egui::Context) -> bool {
    form::list_open(ctx)
}

/// A box for a time (`1:30`, `1:02:03`), as the classic one: digits and colons only, Up and Down
/// step it by a second (Page Up and Page Down by ten), left it is written out in full, at most
/// `max`; red-edged while not `ok`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn time_field(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    value: &mut String,
    max: Option<u32>,
    hours: bool,
    enabled: bool,
    ok: bool,
    id: Id,
    label: &str,
) -> egui::Response {
    let resp = sheet::input(
        ui,
        p,
        rc,
        value,
        enabled,
        false,
        enabled && !ok,
        None,
        id,
        label,
    );
    value.retain(|c| c.is_ascii_digit() || c == ':');
    value.truncate(10);
    let max = max.unwrap_or(u32::MAX);
    if resp.has_focus() {
        winui::keep_keys(ui, &resp, false, true, false);
        let step: i64 = if winui::take_key(ui, egui::Key::ArrowUp) {
            1
        } else if winui::take_key(ui, egui::Key::ArrowDown) {
            -1
        } else if winui::take_key(ui, egui::Key::PageUp) {
            10
        } else if winui::take_key(ui, egui::Key::PageDown) {
            -10
        } else {
            0
        };
        if step != 0 {
            let now = i64::from(mdm_tools::part::parse_time(value).unwrap_or(0));
            let next = (now + step).clamp(0, i64::from(max)) as u32;
            *value = mdm_tools::part::clock(next, hours);
        }
    }
    if resp.lost_focus()
        && let Some(t) = mdm_tools::part::parse_time(value)
    {
        *value = mdm_tools::part::clock(t.min(max), hours);
    }
    resp
}

/// A box for a whole number in `min..=max`, as the classic one: digits only, Up and Down step it
/// (Page Up and Page Down by ten), left it comes back into the range; red-edged while out of it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn number(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    value: &mut String,
    min: u64,
    max: u64,
    enabled: bool,
    id: Id,
    label: &str,
) -> egui::Response {
    let ok = value.parse::<u64>().is_ok_and(|n| (min..=max).contains(&n));
    let resp = sheet::input(
        ui,
        p,
        rc,
        value,
        enabled,
        false,
        enabled && !ok,
        None,
        id,
        label,
    );
    value.retain(|c| c.is_ascii_digit());
    value.truncate(max.to_string().len());
    if resp.has_focus() {
        winui::keep_keys(ui, &resp, false, true, false);
        let n = value.parse::<u64>().unwrap_or(min) as i64;
        let step = if winui::take_key(ui, egui::Key::ArrowUp) {
            1
        } else if winui::take_key(ui, egui::Key::ArrowDown) {
            -1
        } else if winui::take_key(ui, egui::Key::PageUp) {
            10
        } else if winui::take_key(ui, egui::Key::PageDown) {
            -10
        } else {
            0
        };
        if step != 0 {
            *value = (n + step).clamp(min as i64, max as i64).to_string();
        }
    }
    if resp.lost_focus() {
        *value = winui::number_in(value, min, max).to_string();
    }
    resp
}

/// Small up and down arrows at the right end of the box `rc` (a number's or a letter's): the
/// step clicked, +1, −1 or 0.
pub(crate) fn arrows(ui: &Ui, p: &Pal, rc: Rect, id: Id, enabled: bool) -> i32 {
    let mut step = 0;
    let x = rc.right() - 20.0;
    for (k, (key, svg, by)) in [
        ("arrow-up", r#"<path d="m7 14 5-5 5 5"/>"#, 1),
        ("arrow-down", IC_CHEVRON, -1),
    ]
    .into_iter()
    .enumerate()
    {
        let r = Rect::from_min_size(
            pos2(x, rc.top() + 3.0 + k as f32 * (rc.height() / 2.0 - 3.0)),
            vec2(16.0, rc.height() / 2.0 - 3.0),
        );
        let resp = ui.interact(
            r,
            id.with(k),
            if enabled {
                winui::pointer_only()
            } else {
                Sense::hover()
            },
        );
        let hot = enabled && resp.hovered();
        if hot {
            ui.painter().rect_filled(r, CornerRadius::same(4), p.line2);
        }
        paint_icon(
            ui,
            ui.painter(),
            key,
            svg,
            if !enabled {
                alpha(p.ink3, 0.5)
            } else if hot {
                p.ink
            } else {
                p.ink3
            },
            Rect::from_center_size(r.center(), vec2(11.0, 11.0)),
            2.0,
        );
        if enabled && resp.clicked() {
            step = by;
        }
    }
    step
}

/// A round choice and its caption at `at` (the circle's top left), cut before `right`; its
/// response (a click on the caption is the choice's too).
#[allow(clippy::too_many_arguments)]
pub(crate) fn radio(
    ui: &mut Ui,
    p: &Pal,
    at: Pos2,
    on: bool,
    label: &str,
    enabled: bool,
    right: f32,
    id: Id,
) -> egui::Response {
    let painter = ui.painter().clone();
    let ink = if enabled { p.ink } else { p.ink3 };
    let g = line_galley(&painter, &[(label, 13.0, ink)], right - at.x - 25.0);
    let whole = Rect::from_min_size(at - vec2(3.0, 3.0), vec2(28.0 + g.size().x, 22.0));
    let resp = ui.interact(
        whole,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, enabled, on, label));
    let a = if enabled { 1.0 } else { 0.45 };
    let c = at + vec2(8.0, 8.0);
    if on {
        painter.circle_filled(c, 8.0, p.accent.gamma_multiply(a));
        painter.circle_filled(c, 3.2, Color32::WHITE.gamma_multiply(a.max(0.8)));
    } else {
        let edge = if enabled && resp.hovered() {
            p.ink3
        } else {
            p.line2
        };
        painter.circle_stroke(c, 7.25, Stroke::new(1.5, edge.gamma_multiply(a.max(0.6))));
    }
    if resp.has_focus() {
        painter.circle_stroke(c, 10.5, Stroke::new(2.0, alpha(p.accent, 0.6)));
    }
    painter.galley(pos2(at.x + 25.0, (c.y - g.size().y / 2.0).round()), g, ink);
    resp
}

/// Says `why` (English, translated here) under a greyed control while the pointer is over it,
/// when `when`.
pub(crate) fn why(ui: &Ui, p: &Pal, resp: &egui::Response, when: bool, why: &str) {
    if when && resp.hovered() {
        tip(ui, p, resp.rect, crate::i18n::t(why));
    }
}

/// `label` as a link at `x`, its middle at `cy`: in the accent, underlined on hover. Whether it
/// was clicked.
pub(crate) fn link(ui: &Ui, p: &Pal, x: f32, cy: f32, label: &str, id: Id) -> bool {
    let painter = ui.painter();
    let g = line_galley(
        &painter.clone(),
        &[(label, 12.5, p.accent_text)],
        f32::INFINITY,
    );
    let rc = Rect::from_min_size(pos2(x, (cy - g.size().y / 2.0).round()), g.size());
    let resp = ui.interact(rc.expand2(vec2(2.0, 3.0)), id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, label));
    let hot = resp.hovered();
    painter.galley(rc.min, g, p.accent_text);
    if hot {
        painter.hline(
            rc.left()..=rc.right(),
            rc.bottom() - 1.0,
            Stroke::new(1.0, p.accent_text),
        );
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.has_focus() {
        painter.rect_stroke(
            rc.expand(2.0),
            CornerRadius::same(4),
            Stroke::new(2.0, alpha(p.accent, 0.6)),
            StrokeKind::Outside,
        );
    }
    resp.clicked()
}

/// The width a link's label takes.
pub(crate) fn link_w(ui: &Ui, label: &str) -> f32 {
    text_width(ui.painter(), label, 12.5)
}

/// A note's mark at `x` (its middle at `cy`): a small red circle with "!" for a failure.
pub(crate) fn fail_mark(painter: &egui::Painter, p: &Pal, x: f32, cy: f32) -> f32 {
    let c = pos2(x + 7.0, cy);
    painter.circle_filled(c, 7.0, alpha(p.bad, if p.dark { 0.22 } else { 0.14 }));
    painter.line_segment(
        [c + vec2(0.0, -3.5), c + vec2(0.0, 1.0)],
        Stroke::new(1.6, p.bad),
    );
    painter.circle_filled(c + vec2(0.0, 3.3), 0.95, p.bad);
    x + 20.0
}

/// A list's box (`.scard`'s soft fill and hairline) around `rc`.
pub(crate) fn list_box(painter: &egui::Painter, p: &Pal, rc: Rect) {
    let fill = if p.dark {
        alpha(Color32::WHITE, 0.025)
    } else {
        mix(p.bg, Color32::WHITE, 0.55)
    };
    painter.rect(
        rc,
        CornerRadius::same(12),
        fill,
        Stroke::new(1.0, p.line),
        StrokeKind::Inside,
    );
}
