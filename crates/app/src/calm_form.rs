//! The Calm design's sheets (View → Interface → Calm): the look the New download, Enter new
//! address and Details windows share. Each stays a window of its own, drawn as a sheet: the
//! file's icon and name at the top (in the title bar, merged into the window on macOS), rows of
//! a label and a control, and the buttons at the bottom right. The controls here are those
//! rows': text boxes, drop-down lists, switches, buttons.

use egui::{
    Align2, Color32, CornerRadius, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2,
    vec2,
};

use crate::app::calm::{
    Pal, Weight, alpha, bold, font, line_galley, line_galley_w, paint_icon, text_mid, tip,
};

/// The sides' margin.
pub(crate) const PAD: f32 = 20.0;
/// A control's height.
pub(crate) const CTL_H: f32 = 30.0;
/// A row's height (a control and the room around it).
pub(crate) const ROW_H: f32 = 38.0;
/// The foot's height (its buttons and the room around them).
pub(crate) const FOOT_H: f32 = 60.0;
/// The title bar merged into the window (macOS): its height, the window buttons in it.
const BAND_H: f32 = 52.0;
/// The header's height where the system draws its own title bar.
const HEAD_H: f32 = 62.0;

pub(crate) const IC_PLUS: &str = r#"<path d="M12 5.5v13M5.5 12h13"/>"#;
pub(crate) const IC_CHEVRON: &str = r#"<path d="m7 10 5 5 5-5"/>"#;

/// The sheet's whole area and where its parts go.
pub(crate) struct Sheet {
    pub full: Rect,
    /// The title bar is merged into the window (macOS): the header is drawn in it.
    pub merged: bool,
}

impl Sheet {
    /// The window titled `title` (its title as the system has it), its client area at `o`
    /// sized `client`. On macOS the title bar is merged into it (set each frame: a window
    /// opened again is a new one; the call only changes what differs).
    pub(crate) fn of(ui: &Ui, title: &str, o: Pos2, client: [f32; 2]) -> Sheet {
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
        Sheet { full, merged }
    }

    /// The height the header takes above the rows, for the window's client size: where the
    /// title bar is merged, the window's height includes it.
    pub(crate) fn head_room() -> f32 {
        if cfg!(target_os = "macos") {
            // The merged title bar's band: the window keeps its size as it is merged.
            BAND_H
        } else {
            HEAD_H
        }
    }

    pub(crate) fn left(&self) -> f32 {
        self.full.left() + PAD
    }

    pub(crate) fn right(&self) -> f32 {
        self.full.right() - PAD
    }

    /// The header: an icon, the window's heading, and a line under it in parts.
    /// Returns where the rows start.
    pub(crate) fn header(
        &self,
        ui: &Ui,
        p: &Pal,
        icon: Header,
        name: &str,
        meta: &[(&str, Color32)],
    ) -> f32 {
        let painter = ui.painter();
        let (x, top, h) = if self.merged {
            // After the window buttons.
            (self.full.left() + 84.0, self.full.top(), BAND_H)
        } else {
            (self.left(), self.full.top() + 6.0, HEAD_H - 6.0)
        };
        let cy = top + h / 2.0;
        let tile = Rect::from_min_size(pos2(x, cy - 15.0), vec2(26.0, 30.0));
        match icon {
            Header::Glyph(key, svg) => {
                let t = Rect::from_center_size(tile.center(), vec2(30.0, 30.0));
                painter.rect_filled(t, CornerRadius::same(9), p.soft2);
                paint_icon(
                    ui,
                    painter,
                    key,
                    svg,
                    p.accent_text,
                    Rect::from_center_size(t.center(), vec2(16.0, 16.0)),
                    1.8,
                );
            }
        }
        let tx = tile.right() + 12.0;
        let w = self.right() - tx;
        text_mid(painter, tx, cy - 8.0, &[(name, 13.5, p.ink)], w, true);
        let parts: Vec<(&str, f32, Color32)> = meta.iter().map(|(t, c)| (*t, 12.0, *c)).collect();
        text_mid(painter, tx, cy + 9.0, &parts, w, false);
        top + h + 4.0
    }

    /// Where the foot's buttons go: their top.
    pub(crate) fn foot_y(&self) -> f32 {
        self.full.bottom() - FOOT_H / 2.0 - CTL_H / 2.0 - 2.0
    }
}

/// What the header shows at its left.
#[derive(Clone, Copy)]
pub(crate) enum Header {
    /// An icon in an accent tile (its key and drawing).
    Glyph(&'static str, &'static str),
}

