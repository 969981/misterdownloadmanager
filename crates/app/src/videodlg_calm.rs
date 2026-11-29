//! Download video from a page in the Calm layout (View → Interface → Calm): a header with the
//! video's title, its length and site; the page's address and Look up; what is going on (a
//! helper installing, the page looked up, a note); the qualities as rows with the icon of the
//! file each gives and its size, or a playlist's videos to tick; then Save to, File name,
//! Subtitles, Part and the chapters, and Helpers…, Cancel, Later and Download Now at the bottom.
//! It keeps the classic window's state (`VideoDialog`) and gives the same results; only the
//! drawing is its own.

use egui::{Color32, Id, Pos2, Rect, Ui, pos2, vec2};

use super::{
    JS_RUNTIME_HELP, Tool, VideoDialog, choice_label, choice_size, js_runtime_note,
    part_problem_text, sub_items, tools,
};
use crate::app::calm::{Pal, ic, paint_file_icon, pal, text_width};
use crate::calm_sheet::{self as sheet, Btn};
use crate::calm_win;
use crate::dialogs::{Outcome, window};

/// The window's width, and its height without the row Split into chapters may take.
const W: f32 = 580.0;
const H: f32 = 680.0;
/// The qualities' (or the videos') box.
const LIST_H: f32 = 226.0;
const ROW_H: f32 = 30.0;
/// A row of the form under the list.
const FORM_ROW: f32 = 38.0;
/// A line of the notes under the address.
const NOTE_H: f32 = 22.0;
/// The row Split into chapters takes under Embed chapters when they don't fit side by side.
const SPLIT_ROW: f32 = 26.0;

/// What only the Calm layout keeps between frames.
#[derive(Default)]
pub(super) struct View {
    pub(super) list: sheet::ListState,
    playlist: sheet::ListState,
    /// The window's title bar is merged into the page (macOS).
    merged: bool,
    /// Split into chapters has a row of its own (measured as it is drawn).
    split_wraps: bool,
}

/// A line of the notes under the address: its words, their colour, a failure's mark, and a
/// link after them.
struct Note {
    text: String,
    ink: Color32,
    fail: bool,
    spin: bool,
    link: bool,
}

impl VideoDialog {
    fn calm_size(&self) -> [f32; 2] {
        let split = if self.calm_view.split_wraps {
            SPLIT_ROW
        } else {
            0.0
        };
        // The Sound row (#1961) while the video's sound comes in several languages, and the
        // cover's row (#1962) under the chapters.
        let sound = if self.sound_row() > 0.0 {
            FORM_ROW
        } else {
            0.0
        };
        [W, H + split + sound + SPLIT_ROW]
    }

    /// The window in the Calm layout: `Done(())` on Download Now or Later, as the classic one's.
    pub(super) fn calm_window(
        &mut self,
        ctx: &egui::Context,
        rt: &tokio::runtime::Handle,
    ) -> Outcome<()> {
        let p = pal();
        let size = self.calm_size();
        window(
            ctx,
            "video-page",
            "Download video from a page",
            size,
            false,
            p.bg,
            |ui, o| self.calm_body(ui, o, size, &p, rt),
        )
    }

    /// The classic window again after the Calm one: its title bar back.
    pub(super) fn leave_calm(&mut self) {
        calm_win::leave(
            crate::i18n::t("Download video from a page"),
            &mut self.calm_view.merged,
        );
    }

