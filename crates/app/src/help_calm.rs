//! Keyboard shortcuts and Tell a friend in the Calm design (View → Interface → Calm). Each keeps
//! the classic window's keys and actions; only the drawing is Calm's: a header with an icon in an
//! accent tile, the shortcuts as rows with their keys in small soft caps, the message in a card,
//! and the buttons at the bottom right.

use egui::{CornerRadius, Id, Rect, Sense, Ui, pos2, vec2};

use super::{SHORTCUTS, Shortcuts, TellFriend, spoken_line};
use crate::app::calm::{Pal, font, line_galley, pal};
use crate::calm_sheet::{self as sheet, Btn};
use crate::calm_win;
use crate::dialogs::{Outcome, window};
use crate::winui;

const IC_KEYS: &str = r#"<rect x="2.5" y="6" width="19" height="12" rx="2.5"/><path d="M6.5 10h1M10.5 10h1M14.5 10h1M8 14h8"/>"#;
const IC_SHARE: &str = r#"<path d="M20.5 12.5v5a2.5 2.5 0 0 1-2.5 2.5H6a2.5 2.5 0 0 1-2.5-2.5v-5"/><path d="M12 3.5v11"/><path d="m7.5 8 4.5-4.5L16.5 8"/>"#;

/// Whether the window `title` (as the system has it) had its title bar merged by the Calm
/// layout, kept in the context for windows without state of their own; given back (`on`
/// false) when it is drawn classic again.
fn merged(ctx: &egui::Context, title: &str, on: Option<bool>) -> bool {
    let key = Id::unique(("calm-merged", title.to_owned()));
    match on {
        Some(v) => {
            ctx.data_mut(|d| d.insert_temp(key, v));
            v
        }
        None => ctx.data(|d| d.get_temp::<bool>(key)).unwrap_or(false),
    }
}

/// The classic window `title` again after the Calm one: its title bar back.
pub(super) fn leave(ctx: &egui::Context, title: &str) {
    let os = crate::i18n::t(title);
    let mut was = merged(ctx, os, None);
    if was {
        calm_win::leave(os, &mut was);
        merged(ctx, os, Some(false));
    }
}

/// Keys as soft caps from `x`, their middle at `cy` ("⌘N", "Up / Down": each part its own cap,
/// a slash between); cut at `right`.
fn caps(ui: &Ui, p: &Pal, x: f32, cy: f32, keys: &str, right: f32) {
    let painter = ui.painter();
    let mut x = x;
    for (k, part) in keys.split(" / ").enumerate() {
        if k > 0 {
            let g = line_galley(painter, &[("/", 12.0, p.ink3)], f32::INFINITY);
            painter.galley(pos2(x + 4.0, (cy - g.size().y / 2.0).round()), g, p.ink3);
            x += 16.0;
        }
        let g = line_galley(painter, &[(part, 12.0, p.ink)], (right - x - 14.0).max(8.0));
        let w = g.size().x + 14.0;
        let rc = Rect::from_min_size(pos2(x, cy - 11.0), vec2(w, 22.0));
        painter.rect_filled(rc.translate(vec2(0.0, 1.0)), CornerRadius::same(6), p.line2);
        painter.rect_filled(
            rc,
            CornerRadius::same(6),
            if p.dark {
                sheet::mix(p.bg, egui::Color32::WHITE, 0.08)
            } else {
                egui::Color32::WHITE
            },
        );
        painter.galley(
            pos2(rc.left() + 7.0, (cy - g.size().y / 2.0).round()),
            g,
            p.ink,
        );
        x = rc.right();
        if x >= right {
            break;
        }
    }
}