/// A row's label, its middle at `cy`; cut at `w`.
pub(crate) fn label(ui: &Ui, p: &Pal, x: f32, cy: f32, text: &str, w: f32) {
    text_mid(ui.painter(), x, cy, &[(text, 12.5, p.ink3)], w, false);
}

/// The label column's width: the widest label in this language, at least `min`.
pub(crate) fn label_width(ui: &Ui, labels: &[&str], min: f32) -> f32 {
    labels
        .iter()
        .map(|l| crate::app::calm::text_width(ui.painter(), l, 12.5).ceil() + 12.0)
        .fold(min, f32::max)
        .min(160.0)
}

/// A field's background: the soft fill, an accent edge and ring while it has the keys, a red
/// edge while what it holds is wrong.
fn field_frame(ui: &Ui, p: &Pal, rc: Rect, enabled: bool, focused: bool, bad: bool) {
    let painter = ui.painter();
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
    let fill = if p.dark {
        p.line
    } else {
        alpha(Color32::WHITE, 0.7)
    };
    painter.rect(
        rc,
        CornerRadius::same(9),
        if enabled {
            fill
        } else {
            fill.gamma_multiply(0.5)
        },
        Stroke::new(
            1.0,
            if edge == Color32::TRANSPARENT {
                p.line
            } else {
                edge
            },
        ),
        StrokeKind::Inside,
    );
}

/// A one-line text box; `right` keeps room at its right end (for a button inside it).
#[allow(clippy::too_many_arguments)]
pub(crate) fn field(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    id: Id,
    text: &mut String,
    hint: &str,
    enabled: bool,
    bad: bool,
    masked: bool,
    right: f32,
) -> Response {
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    field_frame(ui, p, rc, enabled, focused, bad);
    let inner = Rect::from_min_max(
        pos2(rc.left() + 11.0, rc.top()),
        pos2(rc.right() - 11.0 - right, rc.bottom()),
    );
    if text.is_empty() && !focused && !hint.is_empty() {
        text_mid(
            ui.painter(),
            inner.left(),
            inner.center().y,
            &[(hint, 13.0, p.ink3)],
            inner.width(),
            false,
        );
    }
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(font(13.0))
        .text_color(if enabled { p.ink } else { p.ink3 })
        .align(Align2::LEFT_CENTER)
        .password(masked)
        .interactive(enabled)
        .desired_width(inner.width());
    ui.put(inner, edit)
}

/// An on/off switch in `rc` (32 × 19); returns whether it was flipped.
pub(crate) fn switch(
    ui: &Ui,
    p: &Pal,
    rc: Rect,
    id: Id,
    on: &mut bool,
    enabled: bool,
    label: &str,
) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(rc.expand(4.0), id, sense);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, *on, label));
    let clicked = enabled && resp.clicked();
    if clicked {
        *on = !*on;
    }
    let t = ui.ctx().animate_bool(id.with("knob"), *on);
    let painter = ui.painter();
    let fade = if enabled { 1.0 } else { 0.45 };
    let track = p.line2.lerp_to_gamma(p.accent, t);
    painter.rect_filled(rc, CornerRadius::same(10), track.gamma_multiply(fade));
    let kc = pos2(rc.left() + 9.5 + 13.0 * t, rc.center().y);
    painter.circle_filled(kc + vec2(0.0, 1.0), 7.5, alpha(Color32::BLACK, 0.2 * fade));
    painter.circle_filled(kc, 7.5, Color32::WHITE.lerp_to_gamma(p.bg, 1.0 - fade));
    if resp.has_focus() {
        painter.rect_stroke(
            rc.expand(2.0),
            CornerRadius::same(12),
            Stroke::new(2.0, p.accent),
            StrokeKind::Outside,
        );
    }
    clicked
}

/// A button's kind.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The accent button (the window's default).
    Primary,
    /// A hairline frame.
    Normal,
    /// No frame (Cancel, Close).
    Ghost,
}

/// A button's width for `label`.
pub(crate) fn button_w(ui: &Ui, label: &str) -> f32 {
    (crate::app::calm::text_width(ui.painter(), label, 13.0) + 30.0)
        .ceil()
        .max(72.0)
}