    fn calm_body(
        &mut self,
        ui: &mut Ui,
        o: Pos2,
        size: [f32; 2],
        p: &Pal,
        rt: &tokio::runtime::Handle,
    ) -> Outcome<()> {
        let was_open = calm_win::list_open(ui.ctx());
        let (dir, ytdlp, ffmpeg) = self.tools.get_or_insert_with(tools).clone();
        if let Some(list) = &mut self.list {
            list.calm_take(ui.ctx());
        }
        let busy = self.lookup.is_some() || self.install.is_some();
        let installing = self.install.as_ref().map(|(t, _)| *t);
        let runtime_note =
            self.error.is_none() && self.video.as_ref().is_some_and(|(v, _)| v.needs_js_runtime);
        let offer = self.offer(&dir, &ytdlp, &ffmpeg, runtime_note);
        let merge_note = self
            .video
            .as_ref()
            .filter(|(v, _)| ffmpeg.is_none() && mdm_tools::resolve::needs_merging(v))
            .and(offer.as_ref())
            .map(|(_, _, msg)| *msg);

        // ---- the header: the video (or the list), its length and site --------------------
        let host = url::Url::parse(self.page.trim())
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_default();
        let window_t = crate::i18n::t("Download video from a page");
        let (title, what) = if let Some((v, _)) = &self.video {
            let len = v
                .duration
                .filter(|d| *d >= 1.0)
                .map(mdm_tools::playlist::clock);
            let what = match len {
                Some(l) if !host.is_empty() => format!("{l}  ·  {host}"),
                Some(l) => l,
                None => host.clone(),
            };
            (v.title.clone(), what)
        } else if let Some(list) = &self.list {
            let t = list.calm_title().trim();
            let title = if t.is_empty() { window_t } else { t };
            (title.to_owned(), host.clone())
        } else if host.is_empty() {
            (
                window_t.to_owned(),
                // i18n: Calm Download video: the line under its title before a page is looked up
                crate::i18n::t("Paste a video page’s address, then look it up").to_owned(),
            )
        } else {
            (window_t.to_owned(), host.clone())
        };
        let full = calm_win::page(
            ui,
            p,
            window_t,
            o,
            size,
            &mut self.calm_view.merged,
            sheet::Tile::Icon("video", ic::VIDEO),
            &title,
            &[(what.as_str(), p.ink2)],
            "video-page",
        );
        let (x0, x1) = (full.left() + sheet::PAD, full.right() - sheet::PAD);

        // ---- the labels' column -----------------------------------------------------------
        let page_l = crate::i18n::t("Page address");
        let save_l = crate::i18n::t("Save to");
        let name_l = if self.list.is_some() {
            crate::i18n::t("Quality")
        } else {
            crate::i18n::t("File name")
        };
        let subs_l = crate::i18n::t("Subtitles");
        let part_l = crate::i18n::t("Part");
        // i18n: Download video: label before the list of the languages the video's sound comes in
        let sound_l = crate::i18n::t("Sound");
        let lw = sheet::label_w(ui, &[page_l, save_l, name_l, subs_l, part_l, sound_l]);
        let fx = x0 + lw;

        // ---- the page's address and Look up -----------------------------------------------
        let mut y = full.top() + sheet::HEAD_H + 8.0;
        sheet::label(ui, p, x0, y + 15.0, page_l, lw - 8.0);
        let look_t = crate::i18n::t("Look up");
        let look_w = sheet::button_w(ui, look_t).max(84.0);
        let look_rc = Rect::from_min_size(pos2(x1 - look_w, y + 1.0), vec2(look_w, sheet::BTN_H));
        let edit = sheet::input(
            ui,
            p,
            Rect::from_min_max(pos2(fx, y), pos2(look_rc.left() - 8.0, y + 30.0)),
            &mut self.page,
            true,
            false,
            false,
            None,
            Id::unique("video-calm-page"),
            page_l,
        );
        if !self.focused {
            edit.request_focus();
            self.focused = true;
        }
        let page_ok =
            url::Url::parse(self.page.trim()).is_ok_and(|u| matches!(u.scheme(), "http" | "https"));
        let can_look = page_ok && !busy && ytdlp.is_some();
        let fresh = self.video.is_none() && self.list.is_none();
        let look = sheet::button(
            ui,
            p,
            look_rc,
            look_t,
            if fresh { Btn::Primary } else { Btn::Normal },
            can_look,
            Id::unique("video-calm-look"),
        )
        .clicked()
            || (edit.has_focus()
                && can_look
                && crate::winui::enter_pressed(ui)
                && crate::winui::take_key(ui, egui::Key::Enter));
        let look = look || (can_look && std::mem::take(&mut self.auto_look));
        if look
            && can_look
            && let Some(tool) = &ytdlp
        {
            self.start_look_up(tool, ui.ctx(), rt);
        }
        y += 40.0;

        // ---- the notes: what is going on, what went wrong ----------------------------------
        let mut notes: Vec<Note> = Vec::new();
        let note = |text: &str, ink: Color32| Note {
            text: text.to_owned(),
            ink,
            fail: false,
            spin: false,
            link: false,
        };
        if let Some(t) = installing {
            let msg = match t {
                Tool::YtDlp => crate::i18n::t("Downloading and verifying yt-dlp..."),
                Tool::Ffmpeg => crate::i18n::t("Downloading and verifying ffmpeg (about 80 MB)..."),
                Tool::JsRuntime => {
                    crate::i18n::t("Downloading and verifying Node.js (40 to 60 MB)...")
                }
            };
            notes.push(Note {
                spin: true,
                ..note(msg, p.ink2)
            });
        } else if self.lookup.is_some() {
            notes.push(Note {
                spin: true,
                ..note(crate::i18n::t("Looking the page up..."), p.ink2)
            });
        } else if let Some(list) = &self.list {
            let (status, listing) = list.calm_status();
            notes.push(Note {
                spin: listing,
                ..note(&status, p.ink2)
            });
        } else if runtime_note {
            notes.push(Note {
                fail: true,
                link: true,
                ..note(js_runtime_note(), p.bad)
            });
        } else if let Some(msg) = merge_note {
            notes.push(note(msg, p.ink3));
        } else if self.video.is_none()
            && let Some((_, _, msg)) = offer
        {
            notes.push(note(msg, p.ink3));
        }
        let install_at = offer
            .as_ref()
            .filter(|(_, label, _)| !label.is_empty() && installing.is_none())
            .map(|(tool, label, _)| (*tool, crate::i18n::t(label)));
        // Without choices, what went wrong is said in their box, wrapped.
        let error_in_list = self.video.is_none() && self.list.is_none();
        if let Some(e) = self.error.as_ref().filter(|_| !error_in_list) {
            notes.push(Note {
                fail: true,
                ..note(e, p.bad)
            });
        } else if let Some((text, error)) = self.list.as_ref().and_then(|l| l.calm_note()) {
            notes.push(Note {
                fail: error,
                ..note(&text, if error { p.bad } else { p.ink3 })
            });
        } else if !runtime_note
            && self
                .video
                .as_ref()
                .and_then(|(_, c)| c.get(self.chosen))
                .is_some_and(|c| c.selector == mdm_tools::resolve::FLAC)
        {
            notes.push(note(
                crate::i18n::t(
                    "FLAC keeps the sound exactly, but it can't add quality the site's sound doesn't have: the file is only bigger.",
                ),
                p.ink3,
            ));
        }
        // The Install button at the first line's end (a line of its own when there is none).
        if install_at.is_some() && notes.is_empty() {
            notes.push(note("", p.ink3));
        }
        for (k, n) in notes.iter().enumerate() {
            let cy = y + NOTE_H / 2.0;
            let mut right = x1;
            if k == 0
                && let Some((tool, label)) = install_at
            {
                let w = sheet::button_w(ui, label);
                let rc = Rect::from_min_size(pos2(x1 - w, cy - 13.0), vec2(w, 26.0));
                right = rc.left() - 10.0;
                if sheet::button(
                    ui,
                    p,
                    rc,
                    label,
                    Btn::Normal,
                    true,
                    Id::unique("video-calm-install"),
                )
                .clicked()
                    && let Some(dir) = dir.clone()
                {
                    self.install(tool, dir, rt, ui.ctx());
                }
            }
            let mut x = x0;
            if n.spin {
                sheet::spinner(ui, p, pos2(x + 6.0, cy), 5.5);
                x += 20.0;
            } else if n.fail {
                x = calm_win::fail_mark(ui.painter(), p, x, cy);
            }
            if n.text.is_empty() {
                continue;
            }
            // i18n: link after the note that YouTube needs a JavaScript runtime: opens the help page that says how to install Node.js or Deno
            let link_t = crate::i18n::t("How to install one");
            let link_room = if n.link {
                calm_win::link_w(ui, link_t) + 10.0
            } else {
                0.0
            };
            let w = sheet::line(ui, p, x, cy, &n.text, 12.5, n.ink, right - x - link_room);
            if n.link
                && calm_win::link(
                    ui,
                    p,
                    x + w + 8.0,
                    cy,
                    link_t,
                    Id::unique("video-calm-runtime"),
                )
            {
                crate::help::open_page(JS_RUNTIME_HELP);
            }
            y += NOTE_H;
        }
        if !notes.is_empty() {
            y += 6.0;
        }

        // ---- the qualities, or the playlist's videos --------------------------------------
        let list_bottom = full.top() + sheet::HEAD_H + 8.0 + 40.0 + LIST_H + 2.0 * NOTE_H + 6.0;
        if self.list.is_some() {
            let rc = Rect::from_min_max(pos2(x0, y), pos2(x1, list_bottom - 36.0));
            calm_win::list_box(ui.painter(), p, rc);
            let mut st = std::mem::take(&mut self.calm_view.playlist);
            if let Some(list) = &mut self.list {
                list.calm_checklist(ui, p, rc.shrink(4.0), &mut st);
                list.calm_buttons(ui, p, x0, x1, list_bottom - 28.0);
            }
            self.calm_view.playlist = st;
        } else {
            let rc = Rect::from_min_max(pos2(x0, y), pos2(x1, list_bottom));
            calm_win::list_box(ui.painter(), p, rc);
            self.calm_choices(ui, p, rc.shrink(4.0));
            if let Some(e) = self.error.as_ref().filter(|_| error_in_list) {
                let painter = ui.painter().clone();
                let x = calm_win::fail_mark(&painter, p, rc.left() + 14.0, rc.top() + 22.0);
                let g = painter.layout(
                    e.clone(),
                    crate::app::calm::font(12.5),
                    p.bad,
                    rc.right() - 14.0 - x,
                );
                painter.galley(pos2(x, rc.top() + 13.0), g, p.bad);
            }
        }

        // ---- Save to, File name or Quality, Subtitles, Part, the chapters ------------------
        let mut y = list_bottom + 14.0;
        sheet::label(ui, p, x0, y + 15.0, save_l, lw - 8.0);
        let no_folder = self.folder.trim().is_empty();
        sheet::input(
            ui,
            p,
            Rect::from_min_max(pos2(fx, y), pos2(x1 - 38.0, y + 30.0)),
            &mut self.folder,
            true,
            false,
            no_folder,
            None,
            Id::unique("video-calm-folder"),
            save_l,
        );
        if sheet::icon_button(
            ui,
            p,
            Rect::from_min_size(pos2(x1 - 30.0, y + 1.0), vec2(30.0, sheet::BTN_H)),
            "folder",
            ic::FOLDER,
            crate::i18n::t("Choose a folder"),
            true,
            Id::unique("video-calm-browse"),
        )
        .clicked()
        {
            let from = self.folder.clone();
            crate::winui::start_pick(ui.ctx(), "video-folder", move || {
                rfd::FileDialog::new().set_directory(from).pick_folder()
            });
        }
        if let Some(d) = crate::winui::picked(ui.ctx(), "video-folder") {
            self.folder = d.display().to_string();
        }
        y += FORM_ROW;
        sheet::label(ui, p, x0, y + 15.0, name_l, lw - 8.0);
        let row = Rect::from_min_max(pos2(fx, y), pos2(x1, y + 30.0));
        if let Some(list) = &mut self.list {
            list.calm_quality(ui, p, row, ffmpeg.is_some());
        } else {
            sheet::input(
                ui,
                p,
                row,
                &mut self.name,
                true,
                false,
                false,
                None,
                Id::unique("video-calm-name"),
                name_l,
            );
        }
        y += FORM_ROW;
        if self.sound_row() > 0.0 {
            sheet::label(ui, p, x0, y + 15.0, sound_l, lw - 8.0);
            let items: Vec<String> = self
                .sound_langs
                .iter()
                .map(|l| super::sound_language_name(&l.code, l.original))
                .collect();
            let pick = self.sound_pick.min(items.len().saturating_sub(1));
            if let Some(i) = calm_win::select(
                ui,
                p,
                Rect::from_min_size(pos2(fx, y), vec2((x1 - fx).min(280.0), 30.0)),
                Id::unique("video-calm-sound"),
                &items,
                pick,
                true,
                sound_l,
            ) {
                self.choose_sound(i);
            }
            y += FORM_ROW;
        }
        sheet::label(ui, p, x0, y + 15.0, subs_l, lw - 8.0);
        if self.list.is_none() {
            self.calm_subtitles(ui, p, fx, x1, y, ffmpeg.is_some());
        } else {
            // A playlist's videos are saved without subtitles: the list stays greyed.
            calm_win::select(
                ui,
                p,
                Rect::from_min_size(pos2(fx, y), vec2(220.0, 30.0)),
                Id::unique("video-calm-subs"),
                &sub_items(&[], false),
                0,
                false,
                subs_l,
            );
        }
        y += FORM_ROW;
        sheet::label(ui, p, x0, y + 15.0, part_l, lw - 8.0);
        self.calm_part(ui, p, fx, x1, y, ffmpeg.is_some());
        y += FORM_ROW + 26.0;
        self.calm_chapters(ui, p, fx, x1, y, ffmpeg.is_some());
        let cover_y = y
            + SPLIT_ROW
            + if self.calm_view.split_wraps {
                SPLIT_ROW
            } else {
                0.0
            };
        self.calm_cover(ui, p, fx, x1, cover_y, ffmpeg.is_some());

        // ---- the foot: Helpers… at the left; Cancel, Later, Download Now ------------------
        let top = sheet::footer(ui, p, full);
        let stale =
            (self.video.is_some() || self.list.is_some()) && self.page.trim() != self.looked_up;
        let listing = self.list.as_ref().is_some_and(|l| l.listing());
        let chosen = match &self.list {
            Some(l) => l.chosen() > 0 && !listing,
            None => {
                self.video.as_ref().is_some_and(|(_, c)| !c.is_empty())
                    && !self.name.trim().is_empty()
            }
        };
        let part_problem = self.part().err();
        let ready = chosen && !busy && !stale && part_problem.is_none();
        let helpers_t = crate::i18n::t("Helpers...");
        let helpers_rc = Rect::from_min_size(
            pos2(x0, top),
            vec2(sheet::button_w(ui, helpers_t), sheet::BTN_H),
        );
        if sheet::button(
            ui,
            p,
            helpers_rc,
            helpers_t,
            Btn::Ghost,
            true,
            Id::unique("video-calm-helpers"),
        )
        .clicked()
        {
            self.open_helpers();
        }
        let (b, _) = sheet::buttons_right(
            ui,
            p,
            x1,
            top,
            &[
                (crate::i18n::t("Download Now"), Btn::Primary, ready),
                (crate::i18n::t("Later"), Btn::Normal, ready),
                (crate::i18n::t("Cancel"), Btn::Ghost, true),
            ],
            "video-calm",
        );
        calm_win::why(ui, p, &b[0], stale, "Look up the new address first");
        calm_win::why(
            ui,
            p,
            &b[0],
            listing && !stale,
            "Wait for the list, or stop listing",
        );
        if let Some(problem) = part_problem
            && chosen
            && !busy
            && !stale
        {
            calm_win::why(ui, p, &b[0], true, part_problem_text(problem));
        }
        let open = was_open || calm_win::list_open(ui.ctx());
        let now = b[0].clicked() || (ready && !open && crate::winui::enter_pressed(ui));
        let later = b[1].clicked();
        let asking = self.list.as_ref().is_some_and(|l| l.asking());
        if b[2].clicked() || (!open && crate::winui::escape_pressed(ui) && !asking) {
            return Outcome::Closed;
        }
        if ready && (now || later) {
            if let Some(list) = &mut self.list
                && list.ask(now)
            {
                return Outcome::Open;
            }
            self.start_now = Some(now);
            return Outcome::Done(());
        }
        if let Some(now) = self.confirmed.take()
            && ready
        {
            self.start_now = Some(now);
            return Outcome::Done(());
        }
        Outcome::Open
    }

