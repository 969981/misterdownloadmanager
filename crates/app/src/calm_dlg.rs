//! Smaller windows in the Calm design (View → Interface → Calm): Columns, Speed Limiter
//! settings, Download later's queue and Downloads complete. Each keeps the classic window's state, keys and results; only the drawing is
//! Calm's: a header with an icon in an accent tile, soft fields, Calm check boxes and rows, and
//! the buttons at the bottom right.

use egui::{Id, Rect, Stroke, Ui, pos2, vec2};

use super::{
    Columns, ColumnsChoice, FAILED_SHOWN, GroupAction, GroupDone, Outcome, QueuePick, SpeedChoice,
    SpeedSettings, dialog_size, display_path, notice, notice_seen, show_in_folder, window,
};
use crate::app::calm::{Pal, ic, pal, text_width};
use crate::calm_sheet::{self as sheet, Btn, Tick};
use crate::calm_win;
use crate::winui;

const IC_COLUMNS: &str =
    r#"<rect x="3.5" y="4.5" width="17" height="15" rx="2.5"/><path d="M9.5 4.5v15M14.5 4.5v15"/>"#;

/// A sentence with boxes in it (`{kb}`), the words and boxes in the order the translation has
/// them, from `x` with their middle at `cy`; the boxes' rects (30 high), in `slots`' order.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sentence(
    ui: &Ui,
    p: &Pal,
    x: f32,
    cy: f32,
    template: &str,
    slots: &[(&str, f32)],
    ink: egui::Color32,
    right: f32,
) -> Vec<Rect> {
    let mut out = vec![Rect::NOTHING; slots.len()];
    let mut x = x;
    let mut rest = template;
    while !rest.is_empty() {
        let next = slots
            .iter()
            .enumerate()
            .filter_map(|(k, (name, _))| rest.find(&format!("{{{name}}}")).map(|i| (i, k)))
            .min();
        let (words, slot) = match next {
            Some((i, k)) => (&rest[..i], Some(k)),
            None => (rest, None),
        };
        let words = words.trim();
        if !words.is_empty() {
            x += sheet::line(ui, p, x, cy, words, 13.0, ink, right - x) + 8.0;
        }
        let Some(k) = slot else { break };
        let rc = Rect::from_min_size(pos2(x, cy - 15.0), vec2(slots[k].1, 30.0));
        out[k] = rc;
        x = rc.right() + 8.0;
        let key = format!("{{{}}}", slots[k].0);
        rest = &rest[rest.find(&key).map_or(rest.len(), |i| i + key.len())..];
    }
    out
}

impl Columns {
    pub(super) fn calm_show(&mut self, ctx: &egui::Context) -> Outcome<ColumnsChoice> {
        let n = self.order.len();
        let size = [
            460.0,
            sheet::HEAD_H + 12.0 + n as f32 * 28.0 + 12.0 + 14.0 + sheet::FOOT_H,
        ];
        let p = pal();
        window(ctx, "columns", "Columns", size, false, p.bg, |ui, o| {
            self.calm_body(ui, o, size, &p)
        })
    }

    pub(super) fn leave_calm(&mut self) {
        calm_win::leave(crate::i18n::t("Columns"), &mut self.merged);
    }

