//! New download in the Calm design (View → Interface → Calm): Download File Info and Enter new
//! address to download drawn as Calm sheets, each still its own window, bound to the same state
//! as the classic windows. Download File Info is the prototype's New download sheet: Save to (the
//! category's folder, or one picked), Name and Start (now, tonight, after the others); the
//! address, description and server are left to Details.

use std::path::Path;

use egui::{Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::{AddUrl, FILE_INFO, FileInfo, NewUrl, Outcome, Start, display_path};
use super::{window, window_nth};
use crate::app::calm::{
    Pal, alpha, bytes, eta, font, ic, line_galley_in, paint_file_icon, paint_icon, pal, text_mid,
    text_width, tip, type_color,
};
use crate::calm_form::{
    self as sheet, CTL_H, Choice, FOOT_H, Header, IC_CHEVRON, IC_PLUS, Kind, ROW_H, Sheet,
    foot_button, medium_w, soft_frame, title_text,
};
use crate::model::Category;
use crate::winui;

/// Download File Info's width and height (the prototype's New download sheet).
const W: f32 = 480.0;
const H: f32 = 287.0;
/// Enter new address's width.
const ADD_W: f32 = 460.0;
/// A row of a switch alone.
const SWITCH_H: f32 = 34.0;
/// The "Download through" row, under Start.
const THROUGH_H: f32 = 42.0;
/// Where the rows' controls start, and their width.
const CTL_X: f32 = 109.0;
const CTL_W: f32 = 350.0;

/// A category's icon in the lists: the Calm sidebar's, in its colour.
pub(super) fn category_icon(p: &Pal, c: Category) -> (&'static str, &'static str, Color32) {
    match c {
        Category::Video => ("cat-video", ic::VIDEO, type_color(p, c)),
        Category::Music => ("cat-music", ic::MUSIC, type_color(p, c)),
        Category::Documents => ("cat-docs", ic::DOCS, type_color(p, c)),
        Category::Compressed => ("cat-zip", ic::ZIP, type_color(p, c)),
        Category::Programs => ("cat-apps", ic::APPS, type_color(p, c)),
        Category::Torrents => ("cat-magnet", ic::MAGNET, p.accent_text),
        Category::General | Category::Custom(_) => ("cat-folder", ic::FOLDER, p.ink2),
    }
}

/// The rows' column: after the widest label.
fn value_x(ui: &Ui, s: &Sheet, labels: &[&str]) -> f32 {
    s.left() + sheet::label_width(ui, labels, 82.0)
}

/// Save As cut before its file name: the folder with its last separator, and the name. A name
/// emptied in the Name box leaves the separator, so the folder stays as it was.
fn split_name(save_as: &str) -> (&str, &str) {
    match save_as.rfind(std::path::is_separator) {
        Some(i) => (&save_as[..=i], &save_as[i + 1..]),
        None => ("", save_as),
    }
}

/// A folder as Save to shows it: its last two parts ("Downloads / Programs").
fn short_folder(dir: &Path) -> String {
    let parts: Vec<String> = dir
        .components()
        .filter_map(|c| match c {
            std::path::Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    if parts.is_empty() {
        return dir.display().to_string();
    }
    parts[parts.len().saturating_sub(2)..].join(" / ")
}

/// A segmented control at `at` (its top left): the choices side by side in a soft track, the
/// one chosen raised. Returns the choice clicked.
fn segmented(ui: &Ui, p: &Pal, at: Pos2, id: Id, labels: &[&str], chosen: usize) -> Option<usize> {
    let painter = ui.painter().clone();
    let widths: Vec<f32> = labels
        .iter()
        .map(|l| text_width(&painter, l, 12.5) + 22.0)
        .collect();
    let track_w = widths.iter().sum::<f32>() + 2.0 * (labels.len() as f32 - 1.0) + 4.0;
    let track = Rect::from_min_size(at, vec2(track_w, 30.1));
    painter.rect_filled(track, CornerRadius::same(8), p.line);
    let mut x = at.x + 2.0;
    let mut clicked = None;
    for (i, (label, w)) in labels.iter().zip(&widths).enumerate() {
        let r = Rect::from_min_size(pos2(x, at.y + 2.0), vec2(*w, 26.1));
        x += w + 2.0;
        let resp = ui.interact(r, id.with(i), Sense::click());
        let on = i == chosen;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, label));
        if on {
            let shadow = egui::epaint::Shadow {
                offset: [0, 1],
                blur: 2,
                spread: 0,
                color: alpha(Color32::BLACK, 0.12),
            };
            painter.add(shadow.as_shape(r, CornerRadius::same(6)));
            painter.rect_filled(r, CornerRadius::same(6), p.bg);
        }
        let ink = if on || resp.hovered() { p.ink } else { p.ink2 };
        let g = line_galley_in(&painter, &[(label, 12.5, ink)], f32::INFINITY, false);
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
                r.expand(1.0),
                CornerRadius::same(7),
                Stroke::new(2.0, p.accent),
                StrokeKind::Outside,
            );
        }
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

impl FileInfo {
    /// The client height the Calm window needs.
    fn calm_height(&self) -> f32 {
        H + if self.through.is_some() {
            THROUGH_H
        } else {
            0.0
        }
    }

    /// The window in the Calm design: the prototype's New download sheet, from the same state
    /// as the classic window. `open_zip` is set when Preview is pressed.
    pub(super) fn calm_window(
        &mut self,
        ctx: &egui::Context,
        zip_state: &Option<Result<(), String>>,
        open_zip: &mut bool,
    ) -> Outcome<Start> {
        let nth = self.nth;
        let size = [W, self.calm_height()];
        let p = pal();
        window_nth(
            ctx,
            FILE_INFO,
            "Download File Info",
            size,
            true,
            p.bg,
            nth,
            |ui, o| self.calm_body(ui, o, size, &p, zip_state, open_zip),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn calm_body(
        &mut self,
        ui: &mut Ui,
        o: Pos2,
        size: [f32; 2],
        p: &Pal,
        zip_state: &Option<Result<(), String>>,
        open_zip: &mut bool,
    ) -> Outcome<Start> {
        let nth = self.nth;
        let title = crate::i18n::os_text(&nth.title("Download File Info"));
        let s = Sheet::of(ui, &title, o, size);
        // The sheet draws its own × where the title bar is merged into it.
        #[cfg(target_os = "macos")]
        if s.merged {
            crate::unix::macos_window_buttons_of(&title, false);
        }
        // A list open as the frame began: Escape and Enter are its own.
        let was_open = sheet::list_open(ui.ctx());
        let o = s.full.min;
        let at = |x: f32, y: f32| pos2(o.x + x, o.y + y);
        let painter = ui.painter().clone();

        // ---- the header: the file, its size and where it comes from, × -------------------
        if s.merged {
            // Its empty part moves the window, as the title bar it stands in for.
            let band = Rect::from_min_size(o, vec2(s.full.width(), 69.0));
            let drag = ui.interact(band, Id::unique(("calm-fi-drag", nth.0)), Sense::drag());
            if drag.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        }
        let (prefix, name) = split_name(&self.save_as);
        let (prefix, name) = (prefix.to_owned(), name.to_owned());
        let host = self.url.host_str().unwrap_or_default().to_owned();
        let shown_name = if name.is_empty() { &host } else { &name };
        paint_file_icon(
            ui,
            &painter,
            Rect::from_min_size(at(23.5, 22.0), vec2(34.3, 40.0)),
            shown_name,
        );
        let close_rc = Rect::from_min_size(at(433.0, 28.2), vec2(26.0, 26.0));
        let tx = o.x + 73.0;
        let tw = if s.merged {
            close_rc.left() - 12.0 - tx
        } else {
            s.full.right() - 21.0 - tx
        };
        title_text(&painter, tx, o.y + 31.2, shown_name, p.ink, tw);
        let (size_text, size_ink) = match &self.info {
            None => ("…".to_owned(), p.ink3),
            Some(Ok(pi)) => (
                pi.size.map_or_else(
                    || crate::i18n::t("unknown").to_owned(),
                    |b| {
                        let (n, u) = bytes(b);
                        format!("{n} {u}")
                    },
                ),
                p.ink2,
            ),
            // Why the look failed, in words (whole on hover, copied on a click).
            Some(Err(reason)) => (reason.text().to_owned(), p.bad),
        };
        let dot = if host.is_empty() { "" } else { " · " };
        let mw = text_mid(
            &painter,
            tx,
            o.y + 52.4,
            &[
                (size_text.as_str(), 12.5, size_ink),
                (dot, 12.5, p.ink2),
                (host.as_str(), 12.5, p.ink2),
            ],
            tw,
            false,
        );
        if matches!(self.info, Some(Err(_))) {
            let rc = Rect::from_min_size(pos2(tx, o.y + 43.4), vec2(mw, 18.0));
            let resp = ui.interact(rc, Id::unique(("calm-fi-failed", nth.0)), Sense::click());
            if resp.hovered() {
                tip(ui, p, rc, &size_text);
            }
            if resp.clicked() {
                ui.ctx().copy_text(size_text.clone());
            }
        }
        let close =
            s.merged && sheet::close_x(ui, p, close_rc, Id::unique(("calm-fi-close", nth.0)));

        // ---- the rows ----------------------------------------------------------------------
        // i18n: Calm Download File Info: label before the folder the file is saved to
        let l_save = crate::i18n::t("Save to");
        // i18n: Calm Download File Info: label before the file's name
        let l_name = crate::i18n::t("Name");
        // i18n: Calm Download File Info: label before when the download starts (Now, Tonight, After others)
        let l_start = crate::i18n::t("Start");
        let lw = CTL_X - 21.0 - 12.0;
        sheet::label(ui, p, o.x + 21.0, o.y + 98.9, l_save, lw);
        sheet::label(ui, p, o.x + 21.0, o.y + 146.7, l_name, lw);
        sheet::label(ui, p, o.x + 21.0, o.y + 192.8, l_start, lw);

        // Save to: the folder (its last two parts); its menu lists the categories (each with
        // its folder), a new category and the system's folder picker.
        let pick_rc = Rect::from_min_size(at(CTL_X, 81.4), vec2(CTL_W, 34.8));
        let pick_id = Id::unique(("calm-fi-save-to", nth.0));
        let pick = ui.interact(pick_rc, pick_id, Sense::click());
        let dir = self
            .dest()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let folder_full = display_path(&dir);
        pick.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::ComboBox,
                true,
                format!("{l_save}: {folder_full}"),
            )
        });
        if winui::take_open_for_shot("category") && !sheet::is_open(ui.ctx(), pick_id) {
            sheet::toggle(ui.ctx(), pick_id);
        }
        let keys = pick.has_focus()
            && ui.input_mut(|i| {
                i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowDown)
                    || i.consume_key(egui::Modifiers::NONE, egui::Key::Space)
            });
        if pick.clicked() || keys {
            sheet::toggle(ui.ctx(), pick_id);
        }
        let menu_open = sheet::is_open(ui.ctx(), pick_id);
        soft_frame(&painter, p, pick_rc, menu_open || pick.has_focus());
        let cy = pick_rc.center().y;
        paint_icon(
            ui,
            &painter,
            "sheet-folder",
            ic::FOLDER,
            p.ink,
            Rect::from_min_size(pos2(pick_rc.left() + 12.0, cy - 8.0), vec2(16.0, 16.0)),
            1.7,
        );
        let chev_x = pick_rc.right() - 16.0;
        let folder_shown = short_folder(&dir);
        text_mid(
            &painter,
            pick_rc.left() + 37.0,
            cy,
            &[(folder_shown.as_str(), 13.0, p.ink)],
            chev_x - 10.0 - (pick_rc.left() + 37.0),
            false,
        );
        // The prototype's "⌄": a small open chevron, low in the box.
        let c = pos2(chev_x - 0.4, cy + 3.7);
        painter.add(egui::Shape::line(
            vec![
                c + vec2(-2.6, -1.5),
                c + vec2(0.0, 1.1),
                c + vec2(2.6, -1.5),
            ],
            Stroke::new(1.2, p.ink3),
        ));
        if pick.hovered() && !menu_open {
            tip(ui, p, pick_rc, &folder_full);
        }
        if menu_open {
            let all = Category::all();
            let mut choices: Vec<Choice> = all
                .iter()
                .map(|c| Choice {
                    label: c.shown(),
                    icon: Some(category_icon(p, *c)),
                })
                .collect();
            choices.push(Choice {
                // i18n: Calm Download File Info: Save to's menu item that opens the window to add a category
                label: crate::i18n::t("New category…").to_owned(),
                icon: Some(("sheet-plus", IC_PLUS, p.ink2)),
            });
            choices.push(Choice {
                // i18n: Calm Download File Info: Save to's menu item that opens the system's folder picker
                label: crate::i18n::t("Choose folder…").to_owned(),
                icon: Some(("cat-folder", ic::FOLDER, p.ink2)),
            });
            let chosen = all.iter().position(|c| *c == self.category);
            // Under the box, raised as far as the window needs to show every item at once.
            let want = choices.len() as f32 * 28.0 + 10.0;
            let top = (pick_rc.bottom() + 4.0)
                .min(s.full.bottom() - 8.0 - want)
                .max(s.full.top() + 8.0);
            let anchor = Rect::from_min_max(
                pos2(pick_rc.left(), top - 4.0 - pick_rc.height()),
                pos2(pick_rc.right(), top - 4.0),
            );
            match sheet::list(ui, p, anchor, pick_id, &choices, chosen, "", pick_rc) {
                Some(i) if i < all.len() => self.set_category(all[i]),
                Some(i) if i == all.len() => self.new_category = true,
                Some(_) => {
                    let title = crate::i18n::t("Choose folder…").to_owned();
                    let from = dir.clone();
                    winui::start_pick(ui.ctx(), &nth.id("file-info-folder"), move || {
                        winui::file_dialog(&title)
                            .set_directory(&from)
                            .pick_folder()
                    });
                }
                None => {}
            }
        }
        if let Some(folder) = winui::picked(ui.ctx(), &nth.id("file-info-folder")) {
            self.set_folder(&folder);
        }

        // Name: the file's name in Save As (its folder is Save to's).
        let name_rc = Rect::from_min_size(at(CTL_X, 128.3), vec2(CTL_W, 36.8));
        let name_id = Id::unique(("calm-fi-name", nth.0));
        let focused = ui.ctx().memory(|m| m.has_focus(name_id));
        soft_frame(&painter, p, name_rc, focused);
        let inner = Rect::from_min_max(
            pos2(name_rc.left() + 13.0, name_rc.top()),
            pos2(name_rc.right() - 12.0, name_rc.bottom()),
        );
        let mut typed = name.clone();
        let edit = egui::TextEdit::singleline(&mut typed)
            .id(name_id)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .font(font(13.0))
            .text_color(p.ink)
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(inner.width());
        let name_box = ui.put(inner, edit);
        winui::name(&name_box, l_name);
        if name_box.changed() {
            self.save_as = format!("{prefix}{typed}");
            self.typed();
        }

        // Start: now, tonight (the main queue, started at night) or after the others queued.
        let starts = [
            // i18n: Calm Download File Info, Start: the download starts at once
            crate::i18n::t("Now"),
            // i18n: Calm Download File Info, Start: the download waits in the main queue, which starts at night
            crate::i18n::t("Tonight"),
            // i18n: Calm Download File Info, Start: the download waits in the main queue after the downloads already there
            crate::i18n::t("After others"),
        ];
        if let Some(i) = segmented(
            ui,
            p,
            at(CTL_X, 177.7),
            Id::unique(("calm-fi-start-when", nth.0)),
            &starts,
            usize::from(self.when),
        ) {
            self.when = i as u8;
        }

        // Through a debrid account (#44): on, the service unlocks the link; off, the address
        // is downloaded directly. Either way it is looked up again.
        if let Some(through) = self.through.clone() {
            let mut on = !self.direct;
            let caption = crate::i18n::fmt(
                crate::i18n::t("Download through {service}"),
                &[("service", &through)],
            );
            let cy = o.y + 213.2 + THROUGH_H / 2.0;
            let sw = Rect::from_min_size(pos2(o.x + CTL_X, cy - 9.5), vec2(32.0, 19.0));
            if sheet::switch(
                ui,
                p,
                sw,
                Id::unique(("calm-fi-through", nth.0)),
                &mut on,
                true,
                &caption,
            ) {
                self.direct = !on;
                self.look_again(ui.ctx());
            }
            text_mid(
                &painter,
                sw.right() + 10.0,
                cy,
                &[(caption.as_str(), 12.5, p.ink)],
                s.full.right() - 21.0 - sw.right() - 10.0,
                false,
            );
        }

        // ---- the foot: the estimate (or Preview, for a ZIP), Cancel, Download -------------
        // Held back while the address or the file's name can't be downloaded to (an empty
        // name, or a folder, made it the profile folder).
        let name_bad = {
            let typed = self.save_as.trim();
            let dest = self.dest();
            let folder = || {
                self.dest_dir
                    .get(
                        &dest,
                        std::time::Duration::from_secs(1),
                        std::time::Duration::from_millis(50),
                        Some(ui.ctx()),
                        |d| d.is_dir(),
                    )
                    .unwrap_or(false)
            };
            typed.is_empty()
                || typed.ends_with(['\\', '/'])
                || dest.file_name().is_none()
                || folder()
        };
        let blocked = if self.url_bad {
            Some(crate::i18n::t("Invalid address"))
        } else if name_bad {
            // i18n: Calm Download File Info: why Download is greyed while the Name box is empty
            Some(crate::i18n::t("Type a name for the file"))
        } else {
            None
        };
        let bottom = s.full.bottom();
        let by = bottom - 53.8;
        let right = s.full.right() - 21.0;
        // i18n: Calm Download File Info: the button that adds the download (and starts it, or queues it, as Start says)
        let download_t = crate::i18n::t("Download");
        let cancel_t = crate::i18n::t("Cancel");
        let dw = medium_w(&painter, download_t, 13.0) + 30.0;
        let cw = medium_w(&painter, cancel_t, 13.0) + 30.0;
        let download_rc = Rect::from_min_size(pos2(right - dw, by), vec2(dw, 32.8));
        let cancel_rc =
            Rect::from_min_size(pos2(download_rc.left() - 8.0 - cw, by), vec2(cw, 32.8));
        let download = foot_button(
            ui,
            p,
            download_rc,
            Id::unique(("calm-fi-start", nth.0)),
            download_t,
            Kind::Primary,
            blocked.is_none(),
            blocked,
        );
        let cancel = foot_button(
            ui,
            p,
            cancel_rc,
            Id::unique(("calm-fi-cancel", nth.0)),
            cancel_t,
            Kind::Ghost,
            true,
            None,
        );
        let mut nx = o.x + 21.0;
        // A ZIP on a server that sends parts: its files to pick (#1775, Zip preview).
        if let Some(state) = zip_state {
            // i18n: verb: Download File Info's button; for a ZIP, it lists the files inside it to pick those to download (#1775)
            let preview_t = crate::i18n::t("Preview");
            let pw = (medium_w(&painter, preview_t, 13.0) + 30.0).ceil();
            let prc = Rect::from_min_size(pos2(nx, by), vec2(pw, 32.8));
            let why = match state {
                Ok(()) => None,
                Err(why) => Some(why.as_str()),
            };
            let preview = foot_button(
                ui,
                p,
                prc,
                Id::unique(("calm-fi-preview", nth.0)),
                preview_t,
                Kind::Normal,
                state.is_ok(),
                why,
            );
            if state.is_ok() && preview.hovered() {
                tip(
                    ui,
                    p,
                    prc,
                    crate::i18n::t("List the files inside the ZIP and pick those to download"),
                );
            }
            if preview.clicked() && state.is_ok() {
                *open_zip = true;
            }
            nx = prc.right() + 10.0;
        }
        let note_w = (cancel_rc.left() - 12.0 - nx).max(10.0);
        let note_cy = bottom - 38.2;
        if let Some(c) = &self.zip_pick {
            // The files picked in Zip preview: their number, where they go on hover.
            let n = crate::i18n::tn(c.files.len() as u64, "{n} file", "{n} files");
            let w = text_mid(
                &painter,
                nx,
                note_cy,
                &[(n.as_str(), 12.0, p.ink3)],
                note_w,
                false,
            );
            let whole = crate::i18n::fmt(
                crate::i18n::t(
                    "Start downloads only the {files} picked in the ZIP ({size}), into {folder}",
                ),
                &[
                    ("files", &n),
                    ("size", &crate::model::size(c.size)),
                    (
                        "folder",
                        &crate::i18n::isolate(&display_path(&self.zip_folder())),
                    ),
                ],
            );
            let rc = Rect::from_min_size(pos2(nx, note_cy - 9.0), vec2(w, 18.0));
            let resp = ui.interact(rc, Id::unique(("calm-fi-zip-pick", nth.0)), Sense::hover());
            if resp.hovered() {
                tip(ui, p, rc, &whole);
            }
        } else {
            // How it will go: the connections per download, and about how long at the speed
            // downloads had lately (once the size is known).
            let mut note = crate::i18n::tn(
                u64::from(self.connections.max(1)),
                "{n} connection",
                "{n} connections",
            );
            if let (Some(size), Some(v)) = (self.size(), self.speed)
                && v > 0.0
            {
                note.push_str(" · ");
                note.push_str(&crate::i18n::fmt(
                    // i18n: Calm Download File Info: how long the download should take; {time} is like "7 min"
                    crate::i18n::t("about {time}"),
                    &[("time", &eta(size as f64 / v))],
                ));
            }
            text_mid(
                &painter,
                nx,
                note_cy,
                &[(note.as_str(), 12.0, p.ink3)],
                note_w,
                false,
            );
        }

        // Escape closes an open list first, then the dialog; Enter does what Start says.
        let open = was_open || sheet::list_open(ui.ctx());
        if close || cancel.clicked() || (!open && winui::escape_pressed(ui)) {
            Outcome::Closed
        } else if blocked.is_some() {
            Outcome::Open
        } else if download.clicked() || (!open && winui::enter_pressed(ui)) {
            Outcome::Done(if self.when == 0 {
                Start::Now
            } else {
                Start::Later
            })
        } else {
            Outcome::Open
        }
    }
}