/// A button; `why` is said on hover while it is greyed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn button(
    ui: &Ui,
    p: &Pal,
    rc: Rect,
    id: Id,
    label: &str,
    kind: Kind,
    enabled: bool,
    why: Option<&str>,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(rc, id, sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let hot = enabled && resp.hovered();
    let down = hot && resp.is_pointer_button_down_on();
    let painter = ui.painter();
    let r = if down { rc.shrink(0.5) } else { rc };
    let ink = match kind {
        Kind::Primary => {
            let fill = if hot {
                p.accent.lerp_to_gamma(Color32::BLACK, 0.12)
            } else {
                p.accent
            };
            painter.rect_filled(
                r,
                CornerRadius::same(8),
                if enabled {
                    fill
                } else {
                    fill.gamma_multiply(0.45)
                },
            );
            if enabled {
                Color32::WHITE
            } else {
                alpha(Color32::WHITE, 0.8)
            }
        }
        Kind::Normal | Kind::Ghost => {
            if hot {
                painter.rect_filled(r, CornerRadius::same(8), p.line);
            }
            if kind == Kind::Normal {
                painter.rect_stroke(
                    r,
                    CornerRadius::same(8),
                    Stroke::new(1.0, p.line2),
                    StrokeKind::Inside,
                );
            }
            if !enabled {
                p.ink3
            } else if kind == Kind::Ghost && !hot {
                p.ink2
            } else {
                p.ink
            }
        }
    };
    let g = line_galley(painter, &[(label, 13.0, ink)], r.width() - 12.0);
    painter.galley(r.center() - g.size() / 2.0, g, ink);
    if resp.has_focus() {
        painter.rect_stroke(
            rc.expand(2.0),
            CornerRadius::same(10),
            Stroke::new(2.0, p.accent),
            StrokeKind::Outside,
        );
    }
    if !enabled
        && resp.hovered()
        && let Some(why) = why.filter(|w| !w.is_empty())
    {
        tip(ui, p, rc, why);
    }
    resp
}

