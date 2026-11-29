//! Batch download in the Calm design (View → Interface → Calm): the address with its `*`, what
//! replaces it (numbers or letters, from, to, the wildcard size), a login, the first, second and
//! last file it gives, and where they go, as Calm rows; Cancel and OK at the bottom right. The
//! state and what OK adds are the classic window's (`Batch`).

use egui::{Id, Rect, Ui, pos2, vec2};

use super::Batch;
use crate::app::calm::{Pal, font, pal};
use crate::calm_sheet::{self as sheet, Btn};
use crate::calm_win;
use crate::dialogs::{Outcome, window};
use crate::winui;

const SIZE: [f32; 2] = [560.0, 532.0];
const ROW: f32 = 38.0;
const IC_BATCH: &str = r#"<rect x="3.5" y="3.5" width="12" height="12" rx="2.5"/><path d="M8.5 20.5h9a3 3 0 0 0 3-3v-9"/><path d="M7 9.5h5"/>"#;

impl Batch {
    pub(super) fn calm_window(
        &mut self,
        ctx: &egui::Context,
        urls: &[url::Url],
        why: Option<&'static str>,
    ) -> Outcome<()> {
        let p = pal();
        let size = [SIZE[0], SIZE[1] + self.calm_extra];
        window(
            ctx,
            "batch",
            "Batch download",
            size,
            false,
            p.bg,
            |ui, o| self.calm_body(ui, o, size, &p, urls, why),
        )
    }

    pub(super) fn leave_calm(&mut self) {
        calm_win::leave(crate::i18n::t("Batch download"), &mut self.calm_merged);
    }

