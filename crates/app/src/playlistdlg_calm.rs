//! A playlist's or a channel's videos in Download video's Calm layout (View → Interface → Calm):
//! the checklist as rows with Calm check boxes, the file each gives and its length; Select all,
//! Select none, Stop listing or Load more under it; the Quality list in a soft box. The state is
//! the classic view's (`PlaylistView`); only the drawing is its own.

use egui::{Id, Rect, Ui, pos2, vec2};

use super::{PlaylistView, picks};
use crate::app::calm::{Pal, paint_file_icon, text_width};
use crate::calm_sheet::{self as sheet, Btn, Tick};

impl PlaylistView {
    /// What the listing has brought since the last frame (the classic `middle` takes it first).
    pub(crate) fn calm_take(&mut self, ctx: &egui::Context) {
        self.take(ctx);
    }

    /// The status line's words, and whether the videos are still being listed.
    pub(crate) fn calm_status(&self) -> (String, bool) {
        (self.status_text(), self.listing.is_some())
    }

    /// The note under the status line (why nothing is listed, or that the list was cut), and
    /// whether it says what went wrong.
    pub(crate) fn calm_note(&self) -> Option<(String, bool)> {
        self.note()
    }

    /// The list's title, as the site gives it.
    pub(crate) fn calm_title(&self) -> &str {
        &self.title
    }

    /// The checklist in `rc`: only the rows in view are drawn, whatever the list's length.
    pub(crate) fn calm_checklist(
        &mut self,
        ui: &mut Ui,
        p: &Pal,
        rc: Rect,
        st: &mut sheet::ListState,
    ) {
        let n = self.entries.len();
        let (entries, checked) = (&self.entries, &self.checked);
        let file = format!("video.{}", self.ext);
        let mut toggle = None;
        let ev = sheet::list(
            ui,
            p,
            rc,
            n,
            32.0,
            st,
            "playlist-calm-rows",
            // i18n: what a screen reader calls the list of a playlist's videos
            crate::i18n::t("Videos"),
            |ui, i, row, _| {
                let e = &entries[i];
                let cy = row.center().y;
                let bx = Rect::from_min_size(pos2(row.left() + 10.0, cy - 8.0), vec2(16.0, 16.0));
                let tick = if checked[i] { Tick::On } else { Tick::Off };
                if sheet::check_box(
                    ui,
                    p,
                    bx,
                    tick,
                    !e.unavailable,
                    Id::unique(("playlist-calm-row", i)),
                    &e.title,
                )
                .clicked()
                {
                    toggle = Some(i);
                }
                let painter = ui.painter().clone();
                let icon = Rect::from_center_size(pos2(bx.right() + 19.0, cy), vec2(17.0, 21.0));
                paint_file_icon(ui, &painter, icon, &file);
                let len = e
                    .duration
                    .map(mdm_tools::playlist::clock)
                    .unwrap_or_default();
                let ink = if e.unavailable { p.ink3 } else { p.ink };
                let len_w = text_width(&painter, &len, 12.0);
                sheet::text_right(&painter, row.right() - 12.0, cy, &len, 12.0, p.ink2);
                let x = icon.right() + 10.0;
                let name = crate::i18n::isolate(&e.title);
                sheet::line(
                    ui,
                    p,
                    x,
                    cy,
                    &name,
                    13.0,
                    ink,
                    row.right() - 24.0 - len_w - x,
                );
            },
        );
        if let Some(i) = ev.space.or(ev.double_clicked) {
            toggle = Some(i);
        }
        if let Some(i) = toggle
            && !self.entries[i].unavailable
        {
            self.checked[i] = !self.checked[i];
            if self.checked[i] {
                self.chosen += 1;
            } else {
                self.chosen -= 1;
            }
        }
    }

    /// Select all, Select none and Stop listing or Load more from `x0`, how many are chosen at
    /// `x1`; their top at `y`.
    pub(crate) fn calm_buttons(&mut self, ui: &mut Ui, p: &Pal, x0: f32, x1: f32, y: f32) {
        let n = self.entries.len();
        // i18n: button in Download video for a playlist: tick every video
        let all_t = crate::i18n::t("Select all");
        // i18n: button in Download video for a playlist: untick every video
        let none_t = crate::i18n::t("Select none");
        let third = if self.listing.is_some() {
            crate::i18n::t("Stop listing")
        } else if self.paged {
            crate::i18n::t("Load more")
        } else {
            crate::i18n::t("List the rest")
        };
        let mut x = x0;
        let mut button = |ui: &mut Ui, label: &str, k: &str| {
            let w = sheet::button_w(ui, label);
            let rc = Rect::from_min_size(pos2(x, y), vec2(w, 26.0));
            x += w + 4.0;
            sheet::button(
                ui,
                p,
                rc,
                label,
                Btn::Ghost,
                true,
                Id::unique(("playlist-calm", k)),
            )
            .clicked()
        };
        let all = button(ui, all_t, "all");
        let none = button(ui, none_t, "none");
        if all || none {
            self.chosen = 0;
            for (c, e) in self.checked.iter_mut().zip(&self.entries) {
                *c = all && !e.unavailable;
                self.chosen += usize::from(*c);
            }
        }
        if self.listing.is_some() {
            if button(ui, third, "third")
                && let Some(l) = self.listing.take()
            {
                l.cancel();
                // Those listed stay, and the listing can go on from there.
                self.more = self.entries.len() < mdm_tools::playlist::MAX_ENTRIES
                    && (self.paged || self.short());
            }
        } else if self.more && button(ui, third, "third") {
            // On from the last one listed (a page stopped part-way goes on from there).
            let next = self.entries.last().map_or(1, |e| e.index + 1);
            self.list_from(next);
        }
        let chosen = crate::i18n::fmt(
            // i18n: in Download video for a playlist: how many videos are ticked, of how many
            crate::i18n::t("{n} of {total} chosen"),
            &[
                ("n", &crate::i18n::integer(self.chosen as u64)),
                ("total", &crate::i18n::integer(n as u64)),
            ],
        );
        sheet::text_right(ui.painter(), x1, y + 13.0, &chosen, 12.5, p.ink3);
    }

    /// The Quality drop-down (where a single video has its File name).
    pub(crate) fn calm_quality(&mut self, ui: &mut Ui, p: &Pal, rc: Rect, merge: bool) {
        let picks = picks(merge);
        let labels: Vec<String> = picks.iter().map(|p| p.label.clone()).collect();
        let pick = self.pick.min(labels.len().saturating_sub(1));
        if let Some(i) = crate::calm_win::select(
            ui,
            p,
            rc,
            Id::unique("playlist-calm-quality"),
            &labels,
            pick,
            true,
            // i18n: label before the quality chosen for all of a playlist's videos
            crate::i18n::t("Quality"),
        ) {
            self.pick = i;
        }
        if let Some(p) = picks.get(self.pick.min(picks.len().saturating_sub(1))) {
            self.ext = p.ext;
            self.sound = p.sound_only();
        }
    }
}