    fn calm_body(
        &mut self,
        ui: &mut Ui,
        o: egui::Pos2,
        size: [f32; 2],
        p: &Pal,
    ) -> Outcome<ColumnsChoice> {
        let full = calm_win::page(
            ui,
            p,
            crate::i18n::t("Columns"),
            o,
            size,
            &mut self.merged,
            sheet::Tile::Icon("columns", IC_COLUMNS),
            crate::i18n::t("Columns"),
            &[(crate::i18n::t("Choose columns to show"), p.ink2)],
            "columns",
        );
        let (x0, x1) = (full.left() + sheet::PAD, full.right() - sheet::PAD);
        let up_t = crate::i18n::t("Move up");
        let down_t = crate::i18n::t("Move down");
        let reset_t = crate::i18n::t("Reset");
        let side_w = [up_t, down_t, reset_t]
            .iter()
            .map(|l| sheet::button_w(ui, l))
            .fold(96.0, f32::max);
        let n = self.order.len();
        let top = full.top() + sheet::HEAD_H + 12.0;
        let list_rc = Rect::from_min_max(
            pos2(x0, top),
            pos2(x1 - side_w - 14.0, top + n as f32 * 28.0 + 12.0),
        );
        // Taken before the list sees them: plain Up and Down are its own.
        let (lift, lower) = if self.list_focused {
            ui.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowUp),
                    i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowDown),
                )
            })
        } else {
            (false, false)
        };
        if lift {
            self.shift(-1);
        }
        if lower {
            self.shift(1);
        }
        calm_win::list_box(ui.painter(), p, list_rc);
        let mut st = std::mem::take(&mut self.calm_list);
        if st.selected != self.rows.selected
            && let Some(i) = self.rows.selected
        {
            st.reveal(i);
        }
        let (order, visible) = (&self.order, &self.visible);
        let mut toggle = None;
        let ev = sheet::list(
            ui,
            p,
            list_rc.shrink(4.0),
            n,
            28.0,
            &mut st,
            "columns-calm",
            crate::i18n::t("Columns"),
            |ui, i, row, _| {
                let slot = order[i];
                let name = Self::name(slot);
                let cy = row.center().y;
                let bx = Rect::from_min_size(pos2(row.left() + 10.0, cy - 8.0), vec2(16.0, 16.0));
                // File Name always shows: its box ticked and greyed.
                let on = slot == 0 || visible[slot];
                if sheet::check_box(
                    ui,
                    p,
                    bx,
                    if on { Tick::On } else { Tick::Off },
                    slot != 0,
                    Id::unique(("columns-calm-row", slot)),
                    &name,
                )
                .clicked()
                {
                    toggle = Some(i);
                }
                sheet::line(
                    ui,
                    p,
                    bx.right() + 12.0,
                    cy,
                    &name,
                    13.0,
                    p.ink,
                    row.right() - 8.0 - bx.right() - 12.0,
                );
            },
        );
        self.list_focused = ev.focused;
        if ev.focused
            && let Some(i) =
                winui::typed_match(ui, Id::unique("columns-calm-typed"), n, st.selected, |i| {
                    Self::name(self.order[i])
                })
        {
            st.reveal(i);
        }
        self.rows.selected = st.selected;
        self.calm_list = st;
        if let Some(i) = toggle.or(ev.space).or(ev.double_clicked) {
            let slot = self.order[i];
            if slot != 0 {
                self.visible[slot] = !self.visible[slot];
            }
        }
        let at = self.rows.selected;
        let can_up = at.is_some_and(|i| i > 0);
        let can_down = at.is_some_and(|i| i + 1 < n);
        let bx = x1 - side_w;
        let button = |ui: &mut Ui, y: f32, label: &str, kind: Btn, on: bool, k: &str| {
            sheet::button(
                ui,
                p,
                Rect::from_min_size(pos2(bx, y), vec2(side_w, sheet::BTN_H)),
                label,
                kind,
                on,
                Id::unique(("columns-calm", k)),
            )
            .clicked()
        };
        if button(ui, top, up_t, Btn::Normal, can_up, "up") {
            self.shift(-1);
        }
        if button(ui, top + 36.0, down_t, Btn::Normal, can_down, "down") {
            self.shift(1);
        }
        if button(ui, top + 84.0, reset_t, Btn::Ghost, true, "reset") {
            let fresh = crate::list::ListState::default();
            self.order = fresh.order;
            self.visible = fresh.visible;
            self.reset = true;
            self.rows.selected = Some(0);
        }
        self.visible[0] = true;
        let top = sheet::footer(ui, p, full);
        let (b, _) = sheet::buttons_right(
            ui,
            p,
            x1,
            top,
            &[
                (crate::i18n::t("OK"), Btn::Primary, true),
                (crate::i18n::t("Cancel"), Btn::Ghost, true),
            ],
            "columns-calm",
        );
        if b[1].clicked() || winui::escape_pressed(ui) {
            Outcome::Closed
        } else if b[0].clicked() || winui::enter_pressed(ui) {
            Outcome::Done((self.order.clone(), self.visible, self.reset))
        } else {
            Outcome::Open
        }
    }
}