    /// The qualities: the icon of the file each gives, the format, and its size at the end.
    fn calm_choices(&mut self, ui: &mut Ui, p: &Pal, rc: Rect) {
        let choices = self.video.as_ref().map_or(&[][..], |(_, c)| c.as_slice());
        let n = choices.len();
        let mut st = std::mem::take(&mut self.calm_view.list);
        st.selected = Some(self.chosen).filter(|c| *c < n);
        let before = st.selected;
        let ev = sheet::list(
            ui,
            p,
            rc,
            n,
            ROW_H,
            &mut st,
            "video-calm-choices",
            // i18n: what a screen reader calls the list of a video's formats (1080p, 720p, audio only…)
            crate::i18n::t("Quality"),
            |ui, i, row, _| {
                let c = &choices[i];
                let cy = row.center().y;
                let painter = ui.painter().clone();
                let icon = Rect::from_center_size(pos2(row.left() + 18.0, cy), vec2(17.0, 21.0));
                paint_file_icon(ui, &painter, icon, &format!("video.{}", c.ext));
                let (size, _) = choice_size(c);
                let size_w = text_width(&painter, &size, 12.5);
                sheet::text_right(&painter, row.right() - 12.0, cy, &size, 12.5, p.ink2);
                let x = icon.right() + 11.0;
                let label = choice_label(&c.label);
                sheet::line(
                    ui,
                    p,
                    x,
                    cy,
                    &label,
                    13.0,
                    p.ink,
                    row.right() - 24.0 - size_w - x,
                );
            },
        );
        if ev.focused
            && let Some(i) =
                crate::winui::typed_match(ui, Id::unique("video-calm-typed"), n, st.selected, |i| {
                    choices[i].label.clone()
                })
        {
            st.reveal(i);
        }
        let after = st.selected;
        self.calm_view.list = st;
        if after != before
            && let Some(i) = after.filter(|i| *i < n)
        {
            self.chosen = i;
            self.name_from_choice();
        }
    }