/// A small square button with an icon and an instant tip.
#[allow(clippy::too_many_arguments)]
pub(crate) fn icon_button(
    ui: &Ui,
    p: &Pal,
    rc: Rect,
    id: Id,
    key: &str,
    svg: &str,
    label: &str,
    enabled: bool,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(rc, id, sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let hot = enabled && resp.hovered();
    let painter = ui.painter();
    if hot {
        painter.rect_filled(rc, CornerRadius::same(7), p.line);
    }
    if resp.hovered() {
        tip(ui, p, rc, label);
    }
    let ink = if !enabled {
        p.ink3.gamma_multiply(0.6)
    } else if hot {
        p.ink
    } else {
        p.ink2
    };
    let s = (rc.height() * 0.55).min(16.0);
    paint_icon(
        ui,
        painter,
        key,
        svg,
        ink,
        Rect::from_center_size(rc.center(), vec2(s, s)),
        1.9,
    );
    if resp.has_focus() {
        painter.rect_stroke(
            rc.expand(2.0),
            CornerRadius::same(9),
            Stroke::new(2.0, p.accent),
            StrokeKind::Outside,
        );
    }
    resp
}

/// A choice in a list: its words and, at its left, an icon (key, drawing, colour).
pub(crate) struct Choice {
    pub label: String,
    pub icon: Option<(&'static str, &'static str, Color32)>,
}

impl Choice {
    pub(crate) fn plain(label: String) -> Self {
        Choice { label, icon: None }
    }
}

fn open_key(ctx: &egui::Context) -> Id {
    Id::unique("calm-sheet-open").with(ctx.viewport_id())
}

/// Whether a list is open in this window (Escape closes it first, Enter doesn't press the
/// default button meanwhile).
pub(crate) fn list_open(ctx: &egui::Context) -> bool {
    let key = open_key(ctx);
    ctx.data(|d| d.get_temp::<Id>(key)).is_some()
}

pub(crate) fn is_open(ctx: &egui::Context, id: Id) -> bool {
    let key = open_key(ctx);
    ctx.data(|d| d.get_temp::<Id>(key)) == Some(id)
}

/// Opens list `id`, or closes it when it is open.
pub(crate) fn toggle(ctx: &egui::Context, id: Id) {
    let key = open_key(ctx);
    ctx.data_mut(|d| {
        if d.get_temp::<Id>(key) == Some(id) {
            d.remove::<Id>(key);
        } else {
            d.insert_temp(key, id);
        }
    });
}

fn close(ctx: &egui::Context) {
    let key = open_key(ctx);
    ctx.data_mut(|d| d.remove::<Id>(key));
}

/// The list of `items` under `anchor` (over it where the window has no room below), while list
/// `id` is open: the one clicked, or None. `own` is the control that opened it (a click on it
/// isn't a click away). Escape, a click away or a pick closes it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn list(
    ui: &mut Ui,
    p: &Pal,
    anchor: Rect,
    id: Id,
    items: &[Choice],
    at: Option<usize>,
    empty: &str,
    own: Rect,
) -> Option<usize> {
    let row_h = 28.0;
    let painter = ui.painter().clone();
    let width = anchor.width().max(
        items
            .iter()
            .map(|c| {
                crate::app::calm::text_width(&painter, &c.label, 13.0)
                    + if c.icon.is_some() { 64.0 } else { 40.0 }
            })
            .fold(0.0, f32::max)
            .min(460.0),
    );
    let screen = ui.ctx().content_rect();
    let n = items.len().max(1) as f32;
    let below = screen.bottom() - 8.0 - (anchor.bottom() + 4.0);
    let above = anchor.top() - 4.0 - (screen.top() + 8.0);
    let want = n * row_h + 10.0;
    let (top, list_h) = if want <= below || below >= above {
        (anchor.bottom() + 4.0, want.min(below.max(row_h + 10.0)))
    } else {
        let h = want.min(above);
        (anchor.top() - 4.0 - h, h)
    };
    let left = anchor
        .left()
        .min(screen.right() - width - 8.0)
        .max(screen.left() + 4.0);
    let frame = Rect::from_min_size(pos2(left, top), vec2(width, list_h));
    let mut chosen = None;
    let area = egui::Area::new(id.with("list"))
        .order(egui::Order::Foreground)
        .fixed_pos(frame.min)
        .show(ui.ctx(), |ui| {
            let lp = ui.painter().clone();
            lp.rect_filled(
                frame.translate(vec2(0.0, 5.0)).expand(1.0),
                CornerRadius::same(12),
                alpha(Color32::BLACK, if p.dark { 0.42 } else { 0.12 }),
            );
            lp.rect(
                frame,
                CornerRadius::same(11),
                if p.dark {
                    p.bg.lerp_to_gamma(Color32::WHITE, 0.06)
                } else {
                    Color32::WHITE
                },
                Stroke::new(1.0, p.line2),
                StrokeKind::Inside,
            );
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(frame.shrink(5.0)));
            inner.set_clip_rect(frame.shrink(1.0));
            inner.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
            if items.is_empty() {
                text_mid(
                    &lp,
                    frame.left() + 14.0,
                    frame.top() + 5.0 + row_h / 2.0,
                    &[(empty, 13.0, p.ink3)],
                    width - 28.0,
                    false,
                );
                inner.allocate_exact_size(vec2(width - 10.0, row_h), Sense::hover());
                return;
            }
            egui::ScrollArea::vertical()
                .id_salt(id.with("list-scroll"))
                .max_height(list_h - 10.0)
                .auto_shrink([false, true])
                .show(&mut inner, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    for (i, c) in items.iter().enumerate() {
                        let (r, resp) =
                            ui.allocate_exact_size(vec2(width - 10.0, row_h), Sense::click());
                        resp.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::ListBoxOption,
                                true,
                                Some(i) == at,
                                &c.label,
                            )
                        });
                        let rp = ui.painter();
                        let hot = resp.hovered();
                        if hot {
                            rp.rect_filled(r, CornerRadius::same(7), p.accent);
                        }
                        let ink = if hot { Color32::WHITE } else { p.ink };
                        if Some(i) == at {
                            paint_icon(
                                ui,
                                rp,
                                "sheet-check",
                                crate::app::calm::ic::CHECK,
                                if hot { Color32::WHITE } else { p.accent_text },
                                Rect::from_center_size(
                                    pos2(r.left() + 13.0, r.center().y),
                                    vec2(13.0, 13.0),
                                ),
                                2.2,
                            );
                        }
                        let mut x = r.left() + 28.0;
                        if let Some((key, svg, col)) = c.icon {
                            paint_icon(
                                ui,
                                rp,
                                key,
                                svg,
                                if hot { Color32::WHITE } else { col },
                                Rect::from_center_size(
                                    pos2(x + 7.0, r.center().y),
                                    vec2(15.0, 15.0),
                                ),
                                1.8,
                            );
                            x += 24.0;
                        }
                        text_mid(
                            rp,
                            x,
                            r.center().y,
                            &[(c.label.as_str(), 13.0, ink)],
                            r.right() - 8.0 - x,
                            false,
                        );
                        if resp.clicked() {
                            chosen = Some(i);
                        }
                    }
                });
        });
    let away = ui.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|at| !area.response.rect.contains(at) && !own.contains(at))
    });
    if chosen.is_some() || away || crate::winui::take_key(ui, egui::Key::Escape) {
        close(ui.ctx());
    }
    chosen
}