impl SpeedSettings {
    pub(super) fn calm_show(&mut self, ctx: &egui::Context) -> Outcome<SpeedChoice> {
        let size = [500.0, 360.0 + self.calm_extra];
        let p = pal();
        window(
            ctx,
            "speed-settings",
            "Speed Limiter settings",
            size,
            false,
            p.bg,
            |ui, o| self.calm_body(ui, o, size, &p),
        )
    }

    pub(super) fn leave_calm(&mut self) {
        calm_win::leave(crate::i18n::t("Speed Limiter settings"), &mut self.merged);
    }

    fn calm_body(
        &mut self,
        ui: &mut Ui,
        o: egui::Pos2,
        size: [f32; 2],
        p: &Pal,
    ) -> Outcome<SpeedChoice> {
        let full = calm_win::page(
            ui,
            p,
            crate::i18n::t("Speed Limiter settings"),
            o,
            size,
            &mut self.merged,
            sheet::Tile::Icon("bolt", ic::BOLT),
            crate::i18n::t("Speed Limiter settings"),
            &[(crate::i18n::t("Speed Limiter"), p.ink2)],
            "speed-settings",
        );
        let (x0, x1) = (full.left() + sheet::PAD, full.right() - sheet::PAD);
        let mut y = full.top() + sheet::HEAD_H + 10.0;
        let template = crate::i18n::t("Maximum download speed for one file {kb} KBytes/sec");
        let boxes = sentence(ui, p, x0, y + 15.0, template, &[("kb", 90.0)], p.ink, x1);
        let names = winui::sentence_names(template, &["kb"]);
        calm_win::number(
            ui,
            p,
            boxes[0],
            &mut self.kb,
            1,
            9_999_999,
            true,
            Id::unique("speed-calm-kb"),
            &names[0],
        );
        y += 44.0;
        // The note wraps in the window (its line breaks were the classic window's).
        let note = crate::i18n::t(
            "Note: Internet servers may break connection when the speed is too limited! Thus it's not\nrecommended to use Speed Limiter to download from servers that do not support\n\"resume\" feature.",
        )
        .replace('\n', " ");
        let painter = ui.painter().clone();
        let g = painter.layout(note, crate::app::calm::font(12.5), p.ink3, x1 - x0);
        let note_h = g.size().y;
        painter.galley(pos2(x0, y), g, p.ink3);
        let extra = (note_h - 54.0).max(0.0).ceil();
        if extra != self.calm_extra {
            self.calm_extra = extra;
            ui.ctx().request_repaint();
        }
        y += note_h + 16.0;
        sheet::check_row(
            ui,
            p,
            pos2(x0, y),
            &mut self.on_startup,
            crate::i18n::t("Always turn on Speed Limiter on Mister Download Manager startup"),
            true,
            x1,
            Id::unique("speed-calm-startup"),
        );
        y += 34.0;
        painter.hline(x0..=x1, y, Stroke::new(1.0, p.line));
        y += 16.0;
        let all_t = crate::i18n::t("Limit all downloads together to");
        sheet::check_row(
            ui,
            p,
            pos2(x0, y + 7.0),
            &mut self.global_on,
            all_t,
            true,
            x1 - 190.0,
            Id::unique("speed-calm-global"),
        );
        let on = self.global_on;
        let bx = x0 + 25.0 + text_width(&painter, all_t, 13.0).min(x1 - x0 - 215.0) + 12.0;
        calm_win::number(
            ui,
            p,
            Rect::from_min_size(pos2(bx, y), vec2(90.0, 30.0)),
            &mut self.global_kb,
            1,
            9_999_999,
            on,
            Id::unique("speed-calm-global-kb"),
            all_t,
        );
        sheet::line(
            ui,
            p,
            bx + 98.0,
            y + 15.0,
            crate::i18n::t("KBytes/sec"),
            13.0,
            if on { p.ink2 } else { p.ink3 },
            x1 - bx - 98.0,
        );
        y += 40.0;
        sheet::check_row(
            ui,
            p,
            pos2(x0 + 25.0, y),
            &mut self.only_active,
            crate::i18n::t("Only while I'm using the computer"),
            on,
            x1,
            Id::unique("speed-calm-active"),
        );
        let top = sheet::footer(ui, p, full);
        let (b, _) = sheet::buttons_right(
            ui,
            p,
            x1,
            top,
            &[
                (crate::i18n::t("OK"), Btn::Primary, true),
                (crate::i18n::t("Cancel"), Btn::Ghost, true),
            ],
            "speed-calm",
        );
        if b[1].clicked() || winui::escape_pressed(ui) {
            Outcome::Closed
        } else if b[0].clicked() || winui::enter_pressed(ui) {
            Outcome::Done(SpeedChoice {
                kb: winui::number_in(&self.kb, 1, 9_999_999),
                on_startup: self.on_startup,
                global_on: self.global_on,
                global_kb: winui::number_in(&self.global_kb, 1, 9_999_999),
                only_active: self.only_active,
            })
        } else {
            Outcome::Open
        }
    }
}