    /// Subtitles: the languages in a drop-down list, and Put them into the video after it.
    fn calm_subtitles(&mut self, ui: &mut Ui, p: &Pal, fx: f32, x1: f32, y: f32, ffmpeg: bool) {
        let choice = self
            .video
            .as_ref()
            .and_then(|(_, c)| c.get(self.chosen))
            .cloned();
        let audio = choice.as_ref().is_some_and(mdm_tools::resolve::is_audio);
        let on = !self.subs.is_empty() && !audio && !self.part_on;
        let items = sub_items(&self.subs, self.video.is_some());
        let pick = if on { self.sub_pick } else { 0 };
        let sel = Rect::from_min_size(pos2(fx, y), vec2(220.0, 30.0));
        if let Some(i) = calm_win::select(
            ui,
            p,
            sel,
            Id::unique("video-calm-subs"),
            &items,
            pick.min(items.len().saturating_sub(1)),
            on,
            crate::i18n::t("Subtitles"),
        ) {
            self.sub_pick = i;
        }
        let chosen = on && self.sub_pick > 0;
        let holds = choice
            .as_ref()
            .is_some_and(mdm_tools::resolve::holds_subtitles);
        let can = chosen && ffmpeg && holds;
        let mut embed = self.embed && can;
        let resp = sheet::check_row(
            ui,
            p,
            pos2(sel.right() + 16.0, y + 7.0),
            &mut embed,
            crate::i18n::t("Put them into the video"),
            can,
            x1,
            Id::unique("video-calm-embed"),
        );
        calm_win::why(ui, p, &resp, chosen && !ffmpeg, "This needs ffmpeg");
        calm_win::why(
            ui,
            p,
            &resp,
            chosen && ffmpeg && !holds,
            "Only MP4 and MKV videos can hold subtitles",
        );
        if can {
            self.embed = embed;
        }
    }