/// The file's name at the top: semibold, letters drawn a little closer (the prototype's
/// −0.01 em), cut with "…" past `max_w`.
pub(crate) fn title_text(
    painter: &egui::Painter,
    x: f32,
    cy: f32,
    text: &str,
    ink: Color32,
    max_w: f32,
) {
    let mut job = egui::text::LayoutJob::default();
    let mut fmt = egui::TextFormat::simple(bold(14.0), ink);
    fmt.extra_letter_spacing = -0.14;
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

/// A medium-weight label's width (the sheet's buttons).
pub(crate) fn medium_w(painter: &egui::Painter, text: &str, size: f32) -> f32 {
    line_galley_w(
        painter,
        &[(text, size, Color32::WHITE, Weight::Medium)],
        f32::INFINITY,
    )
    .size()
    .x
}

/// The soft box behind Save to and Name: an accent edge and ring while it has the keys.
pub(crate) fn soft_frame(painter: &egui::Painter, p: &Pal, rc: Rect, focused: bool) {
    painter.rect_filled(rc, CornerRadius::same(10), p.line);
    if focused {
        painter.rect_stroke(
            rc,
            CornerRadius::same(10),
            Stroke::new(3.0, p.soft),
            StrokeKind::Outside,
        );
        painter.rect_stroke(
            rc,
            CornerRadius::same(10),
            Stroke::new(1.0, p.accent),
            StrokeKind::Inside,
        );
    }
}

/// The foot's buttons: medium-weight words, the accent one, a frame or none (`kind`); `why` is
/// said on hover while it is greyed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn foot_button(
    ui: &Ui,
    p: &Pal,
    rc: Rect,
    id: Id,
    label: &str,
    kind: Kind,
    enabled: bool,
    why: Option<&str>,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(rc, id, sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let hot = enabled && resp.hovered();
    let down = hot && resp.is_pointer_button_down_on();
    let painter = ui.painter();
    let r = if down { rc.shrink(0.5) } else { rc };
    let ink = match kind {
        Kind::Primary => {
            let fill = if hot {
                p.accent.lerp_to_gamma(Color32::BLACK, 0.12)
            } else {
                p.accent
            };
            let fill = if enabled {
                fill
            } else {
                fill.gamma_multiply(0.45)
            };
            painter.rect_filled(r, CornerRadius::same(8), fill);
            if enabled {
                Color32::WHITE
            } else {
                alpha(Color32::WHITE, 0.8)
            }
        }
        Kind::Normal | Kind::Ghost => {
            if hot {
                painter.rect_filled(r, CornerRadius::same(8), p.line);
            }
            if kind == Kind::Normal {
                painter.rect_stroke(
                    r,
                    CornerRadius::same(8),
                    Stroke::new(1.0, p.line2),
                    StrokeKind::Inside,
                );
            }
            if !enabled {
                p.ink3
            } else if hot {
                p.ink
            } else {
                p.ink2
            }
        }
    };
    let g = line_galley_w(
        painter,
        &[(label, 13.0, ink, Weight::Medium)],
        r.width() - 12.0,
    );
    painter.galley(
        pos2(
            r.center().x - g.size().x / 2.0,
            (r.center().y - g.size().y / 2.0).round(),
        ),
        g,
        ink,
    );
    if resp.has_focus() {
        painter.rect_stroke(
            rc.expand(2.0),
            CornerRadius::same(10),
            Stroke::new(2.0, p.accent),
            StrokeKind::Outside,
        );
    }
    if !enabled
        && resp.hovered()
        && let Some(why) = why.filter(|w| !w.is_empty())
    {
        tip(ui, p, rc, why);
    }
    resp
}

/// The sheet's own × at `rc` (26 × 26), where the title bar is merged into the sheet: returns
/// whether it was clicked.
pub(crate) fn close_x(ui: &Ui, p: &Pal, rc: Rect, id: Id) -> bool {
    let painter = ui.painter();
    let resp = ui.interact(rc, id, Sense::click());
    let close_t = crate::i18n::t("Close");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, close_t));
    let hot = resp.hovered();
    if hot {
        painter.rect_filled(rc, CornerRadius::same(7), p.line);
    }
    paint_icon(
        ui,
        painter,
        "sheet-x",
        crate::app::calm::ic::CLOSE,
        if hot { p.ink } else { p.ink3 },
        Rect::from_center_size(rc.center() + vec2(1.0, 1.0), vec2(16.0, 16.0)),
        1.7,
    );
    if resp.has_focus() {
        painter.rect_stroke(
            rc.expand(1.0),
            CornerRadius::same(8),
            Stroke::new(2.0, p.accent),
            StrokeKind::Outside,
        );
    }
    resp.clicked()
}