impl QueuePick {
    pub(super) fn calm_show(&mut self, ctx: &egui::Context) -> Outcome<(usize, bool)> {
        let size = [420.0, sheet::HEAD_H + 96.0 + sheet::FOOT_H];
        let p = pal();
        window(
            ctx,
            "queue-pick",
            "Download later",
            size,
            false,
            p.bg,
            |ui, o| {
                let title = crate::i18n::t("Download later");
                let full = calm_win::page(
                    ui,
                    &p,
                    title,
                    o,
                    size,
                    &mut self.merged,
                    sheet::Tile::Icon("queue", ic::START_QUEUE),
                    title,
                    &[(
                        crate::i18n::t("Add to queue:").trim_end_matches([':', '：']),
                        p.ink2,
                    )],
                    "queue-pick",
                );
                let (x0, x1) = (full.left() + sheet::PAD, full.right() - sheet::PAD);
                let label = crate::i18n::t("Add to queue:");
                let lw = sheet::label_w(ui, &[label]);
                let y = full.top() + sheet::HEAD_H + 10.0;
                sheet::label(ui, &p, x0, y + 15.0, label, lw - 8.0);
                let was_open = calm_win::list_open(ui.ctx());
                let check_y = y + 44.0;
                sheet::check_row(
                    ui,
                    &p,
                    pos2(x0 + lw, check_y),
                    &mut self.start,
                    crate::i18n::t("Start the queue now"),
                    true,
                    x1,
                    Id::unique("queue-pick-calm-start"),
                );
                if let Some(i) = calm_win::select(
                    ui,
                    &p,
                    Rect::from_min_max(pos2(x0 + lw, y), pos2(x1, y + 30.0)),
                    Id::unique("queue-pick-calm"),
                    &self.names,
                    self.chosen,
                    true,
                    label.trim_end_matches([':', '：']),
                ) {
                    self.chosen = i;
                }
                let top = sheet::footer(ui, &p, full);
                let (b, _) = sheet::buttons_right(
                    ui,
                    &p,
                    x1,
                    top,
                    &[
                        (crate::i18n::t("OK"), Btn::Primary, true),
                        (crate::i18n::t("Cancel"), Btn::Ghost, true),
                    ],
                    "queue-pick-calm",
                );
                let open = was_open || calm_win::list_open(ui.ctx());
                if b[1].clicked() || (!open && winui::escape_pressed(ui)) {
                    Outcome::Closed
                } else if b[0].clicked() || (!open && winui::enter_pressed(ui)) {
                    Outcome::Done((self.chosen, self.start))
                } else {
                    Outcome::Open
                }
            },
        )
    }