    /// Part: Only a part, from and to, its size about; quick or exact under it.
    fn calm_part(&mut self, ui: &mut Ui, p: &Pal, fx: f32, x1: f32, y: f32, ffmpeg: bool) {
        let painter = ui.painter().clone();
        let duration = self.video.as_ref().and_then(|(v, _)| v.duration);
        let length = mdm_tools::part::length(duration);
        let hours = length.is_some_and(|l| l >= 3600);
        let looked = self.video.as_ref().is_some_and(|(_, c)| !c.is_empty());
        let can = ffmpeg && self.list.is_none() && looked && length.is_some();
        let only_t = crate::i18n::t("Only a part");
        let mut on = self.part_on && can;
        let tick = sheet::check_row(
            ui,
            p,
            pos2(fx, y + 7.0),
            &mut on,
            only_t,
            can,
            x1,
            Id::unique("video-calm-part"),
        );
        calm_win::why(ui, p, &tick, !ffmpeg, "This needs ffmpeg");
        calm_win::why(
            ui,
            p,
            &tick,
            ffmpeg && self.list.is_some(),
            "A playlist's videos are downloaded whole",
        );
        calm_win::why(
            ui,
            p,
            &tick,
            ffmpeg && self.list.is_none() && looked && length.is_none(),
            "The site doesn't say how long this video is",
        );
        if can && on != self.part_on {
            self.part_on = on;
        }
        let active = can && self.part_on;
        let problem = if active { self.part().err() } else { None };
        use mdm_tools::part::Problem;
        let from_ok = !matches!(problem, Some(Problem::NotATime))
            || mdm_tools::part::parse_time(&self.part_from).is_some();
        let to_ok = match problem {
            Some(Problem::NotATime) => mdm_tools::part::parse_time(&self.part_to).is_some(),
            Some(Problem::Backwards | Problem::PastEnd(_)) => false,
            _ => true,
        };
        // "from {from} to {to}": the words and the boxes in the order the translation has them.
        let template = crate::i18n::t("from {from} to {to}");
        let names = crate::winui::sentence_names(template, &["from", "to"]);
        let mut x = fx + 25.0 + text_width(&painter, only_t, 13.0) + 14.0;
        let ink = if active { p.ink2 } else { p.ink3 };
        let cy = y + 15.0;
        let mut rest = template;
        let mut boxes: Vec<Rect> = Vec::new();
        while !rest.is_empty() {
            let next = ["{from}", "{to}"]
                .iter()
                .filter_map(|k| rest.find(k).map(|i| (i, *k)))
                .min();
            let (words, key) = match next {
                Some((i, k)) => (&rest[..i], Some(k)),
                None => (rest, None),
            };
            let words = words.trim();
            if !words.is_empty() {
                x += sheet::line(ui, p, x, cy, words, 12.5, ink, x1 - x) + 7.0;
            }
            let Some(k) = key else { break };
            let rc = Rect::from_min_size(pos2(x, y), vec2(70.0, 30.0));
            let (value, ok, name, id) = if k == "{from}" {
                (&mut self.part_from, from_ok, &names[0], "video-calm-from")
            } else {
                (&mut self.part_to, to_ok, &names[1], "video-calm-to")
            };
            calm_win::time_field(
                ui,
                p,
                rc,
                value,
                length,
                hours,
                active,
                ok && problem != Some(Problem::Whole),
                Id::unique(id),
                name,
            );
            boxes.push(rc);
            x = rc.right() + 7.0;
            rest = &rest[rest.find(k).map_or(rest.len(), |i| i + k.len())..];
        }
        if let (true, Ok(Some(part))) = (active, self.part())
            && let Some(c) = self.video.as_ref().and_then(|(_, c)| c.get(self.chosen))
            && let Some(bytes) = part.estimate(c.size, duration)
        {
            let size = crate::dialogs::dialog_size(bytes);
            let about = crate::i18n::fmt(crate::i18n::t("about {size}"), &[("size", &size)]);
            let ends = boxes.iter().map(|b| b.right()).fold(x, f32::max);
            sheet::line(ui, p, ends + 3.0, cy, &about, 12.5, p.ink3, x1 - ends - 3.0);
        }
        // Quick or exact, under the box's caption.
        let ry = y + FORM_ROW - 2.0;
        let qx = fx + 25.0;
        let quick_t = crate::i18n::t("Quick cut, at keyframes");
        let exact_t = crate::i18n::t("Exact cut, encoded again");
        let exact_x = qx + 25.0 + text_width(&painter, quick_t, 13.0) + 22.0;
        let quick = calm_win::radio(
            ui,
            p,
            pos2(qx, ry),
            !self.part_exact,
            quick_t,
            active,
            exact_x - 8.0,
            Id::unique("video-calm-quick"),
        );
        if quick.hovered() {
            crate::app::calm::tip(
                ui,
                p,
                quick.rect,
                crate::i18n::t(
                    "Fast: the streams are copied as they are, so the part may start a little before From",
                ),
            );
        }
        if quick.clicked() && active {
            self.part_exact = false;
        }
        let exact = calm_win::radio(
            ui,
            p,
            pos2(exact_x, ry),
            self.part_exact,
            exact_t,
            active,
            x1,
            Id::unique("video-calm-exact"),
        );
        if exact.hovered() {
            crate::app::calm::tip(
                ui,
                p,
                exact.rect,
                crate::i18n::t(
                    "Starts and ends exactly at From and To: ffmpeg encodes the part again, which takes longer",
                ),
            );
        }
        if exact.clicked() && active {
            self.part_exact = true;
        }
        if active && let Some(i) = crate::winui::radio_keys(ui, &[quick, exact]) {
            self.part_exact = i == 1;
        }
        // File name says the part while it holds the name MDM gave.
        self.name_for_part();
    }

