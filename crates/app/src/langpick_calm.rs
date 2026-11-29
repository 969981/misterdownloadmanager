//! Language in the Calm design (View → Interface → Calm): the search box, every language as a
//! row with its flag, its own name and its English name, Cancel and OK at the bottom right. The
//! keys and choices are the classic window's (`Picker`): the arrows and Page Up/Down move the
//! selection while the search box has the keys too, Enter or a double click chooses.

use egui::{Id, Rect, Ui, pos2, vec2};

use super::{Entry, Picker, row_names};
use crate::app::calm::{Pal, pal, text_width};
use crate::calm_sheet::{self as sheet, Btn};
use crate::calm_win;
use crate::dialogs::{Outcome, window};

const SIZE: [f32; 2] = [480.0, 580.0];
const ROW: f32 = 34.0;
const IC_GLOBE: &str = r#"<circle cx="12" cy="12" r="9"/><path d="M3 12h18"/><path d="M12 3a14 14 0 0 1 0 18a14 14 0 0 1 0-18z"/>"#;

impl Picker {
    pub(super) fn calm_show(&mut self, ctx: &egui::Context, title: &'static str) -> Outcome<Entry> {
        let p = pal();
        window(ctx, "language", title, SIZE, false, p.bg, |ui, o| {
            self.calm_body(ui, o, &p, title)
        })
    }

    pub(super) fn leave_calm(&mut self, title: &'static str) {
        calm_win::leave(crate::i18n::t(title), &mut self.calm_merged);
    }

    fn calm_body(&mut self, ui: &mut Ui, o: egui::Pos2, p: &Pal, title: &str) -> Outcome<Entry> {
        crate::theme::all_scripts(ui.ctx());
        let what =
            crate::i18n::t("Choose the language Mister Download Manager shows its windows in:")
                .trim_end_matches([':', '：']);
        let full = calm_win::page(
            ui,
            p,
            crate::i18n::t(title),
            o,
            SIZE,
            &mut self.calm_merged,
            sheet::Tile::Icon("globe", IC_GLOBE),
            crate::i18n::t(title),
            &[(what, p.ink2)],
            "language",
        );
        let (x0, x1) = (full.left() + sheet::PAD, full.right() - sheet::PAD);
        let y = full.top() + sheet::HEAD_H + 8.0;
        let search_l = crate::i18n::t("Search:");
        let search = sheet::input(
            ui,
            p,
            Rect::from_min_max(pos2(x0, y), pos2(x1, y + 30.0)),
            &mut self.filter,
            true,
            false,
            false,
            Some(search_l.trim_end_matches([':', '：'])),
            Id::unique("language-calm-search"),
            search_l,
        );
        if search.changed() {
            self.keys_moved = false;
        }
        if !self.focus_asked {
            search.request_focus();
            self.focus_asked = true;
        }
        let rows = self.rows();
        if !rows.contains(&self.selected)
            && let Some(&first) = rows.first()
        {
            self.selected = first;
        }
        let list_rc = Rect::from_min_max(
            pos2(x0, y + 42.0),
            pos2(x1, full.bottom() - sheet::FOOT_H - 14.0),
        );
        let page = ((list_rc.height() - 8.0) / ROW).floor().max(1.0) as usize;
        let mut st = std::mem::take(&mut self.calm_list);
        let at = rows.iter().position(|e| *e == self.selected);
        // The first view shows the language selected; a search that changed the selection
        // brings the new one into view.
        if st.selected != at || !self.scrolled {
            self.scrolled = true;
            match at {
                Some(k) => st.reveal(k),
                None => st.selected = None,
            }
        }
        // Keys move the selection while the search box has them too (the list moves it itself
        // while it has the keys).
        let (enter, esc) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if !self.calm_list_focused {
            let (up, down, pgup, pgdn, home, end) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::ArrowDown),
                    i.key_pressed(egui::Key::PageUp),
                    i.key_pressed(egui::Key::PageDown),
                    i.key_pressed(egui::Key::Home) && i.modifiers.ctrl,
                    i.key_pressed(egui::Key::End) && i.modifiers.ctrl,
                )
            });
            let last = rows.len().saturating_sub(1);
            let mut moved = None;
            if let Some(a) = at {
                if up {
                    moved = Some(a.saturating_sub(1));
                } else if down {
                    moved = Some((a + 1).min(last));
                } else if pgup {
                    moved = Some(a.saturating_sub(page));
                } else if pgdn {
                    moved = Some((a + page).min(last));
                }
            } else if (down || up) && !rows.is_empty() {
                moved = Some(0);
            }
            if home && !rows.is_empty() {
                moved = Some(0);
            } else if end && !rows.is_empty() {
                moved = Some(last);
            }
            if let Some(m) = moved {
                self.keys_moved = true;
                st.reveal(m);
            }
        }
        calm_win::list_box(ui.painter(), p, list_rc);
        let mut chosen = false;
        let ev = sheet::list(
            ui,
            p,
            list_rc.shrink(4.0),
            rows.len(),
            ROW,
            &mut st,
            "language-calm",
            crate::i18n::t("Language"),
            |ui, k, row, _| {
                let entry = rows[k];
                let code = entry.unwrap_or_else(|| crate::i18n::system_code());
                let cy = row.center().y;
                if let Some(i) = crate::i18n::info(code) {
                    let flag =
                        Rect::from_min_size(pos2(row.left() + 12.0, cy - 7.5), vec2(20.0, 15.0));
                    egui::Image::from_bytes(format!("bytes://flag-{}.svg", i.code), i.flag)
                        .corner_radius(2)
                        .paint_at(ui, flag);
                }
                let (name, english) = row_names(entry);
                let painter = ui.painter().clone();
                let english_w = if english.is_empty() {
                    0.0
                } else {
                    text_width(&painter, &english, 12.5) + 14.0
                };
                sheet::text_right(&painter, row.right() - 12.0, cy, &english, 12.5, p.ink3);
                let x = row.left() + 44.0;
                sheet::line(
                    ui,
                    p,
                    x,
                    cy,
                    &name,
                    13.0,
                    p.ink,
                    row.right() - 12.0 - english_w - x,
                );
            },
        );
        self.calm_list_focused = ev.focused;
        if let Some(k) = ev.double_clicked {
            st.selected = Some(k);
            chosen = true;
        }
        if let Some(e) = st.selected.and_then(|k| rows.get(k)) {
            self.selected = *e;
        }
        self.calm_list = st;
        let none_match = rows.is_empty();
        if none_match {
            sheet::line(
                ui,
                p,
                list_rc.left() + 16.0,
                list_rc.top() + 24.0,
                crate::i18n::t("No language matches."),
                13.0,
                p.ink3,
                list_rc.width() - 32.0,
            );
        }
        let top = sheet::footer(ui, p, full);
        let (b, _) = sheet::buttons_right(
            ui,
            p,
            x1,
            top,
            &[
                (crate::i18n::t("OK"), Btn::Primary, !none_match),
                (crate::i18n::t("Cancel"), Btn::Ghost, true),
            ],
            "language-calm",
        );
        calm_win::why(ui, p, &b[0], none_match, "No language matches the search");
        let enter = enter && crate::winui::enter_pressed(ui);
        if (b[0].clicked() || enter || chosen) && !none_match {
            Outcome::Done(self.selected)
        } else if b[1].clicked() || esc {
            Outcome::Closed
        } else {
            Outcome::Open
        }
    }
}