    pub(super) fn leave_calm(&mut self) {
        calm_win::leave(crate::i18n::t("Download later"), &mut self.merged);
    }
}

/// A button with a chevron that lists `items` under it (the Snooze menu): the one picked.
fn menu_button(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    label: &str,
    items: &[String],
    id: Id,
) -> Option<usize> {
    let resp = sheet::button(ui, p, rc, "", Btn::Normal, true, id);
    let painter = ui.painter().clone();
    let g = crate::app::calm::line_galley(&painter, &[(label, 13.0, p.ink)], rc.width() - 34.0);
    painter.galley(
        pos2(rc.left() + 12.0, (rc.center().y - g.size().y / 2.0).round()),
        g,
        p.ink,
    );
    crate::app::calm::paint_icon(
        ui,
        &painter,
        "sheet-chevron",
        crate::calm_form::IC_CHEVRON,
        p.ink3,
        Rect::from_center_size(pos2(rc.right() - 14.0, rc.center().y), vec2(13.0, 13.0)),
        1.8,
    );
    if resp.clicked() {
        crate::calm_form::toggle(ui.ctx(), id);
    }
    if crate::calm_form::is_open(ui.ctx(), id) {
        let choices: Vec<crate::calm_form::Choice> = items
            .iter()
            .cloned()
            .map(crate::calm_form::Choice::plain)
            .collect();
        return crate::calm_form::list(ui, p, rc, id, &choices, None, "", rc);
    }
    None
}

impl GroupDone {
    /// The Calm layout's client size: taller by the failed list.
    fn calm_client(&self) -> [f32; 2] {
        let rows = self.failed_rows();
        let extra = if rows == 0 {
            0.0
        } else {
            28.0 + 22.0 * rows as f32
        };
        [
            500.0,
            sheet::HEAD_H + 8.0 + 64.0 + extra + 40.0 + sheet::FOOT_H,
        ]
    }

    pub(super) fn calm_show(&mut self, ctx: &egui::Context) -> Outcome<GroupAction> {
        let id = format!("group-done-{}", self.group);
        self.seen |= notice_seen(ctx, &id);
        let size = self.calm_client();
        let p = pal();
        notice(
            ctx,
            &id,
            "Downloads complete",
            size,
            true,
            p.bg,
            !self.seen,
            |ui, o| self.calm_body(ui, o, size, &p),
        )
    }

    pub(super) fn leave_calm(&mut self) {
        calm_win::leave(crate::i18n::t("Downloads complete"), &mut self.merged);
    }