impl Shortcuts {
    pub(super) fn calm_show(&mut self, ctx: &egui::Context) -> Outcome<()> {
        let size = [640.0, 620.0];
        let p = pal();
        window(
            ctx,
            "shortcuts",
            "Keyboard shortcuts",
            size,
            false,
            p.bg,
            |ui, o| {
                let title = crate::i18n::t("Keyboard shortcuts");
                let mut was = merged(ui.ctx(), title, None);
                let full = calm_win::page(
                    ui,
                    &p,
                    title,
                    o,
                    size,
                    &mut was,
                    sheet::Tile::Icon("keys", IC_KEYS),
                    title,
                    // i18n: Calm Keyboard shortcuts: the line under its title
                    &[(crate::i18n::t("The keys and what each one does"), p.ink2)],
                    "shortcuts",
                );
                merged(ui.ctx(), title, Some(was));
                let (x0, x1) = (full.left() + sheet::PAD, full.right() - sheet::PAD);
                let rc = Rect::from_min_max(
                    pos2(x0, full.top() + sheet::HEAD_H + 8.0),
                    pos2(x1, full.bottom() - sheet::FOOT_H - 12.0),
                );
                calm_win::list_box(ui.painter(), &p, rc);
                let inner = rc.shrink2(vec2(4.0, 5.0));
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(inner)
                        .id_salt("shortcuts-calm"),
                );
                child.set_clip_rect(inner);
                child.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
                egui::ScrollArea::vertical()
                    .id_salt("shortcuts-calm-scroll")
                    .auto_shrink([false, false])
                    .show(&mut child, |ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                        let w = ui.available_width();
                        for (i, (keys, what)) in SHORTCUTS.iter().enumerate() {
                            let (row, _) = ui.allocate_exact_size(vec2(w, 32.0), Sense::hover());
                            let cy = row.center().y;
                            if i > 0 {
                                ui.painter().hline(
                                    row.left() + 12.0..=row.right() - 12.0,
                                    row.top(),
                                    egui::Stroke::new(1.0, p.line),
                                );
                            }
                            let keys = crate::chrome::key_label(keys);
                            let what = crate::i18n::t(what);
                            caps(ui, &p, row.left() + 12.0, cy, &keys, row.left() + 190.0);
                            sheet::line(
                                ui,
                                &p,
                                row.left() + 200.0,
                                cy,
                                what,
                                13.0,
                                p.ink,
                                row.right() - 12.0 - row.left() - 200.0,
                            );
                            spoken_line(ui, row, ("shortcut", i), &format!("{keys}, {what}"));
                        }
                    });
                let top = sheet::footer(ui, &p, full);
                let (b, _) = sheet::buttons_right(
                    ui,
                    &p,
                    x1,
                    top,
                    &[(crate::i18n::t("OK"), Btn::Primary, true)],
                    "shortcuts-calm",
                );
                if b[0].clicked()
                    || ui.input(|i| {
                        i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter)
                    })
                {
                    Outcome::Closed
                } else {
                    Outcome::Open
                }
            },
        )
    }
}

impl TellFriend {
    pub(super) fn calm_show(&mut self, ctx: &egui::Context) -> Outcome<()> {
        let message = Self::message();
        let extra = crate::dialogs::grow_extra(ctx, "tell-a-friend-calm");
        let size = [460.0, 246.0 + extra];
        let p = pal();
        window(
            ctx,
            "tell-a-friend",
            "Tell a friend",
            size,
            false,
            p.bg,
            |ui, o| {
                let title = crate::i18n::t("Tell a friend");
                let send = crate::i18n::t("Send this to a friend:");
                let mut was = merged(ui.ctx(), title, None);
                let full = calm_win::page(
                    ui,
                    &p,
                    title,
                    o,
                    size,
                    &mut was,
                    sheet::Tile::Icon("share", IC_SHARE),
                    title,
                    &[(send.trim_end_matches([':', '：']), p.ink2)],
                    "tell-a-friend",
                );
                merged(ui.ctx(), title, Some(was));
                let (x0, x1) = (full.left() + sheet::PAD, full.right() - sheet::PAD);
                let painter = ui.painter().clone();
                let top = full.top() + sheet::HEAD_H + 8.0;
                let g = painter.layout(message.clone(), font(13.0), p.ink, x1 - x0 - 32.0);
                let text_h = g.size().y;
                let card = Rect::from_min_size(pos2(x0, top), vec2(x1 - x0, text_h + 32.0));
                calm_win::list_box(&painter, &p, card);
                painter.galley(card.min + vec2(16.0, 16.0), g, p.ink);
                spoken_line(ui, card, "tell-message", &message);
                // Four lines planned: a longer translation makes the window taller.
                crate::dialogs::grow_px(ui.ctx(), "tell-a-friend-calm", text_h - 4.0 * 18.0);
                let btop = sheet::footer(ui, &p, full);
                let (b, left) = sheet::buttons_right(
                    ui,
                    &p,
                    x1,
                    btop,
                    &[
                        (crate::i18n::t("Copy"), Btn::Primary, true),
                        (crate::i18n::t("Email"), Btn::Normal, true),
                        (crate::i18n::t("Close"), Btn::Ghost, true),
                    ],
                    "tell-calm",
                );
                if let Some((said, failed)) = self.said {
                    sheet::line(
                        ui,
                        &p,
                        x0,
                        btop + sheet::BTN_H / 2.0,
                        crate::i18n::t(said),
                        12.5,
                        if failed { p.bad } else { p.ink3 },
                        left - x0,
                    );
                }
                if b[0].clicked() || winui::enter_pressed(ui) {
                    self.copy(&message);
                }
                if b[1].clicked() {
                    self.email(&message);
                }
                if b[2].clicked() || winui::escape_pressed(ui) {
                    Outcome::Closed
                } else {
                    Outcome::Open
                }
            },
        )
    }
}