    fn calm_body(
        &mut self,
        ui: &mut Ui,
        o: egui::Pos2,
        size: [f32; 2],
        p: &Pal,
        urls: &[url::Url],
        why: Option<&'static str>,
    ) -> Outcome<()> {
        let title = crate::i18n::t("Batch download");
        let example = crate::i18n::fmt(
            crate::i18n::t("For example:  {address}"),
            &[(
                "address",
                &crate::i18n::ltr("http://www.example.com/pictures/img*.jpg"),
            )],
        );
        let full = calm_win::page(
            ui,
            p,
            title,
            o,
            size,
            &mut self.calm_merged,
            sheet::Tile::Icon("batch", IC_BATCH),
            title,
            &[(example.as_str(), p.ink2)],
            "batch",
        );
        let (x0, x1) = (full.left() + sheet::PAD, full.right() - sheet::PAD);
        let painter = ui.painter().clone();
        let mut y = full.top() + sheet::HEAD_H + 4.0;
        let intro = crate::i18n::t(
            "It's possible to add a group of sequential file names like img001.jpg, img002.jpg, etc.,\nimg100.jpg to MDM download queue. Use the asterisk wildcard for the file name pattern.",
        )
        .replace('\n', " ");
        let g = painter.layout(intro, font(12.5), p.ink3, x1 - x0);
        let intro_h = g.size().y;
        painter.galley(pos2(x0, y), g, p.ink3);
        let extra = (intro_h - 36.0).max(0.0).ceil();
        if extra != self.calm_extra {
            self.calm_extra = extra;
            ui.ctx().request_repaint();
        }
        y += intro_h + 14.0;

        let address_l = crate::i18n::t("Address");
        let replace_l = crate::i18n::t("Replace asterisk to");
        let from_l = crate::i18n::t("From:");
        let first_l = crate::i18n::t("First file:");
        let second_l = crate::i18n::t("Second file:");
        let last_l = crate::i18n::t("Last file:");
        let save_l = crate::i18n::t("Save to:");
        let login_l = crate::i18n::t("Login");
        let lw = sheet::label_w(
            ui,
            &[
                address_l, replace_l, from_l, first_l, second_l, last_l, save_l, login_l,
            ],
        );
        let fx = x0 + lw;

        // ---- the address ------------------------------------------------------------------
        sheet::label(ui, p, x0, y + 15.0, address_l, lw - 8.0);
        let edit = sheet::input(
            ui,
            p,
            Rect::from_min_max(pos2(fx, y), pos2(x1, y + 30.0)),
            &mut self.address,
            true,
            false,
            false,
            Some("http://www.example.com/pictures/img*.jpg"),
            Id::unique("batch-calm-address"),
            address_l,
        );
        if !self.focused && !self.focus_to {
            edit.request_focus();
        }
        y += ROW;

        // ---- numbers or letters, from, to, the wildcard size ------------------------------
        sheet::label(ui, p, x0, y + 15.0, replace_l, lw - 8.0);
        let kinds = [
            crate::i18n::t("Numbers").to_owned(),
            crate::i18n::t("Letters").to_owned(),
        ];
        let seg_rc = Rect::from_min_size(pos2(fx, y + 1.0), vec2(sheet::seg_w(ui, &kinds), 28.0));
        match sheet::seg(
            ui,
            p,
            seg_rc,
            &kinds,
            usize::from(self.letters),
            Id::unique("batch-calm-kind"),
        ) {
            Some(0) if self.letters => {
                self.letters = false;
                self.from = "0".into();
                self.to = "10".into();
            }
            Some(1) if !self.letters => {
                self.letters = true;
                self.from = "a".into();
                self.to = "z".into();
            }
            _ => {}
        }
        y += ROW;
        sheet::label(ui, p, x0, y + 15.0, from_l, lw - 8.0);
        let box_w = 96.0;
        self.calm_spin(
            ui,
            p,
            Rect::from_min_size(pos2(fx, y), vec2(box_w, 30.0)),
            "from",
        );
        let to_l = crate::i18n::t("To:");
        let tx = fx + box_w + 16.0;
        let tw = sheet::line(ui, p, tx, y + 15.0, to_l, 12.5, p.ink3, 80.0);
        let to = self.calm_spin(
            ui,
            p,
            Rect::from_min_size(pos2(tx + tw + 8.0, y), vec2(box_w, 30.0)),
            "to",
        );
        if !self.focused {
            if self.focus_to {
                to.request_focus();
            }
            self.focused = true;
        }
        if self.focus_to && to.has_focus() && ui.ctx().input(|i| i.viewport().focused == Some(true))
        {
            winui::select_all_text(ui.ctx(), to.id, &self.to);
            self.focus_to = false;
        }
        let size_rc = Rect::from_min_size(pos2(x1 - 64.0, y), vec2(64.0, 30.0));
        let sx = tx + tw + 8.0 + box_w + 16.0;
        let size_l = crate::i18n::t("Wildcard size");
        let sw =
            crate::app::calm::text_width(&painter, size_l, 12.5).min(size_rc.left() - 8.0 - sx);
        sheet::line(
            ui,
            p,
            size_rc.left() - 8.0 - sw,
            y + 15.0,
            size_l,
            12.5,
            p.ink3,
            sw,
        );
        self.calm_spin(ui, p, size_rc, "size");
        y += ROW + 6.0;

        // ---- a login ----------------------------------------------------------------------
        sheet::check_row(
            ui,
            p,
            pos2(fx, y),
            &mut self.auth,
            crate::i18n::t("Use authorization"),
            true,
            x1,
            Id::unique("batch-calm-auth"),
        );
        y += 30.0;
        let on = self.auth;
        sheet::label(ui, p, x0, y + 15.0, login_l, lw - 8.0);
        let half = (x1 - fx - 12.0) / 2.0;
        sheet::input(
            ui,
            p,
            Rect::from_min_size(pos2(fx, y), vec2(half, 30.0)),
            &mut self.login,
            on,
            false,
            false,
            Some(login_l),
            Id::unique("batch-calm-login"),
            login_l,
        );
        let password_l = crate::i18n::t("Password");
        sheet::input(
            ui,
            p,
            Rect::from_min_size(pos2(fx + half + 12.0, y), vec2(half, 30.0)),
            &mut self.password,
            on,
            true,
            false,
            Some(password_l),
            Id::unique("batch-calm-password"),
            password_l,
        );
        y += ROW + 8.0;

        // ---- the files it gives -----------------------------------------------------------
        let name = |i: Option<&url::Url>| {
            i.map(|u| mdm_engine::naming::file_name(None, u))
                .unwrap_or_default()
        };
        let card = Rect::from_min_max(pos2(x0, y), pos2(x1, y + 4.0 * 24.0 + 12.0));
        calm_win::list_box(&painter, p, card);
        let mut ry = card.top() + 6.0 + 12.0;
        let more = if urls.len() > 2 {
            crate::i18n::tn(urls.len() as u64, "{n} file", "{n} files")
        } else {
            String::new()
        };
        let last = if urls.len() > 1 {
            name(urls.last())
        } else {
            String::new()
        };
        let rows = [
            (first_l, name(urls.first())),
            (second_l, name(urls.get(1))),
            ("…", more),
            (last_l, last),
        ];
        for (label, value) in rows {
            sheet::line(ui, p, x0 + 12.0, ry, label, 12.5, p.ink3, lw - 20.0);
            sheet::line(ui, p, fx, ry, &value, 13.0, p.ink, x1 - 12.0 - fx);
            ry += 24.0;
        }
        y = card.bottom() + 12.0;

        // ---- where they go ----------------------------------------------------------------
        sheet::label(ui, p, x0, y + 15.0, save_l, lw - 8.0);
        let hint = match &self.one_folder {
            Some(general) => general.clone(),
            None => crate::i18n::t("Each file's category folder").to_owned(),
        };
        sheet::input(
            ui,
            p,
            Rect::from_min_max(pos2(fx, y), pos2(x1 - 38.0, y + 30.0)),
            &mut self.folder,
            true,
            false,
            false,
            Some(&hint),
            Id::unique("batch-calm-folder"),
            save_l,
        );
        if sheet::icon_button(
            ui,
            p,
            Rect::from_min_size(pos2(x1 - 30.0, y + 1.0), vec2(30.0, sheet::BTN_H)),
            "folder",
            crate::app::calm::ic::FOLDER,
            crate::i18n::t("Choose a folder"),
            true,
            Id::unique("batch-calm-browse"),
        )
        .clicked()
        {
            let from = self.folder.clone();
            winui::start_pick(ui.ctx(), "batch-calm-folder", move || {
                rfd::FileDialog::new().set_directory(from).pick_folder()
            });
        }
        if let Some(d) = winui::picked(ui.ctx(), "batch-calm-folder") {
            self.folder = d.display().to_string();
        }

        let valid = !urls.is_empty();
        let top = sheet::footer(ui, p, full);
        let (b, _) = sheet::buttons_right(
            ui,
            p,
            x1,
            top,
            &[
                (crate::i18n::t("OK"), Btn::Primary, valid),
                (crate::i18n::t("Cancel"), Btn::Ghost, true),
            ],
            "batch-calm",
        );
        if let Some(why) = why {
            calm_win::why(ui, p, &b[0], !valid, why);
        }
        if b[1].clicked() || winui::escape_pressed(ui) {
            Outcome::Closed
        } else if valid && (b[0].clicked() || winui::enter_pressed(ui)) {
            Outcome::Done(())
        } else {
            Outcome::Open
        }
    }