impl AddUrl {
    fn calm_height(&self) -> f32 {
        Sheet::head_room() + 4.0 + ROW_H + SWITCH_H + 2.0 * ROW_H + 6.0 + FOOT_H
    }

    /// Enter new address to download in the Calm design: the same answers as the classic one.
    pub(super) fn calm_show(&mut self, ctx: &egui::Context) -> Outcome<NewUrl> {
        let size = [ADD_W, self.calm_height()];
        let p = pal();
        window(
            ctx,
            "add-url",
            "Enter new address to download",
            size,
            false,
            p.bg,
            |ui, o| self.calm_body(ui, o, size, &p),
        )
    }

    fn calm_body(&mut self, ui: &mut Ui, o: Pos2, size: [f32; 2], p: &Pal) -> Outcome<NewUrl> {
        let title = crate::i18n::os_text(crate::i18n::t("Enter new address to download"));
        let s = Sheet::of(ui, &title, o, size);
        let was_open = sheet::list_open(ui.ctx());
        // The header: what the window asks for; an error about the address in its place.
        let heading = crate::i18n::t("Enter new address to download");
        let meta = match &self.error {
            Some(e) => (e.as_str(), p.bad),
            None => (
                // i18n: Calm Enter new address to download: the line under the window's heading
                crate::i18n::t("A web or FTP address, or a magnet link"),
                p.ink3,
            ),
        };
        let mut y = s.header(
            ui,
            p,
            Header::Glyph("sheet-link", ic::LINK),
            heading,
            &[meta],
        );

        // i18n: noun: the web address (URL)
        let l_addr = crate::i18n::t("Address");
        // i18n: noun: the user name and password section
        let l_login = crate::i18n::t("Login");
        let l_pass = crate::i18n::t("Password");
        let x = value_x(ui, &s, &[l_addr, l_login, l_pass]);
        let right = s.right();
        let lw = x - s.left() - 8.0;

        // The address, the addresses entered before in its list.
        let cy = y + ROW_H / 2.0;
        sheet::label(ui, p, s.left(), cy, l_addr, lw);
        let addr_rc = Rect::from_min_max(pos2(x, cy - CTL_H / 2.0), pos2(right, cy + CTL_H / 2.0));
        let addr_id = Id::unique("calm-add-url-address");
        let addr = sheet::field(
            ui,
            p,
            addr_rc,
            addr_id,
            &mut self.address,
            "https://",
            true,
            self.error.is_some(),
            false,
            24.0,
        );
        if addr.changed() {
            self.error = None;
        }
        if ui.memory(|m| m.focused().is_none()) {
            addr.request_focus();
        }
        let hist_id = Id::unique("calm-add-url-history");
        let arrow =
            Rect::from_center_size(pos2(addr_rc.right() - 15.0, cy), vec2(24.0, CTL_H - 6.0));
        // i18n: Calm Enter new address to download: tooltip of the arrow that lists the addresses entered before
        let before_t = crate::i18n::t("Addresses entered before");
        if sheet::icon_button(
            ui,
            p,
            arrow,
            hist_id.with("arrow"),
            "sheet-chevron",
            IC_CHEVRON,
            before_t,
            true,
        )
        .clicked()
            || winui::combo_keys(ui, &addr)
        {
            sheet::toggle(ui.ctx(), hist_id);
        }
        let at = self.history.iter().position(|h| *h == self.address.trim());
        if !sheet::is_open(ui.ctx(), hist_id)
            && let Some(i) = winui::history_keys(ui, &addr, self.history.len(), at)
        {
            self.address = self.history[i].clone();
            self.error = None;
        }
        if sheet::is_open(ui.ctx(), hist_id) {
            let shown: Vec<Choice> = self.history.iter().cloned().map(Choice::plain).collect();
            if let Some(i) = sheet::list(
                ui,
                p,
                addr_rc,
                hist_id,
                &shown,
                at,
                crate::i18n::t("No addresses yet"),
                arrow,
            ) {
                self.address = self.history[i].clone();
                self.error = None;
                addr.request_focus();
            }
        }
        y += ROW_H;

        // Use authorization, and the login under it.
        let auth_t = crate::i18n::t("Use authorization");
        let sw = Rect::from_min_size(pos2(x, y + 7.5), vec2(32.0, 19.0));
        sheet::switch(
            ui,
            p,
            sw,
            Id::unique("calm-add-url-auth"),
            &mut self.auth,
            true,
            auth_t,
        );
        text_mid(
            ui.painter(),
            sw.right() + 10.0,
            sw.center().y,
            &[(auth_t, 12.5, p.ink)],
            right - sw.right() - 10.0,
            false,
        );
        y += SWITCH_H;
        for (label, masked) in [(l_login, false), (l_pass, true)] {
            let cy = y + ROW_H / 2.0;
            let ink = if self.auth {
                p.ink3
            } else {
                p.ink3.gamma_multiply(0.6)
            };
            text_mid(ui.painter(), s.left(), cy, &[(label, 12.5, ink)], lw, false);
            let rc = Rect::from_min_max(pos2(x, cy - CTL_H / 2.0), pos2(right, cy + CTL_H / 2.0));
            let v = if masked {
                &mut self.password
            } else {
                &mut self.login
            };
            sheet::field(
                ui,
                p,
                rc,
                Id::unique(("calm-add-url-login", masked)),
                v,
                "",
                self.auth,
                false,
                masked,
                0.0,
            );
            y += ROW_H;
        }

        // The foot: Cancel, OK.
        let by = s.foot_y();
        let ok_t = crate::i18n::t("OK");
        let cancel_t = crate::i18n::t("Cancel");
        let ok_rc = Rect::from_min_size(
            pos2(right - sheet::button_w(ui, ok_t), by),
            vec2(sheet::button_w(ui, ok_t), CTL_H),
        );
        let cancel_rc = Rect::from_min_size(
            pos2(ok_rc.left() - 8.0 - sheet::button_w(ui, cancel_t), by),
            vec2(sheet::button_w(ui, cancel_t), CTL_H),
        );
        let ok = sheet::button(
            ui,
            p,
            ok_rc,
            Id::unique("calm-add-url-ok"),
            ok_t,
            Kind::Primary,
            true,
            None,
        )
        .clicked();
        let cancel = sheet::button(
            ui,
            p,
            cancel_rc,
            Id::unique("calm-add-url-cancel"),
            cancel_t,
            Kind::Ghost,
            true,
            None,
        )
        .clicked();
        let open = was_open || sheet::list_open(ui.ctx());
        if cancel || (!open && winui::escape_pressed(ui)) {
            return Outcome::Closed;
        }
        if ok || (!open && winui::enter_pressed(ui)) {
            match crate::model::parse_address(&self.address) {
                Ok(url) if mdm_engine::supported(&url) || url.scheme() == "magnet" => {
                    return Outcome::Done(NewUrl {
                        url,
                        login: self.typed_login(),
                    });
                }
                _ => self.error = Some(crate::i18n::t("Invalid address").into()),
            }
        }
        Outcome::Open
    }
}