    /// Embed chapters, and Split into chapters after it (on a row of its own when they don't
    /// fit side by side in this language).
    fn calm_chapters(&mut self, ui: &mut Ui, p: &Pal, fx: f32, x1: f32, y: f32, ffmpeg: bool) {
        let converts = match &self.list {
            Some(list) => list.converts(),
            None => self
                .video
                .as_ref()
                .and_then(|(_, c)| c.get(self.chosen))
                .is_some_and(|c| mdm_tools::resolve::audio_conversion(&c.selector).is_some()),
        };
        let part = self.part_on && self.list.is_none();
        let can = ffmpeg && !converts && !part;
        let mut on = self.chapters && can;
        let embed_t = crate::i18n::t("Embed chapters");
        let resp = sheet::check_row(
            ui,
            p,
            pos2(fx, y + 7.0),
            &mut on,
            embed_t,
            can,
            x1,
            Id::unique("video-calm-chapters"),
        );
        calm_win::why(ui, p, &resp, !ffmpeg, "This needs ffmpeg");
        calm_win::why(
            ui,
            p,
            &resp,
            ffmpeg && converts,
            "MP3, Opus and FLAC files are saved without chapters",
        );
        calm_win::why(
            ui,
            p,
            &resp,
            ffmpeg && !converts && part,
            "A part is saved without the video's chapters and subtitles",
        );
        if can {
            self.chapters = on;
        }
        let can_split = ffmpeg && !part;
        let mut split_on = self.split_chapters && can_split;
        let split_t = crate::i18n::t("Split into chapters");
        let painter = ui.painter().clone();
        let beside = fx + 25.0 + text_width(&painter, embed_t, 13.0) + 24.0;
        let needs = 25.0 + text_width(&painter, split_t, 13.0);
        let wraps = beside + needs > x1;
        if wraps != self.calm_view.split_wraps {
            self.calm_view.split_wraps = wraps;
            ui.ctx().request_repaint();
        }
        let at = if wraps {
            pos2(fx, y + 7.0 + SPLIT_ROW)
        } else {
            pos2(beside, y + 7.0)
        };
        let split = sheet::check_row(
            ui,
            p,
            at,
            &mut split_on,
            split_t,
            can_split,
            x1,
            Id::unique("video-calm-split"),
        );
        calm_win::why(ui, p, &split, !ffmpeg, "This needs ffmpeg");
        calm_win::why(
            ui,
            p,
            &split,
            ffmpeg && part,
            "A part is saved without the video's chapters and subtitles",
        );
        if can_split {
            self.split_chapters = split_on;
        }
    }