    /// From, To or the wildcard size: a number (a letter for From and To with Letters), Up and
    /// Down or its arrows step it.
    fn calm_spin(&mut self, ui: &mut Ui, p: &Pal, rc: Rect, which: &str) -> egui::Response {
        let letters = self.letters && which != "size";
        let (min, max) = if which == "size" {
            (1, 10)
        } else {
            (0, 999_999_999)
        };
        let id = Id::unique(("batch-calm-spin", which.to_owned()));
        let label = match which {
            "from" => crate::i18n::t("From:"),
            "to" => crate::i18n::t("To:"),
            _ => crate::i18n::t("Wildcard size"),
        };
        let value = match which {
            "from" => &mut self.from,
            "to" => &mut self.to,
            _ => &mut self.size,
        };
        if !letters {
            let resp = calm_win::number(ui, p, rc, value, min, max, true, id, label);
            let step = calm_win::arrows(ui, p, rc, id.with("arrows"), true);
            if step != 0 {
                let n = value.parse::<i64>().unwrap_or(min as i64) + i64::from(step);
                *value = n.clamp(min as i64, max as i64).to_string();
            }
            return resp;
        }
        let resp = sheet::input(ui, p, rc, value, true, false, false, None, id, label);
        let step = calm_win::arrows(ui, p, rc, id.with("arrows"), true);
        value.retain(|c| c.is_ascii_alphabetic());
        value.truncate(1);
        let step = if resp.has_focus() {
            winui::keep_keys(ui, &resp, false, true, false);
            if winui::take_key(ui, egui::Key::ArrowUp) {
                1
            } else if winui::take_key(ui, egui::Key::ArrowDown) {
                -1
            } else {
                step
            }
        } else {
            step
        };
        if step != 0 {
            let c = value.chars().next().unwrap_or('a');
            let (lo, hi) = if c.is_ascii_uppercase() {
                (b'A', b'Z')
            } else {
                (b'a', b'z')
            };
            let n = (c as u8 as i32 + step).clamp(lo as i32, hi as i32) as u8;
            *value = (n as char).to_string();
        }
        resp
    }
}