    fn calm_body(
        &mut self,
        ui: &mut Ui,
        o: egui::Pos2,
        size: [f32; 2],
        p: &Pal,
    ) -> Outcome<GroupAction> {
        let (finished, failed) = self.counts();
        let in_all = (self.finished > 0).then(|| {
            crate::i18n::fmt(
                crate::i18n::t("{size} in all"),
                &[("size", &crate::i18n::ltr(&dialog_size(self.size)))],
            )
        });
        let mut meta: Vec<(&str, egui::Color32)> = Vec::new();
        if let Some(s) = &in_all {
            meta.push((s.as_str(), p.ink2));
        }
        if let Some(f) = &failed {
            if !meta.is_empty() {
                meta.push(("  ·  ", p.ink3));
            }
            meta.push((f.as_str(), p.bad));
        }
        let full = calm_win::page(
            ui,
            p,
            crate::i18n::t("Downloads complete"),
            o,
            size,
            &mut self.merged,
            sheet::Tile::Icon("folder", ic::FOLDER),
            &finished,
            &meta,
            "group-done",
        );
        let (x0, x1) = (full.left() + sheet::PAD, full.right() - sheet::PAD);
        let mut y = full.top() + sheet::HEAD_H + 8.0;
        sheet::line(
            ui,
            p,
            x0,
            y + 8.0,
            crate::i18n::t("Saved in"),
            12.5,
            p.ink3,
            x1 - x0,
        );
        y += 20.0;
        // The folder, read-only: whole on hover, copied on a click.
        let rc = Rect::from_min_max(pos2(x0, y), pos2(x1, y + 30.0));
        let painter = ui.painter().clone();
        painter.rect_filled(rc, egui::CornerRadius::same(9), p.line);
        let path = display_path(&self.folder);
        let resp = ui.interact(
            rc,
            Id::unique("group-done-calm-folder"),
            egui::Sense::click(),
        );
        winui::name(&resp, &path);
        sheet::line(
            ui,
            p,
            rc.left() + 11.0,
            rc.center().y,
            &path,
            13.0,
            p.ink,
            rc.width() - 22.0,
        );
        if resp.clicked() {
            ui.ctx().copy_text(path.clone());
        }
        y += 44.0;
        if !self.failed.is_empty() {
            sheet::line(
                ui,
                p,
                x0,
                y + 8.0,
                crate::i18n::t("Failed:"),
                12.5,
                p.ink3,
                x1 - x0,
            );
            y += 24.0;
            for f in self.failed.iter().take(FAILED_SHOWN) {
                let line = if f.error.is_empty() {
                    crate::i18n::isolate(&f.name)
                } else {
                    crate::i18n::fmt(
                        crate::i18n::t("{name}: {error}"),
                        &[
                            ("name", &crate::i18n::isolate(&f.name)),
                            ("error", &f.error),
                        ],
                    )
                };
                let cy = y + 11.0;
                let x = calm_win::fail_mark(&painter, p, x0, cy);
                sheet::line(ui, p, x, cy, &line, 12.5, p.bad, x1 - x);
                y += 22.0;
            }
            if self.failed.len() > FAILED_SHOWN {
                let more = crate::i18n::tn(
                    (self.failed.len() - FAILED_SHOWN) as u64,
                    "and {n} more",
                    "and {n} more",
                );
                sheet::line(ui, p, x0 + 20.0, y + 11.0, &more, 12.5, p.ink3, x1 - x0);
                y += 22.0;
            }
            y += 4.0;
        }
        // Don't show this dialog again, and Snooze.
        let caption = crate::i18n::t("Don't show this dialog again");
        sheet::check_row(
            ui,
            p,
            pos2(x0, y + 7.0),
            &mut self.dont_show,
            caption,
            true,
            x1 - 130.0,
            Id::unique("group-done-calm-dont"),
        );
        let snooze_t = crate::i18n::t("Snooze");
        let sw = (text_width(&painter, snooze_t, 13.0) + 44.0).max(96.0);
        let cx = (x0 + 25.0 + text_width(&painter, caption, 13.0) + 16.0).min(x1 - sw);
        let labels: Vec<String> = crate::finish::SnoozeFor::LABELS
            .iter()
            .map(|l| crate::i18n::t(l).to_owned())
            .collect();
        let was_open = calm_win::list_open(ui.ctx());
        if let Some(i) = menu_button(
            ui,
            p,
            Rect::from_min_size(pos2(cx, y + 1.0), vec2(sw, sheet::BTN_H)),
            snooze_t,
            &labels,
            Id::unique("group-done-calm-snooze"),
        ) {
            self.snooze = Some(crate::finish::SnoozeFor::ALL[i]);
        }
        let top = sheet::footer(ui, p, full);
        let (b, _) = sheet::buttons_right(
            ui,
            p,
            x1,
            top,
            &[
                (crate::i18n::t("Open folder"), Btn::Primary, true),
                (crate::i18n::t("Show in list"), Btn::Normal, true),
                (crate::i18n::t("Close"), Btn::Ghost, true),
            ],
            "group-done-calm",
        );
        let open = was_open || calm_win::list_open(ui.ctx());
        if b[0].clicked() || (!open && winui::enter_pressed(ui)) {
            show_in_folder(&self.file);
            Outcome::Done(GroupAction::Close)
        } else if b[1].clicked() {
            Outcome::Done(GroupAction::ShowInList)
        } else if b[2].clicked() || self.snooze.is_some() || (!open && winui::escape_pressed(ui)) {
            Outcome::Done(GroupAction::Close)
        } else {
            Outcome::Open
        }
    }
}