    /// The video's thumbnail as an audio file's cover (#1962), under the chapters: greyed for a
    /// video, without ffmpeg and for a WebM, as in the classic layout.
    fn calm_cover(&mut self, ui: &mut Ui, p: &Pal, fx: f32, x1: f32, y: f32, ffmpeg: bool) {
        let (sound, holds) = match &self.list {
            Some(list) => (
                list.sound_only(),
                mdm_tools::cover::holds_cover(list.sound_ext()),
            ),
            None => self
                .video
                .as_ref()
                .and_then(|(_, c)| c.get(self.chosen))
                .map_or((false, false), |c| {
                    (
                        mdm_tools::resolve::is_audio(c),
                        mdm_tools::cover::holds_cover(&c.ext),
                    )
                }),
        };
        let can = ffmpeg && sound && holds;
        let mut on = self.cover && can;
        let resp = sheet::check_row(
            ui,
            p,
            pos2(fx, y + 7.0),
            &mut on,
            crate::i18n::t("Put the video's thumbnail in the audio file as its cover"),
            can,
            x1,
            Id::unique("video-calm-cover"),
        );
        calm_win::why(ui, p, &resp, !ffmpeg, "This needs ffmpeg");
        calm_win::why(
            ui,
            p,
            &resp,
            ffmpeg && !sound,
            "Only an audio file gets a cover: a video is saved as it is",
        );
        calm_win::why(
            ui,
            p,
            &resp,
            ffmpeg && sound && !holds,
            "A WebM file can't hold a cover: choose M4A, MP3, Opus or FLAC",
        );
        if can {
            self.cover = on;
        }
    }
}
