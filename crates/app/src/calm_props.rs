//! File Properties in the Calm design (View → Interface → Calm): the prototype's Details sheet in
//! its own window. The file and how far it is at the top; From, Saved to, Added, Checksum and
//! Connections as rows of a label and its value; Close and Show in Finder at the foot. What the
//! classic window lets the user change is changed in place: a value that can be changed is lit
//! on hover, and a click edits it (the address), picks a folder (Saved to) or opens Connection
//! settings (Connections). Show details lists the rest below in the same rows: the description,
//! the web page, the referer and the login, "Through …", the server and the last try.

use std::path::Path;

use egui::{Color32, CornerRadius, Id, Pos2, Rect, Sense, Ui, pos2, vec2};

use super::Properties;
use crate::app::calm::{Pal, bytes, font, paint_file_icon, pal, text_mid, tip};
use crate::calm_form::{self as sheet, Kind, Sheet, foot_button, medium_w, soft_frame, title_text};
use crate::dialogs::{Outcome, window};
use crate::model::{Item, Status};
use crate::winui;

/// The window's width (the prototype's Details sheet).
const W: f32 = 520.0;
/// Where the rows start, under the header.
const ROWS_TOP: f32 = 88.4;
/// The room under the rows: the sheet's padding and its foot.
const BELOW: f32 = 86.8;
/// A line of a row's value, and the room above and below it.
const LINE: f32 = 18.85;
const ROW_PAD: f32 = 6.0;
/// A line's middle as `text_mid` takes it, from the middle of its room: where the browser puts
/// the prototype's baselines.
const TEXT_DY: f32 = -1.15;
/// The labels' column, where the values start at the least, and where they end.
const LX: f32 = 21.0;
const VX: f32 = 117.0;
const VR: f32 = 499.0;
/// The foot's buttons: their top above the window's bottom, and their height.
const FOOT_UP: f32 = 53.8;
const BTN_H: f32 = 32.8;

/// A value that is edited in place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Field {
    Address,
    Description,
    Referer,
    Login,
    Password,
}

/// What a click on a row's value does.
enum Act {
    /// Copies it.
    Copy,
    /// Edits it in place.
    Edit(Field),
    /// Picks the folder it is moved to, starting in this one.
    Move(std::path::PathBuf),
    /// Opens Connection settings.
    Connection,
    /// Nothing, now: the reason is said on hover (it is copied on a click).
    Why(&'static str),
}

/// A row of the sheet.
enum Row {
    /// A label and its value, in its lines as they wrap.
    Text {
        label: String,
        lines: Vec<String>,
        /// The value whole (copied, said on hover).
        whole: String,
        ink: Color32,
        act: Act,
    },
    /// Through a debrid account (#44): the switch and its caption.
    Through(String),
    /// Where its server was (#140).
    Server(String),
}

impl Row {
    fn height(&self) -> f32 {
        match self {
            Row::Text { lines, .. } => 2.0 * ROW_PAD + lines.len().max(1) as f32 * LINE,
            Row::Through(_) | Row::Server(_) => 2.0 * ROW_PAD + LINE,
        }
    }
}

/// The rows, and the column their values start at.
struct Plan {
    rows: Vec<Row>,
    vx: f32,
}

/// `text` in the lines it takes at `w` wide (13 px), as the window wraps it: after a space, a
/// dash or a slash where it can, anywhere in a word that doesn't fit.
fn wrap(ctx: &egui::Context, text: &str, w: f32) -> Vec<String> {
    if text.is_empty() {
        return vec![String::new()];
    }
    let g = ctx.fonts_mut(|f| f.layout(text.to_owned(), font(13.0), Color32::WHITE, w));
    let lines: Vec<String> = g
        .rows
        .iter()
        .map(|r| r.glyphs.iter().map(|g| g.chr).collect())
        .collect();
    if lines.is_empty() {
        vec![String::new()]
    } else {
        lines
    }
}

/// A path as the sheet says it: under the home folder from "~" (macOS, Linux), whole on
/// Windows, as its classic windows write paths.
fn shown_path(path: &Path) -> String {
    if cfg!(windows) {
        return path.display().to_string();
    }
    match dirs::home_dir().and_then(|h| path.strip_prefix(h).ok().map(Path::to_owned)) {
        Some(rel) => format!("~/{}", rel.display()),
        None => path.display().to_string(),
    }
}

impl Properties {
    /// A value edited in place.
    fn field_mut(&mut self, f: Field) -> &mut String {
        match f {
            Field::Address => &mut self.address,
            Field::Description => &mut self.description,
            Field::Referer => &mut self.referer,
            Field::Login => &mut self.login,
            Field::Password => &mut self.password,
        }
    }

    /// The rows for `item`, wrapped as the window draws them.
    fn calm_plan(&self, ctx: &egui::Context, item: &Item) -> Plan {
        let complete = item.status == Status::Complete;
        let running = item.live.is_some();
        // Referer and the login change while the download isn't finished or running.
        let editable = !complete && !running;
        let p = pal();
        // i18n: Calm File Properties: label before the address the file is downloaded from
        let l_from = crate::i18n::t("From");
        // i18n: Calm File Properties: label before the file's place on the disk
        let l_saved = crate::i18n::t("Saved to");
        // i18n: Calm File Properties: label before when the download was added
        let l_added = crate::i18n::t("Added");
        // i18n: Calm File Properties: label before whether the file matches its checksum
        let l_check = crate::i18n::t("Checksum");
        // i18n: Calm File Properties: label before the download's number of connections
        let l_conn = crate::i18n::t("Connections");
        let l_desc = crate::i18n::t("Description:")
            .trim_end_matches(':')
            .to_owned();
        // i18n: Calm File Properties: label before the web page the file was obtained from
        let l_page = crate::i18n::t("Web page");
        let l_ref = crate::i18n::t("Referer:").trim_end_matches(':').to_owned();
        let l_login = crate::i18n::t("Login");
        let l_pass = crate::i18n::t("Password");
        let l_server = crate::i18n::t("Server:").trim_end_matches(':').to_owned();
        // i18n: Calm File Properties: label before when the download was last tried
        let l_last = crate::i18n::t("Last try");
        // The values' column: the prototype's, or after the widest label in this language.
        let widest = ctx.fonts_mut(|f| {
            [
                l_from, l_saved, l_added, l_check, l_conn, &l_desc, l_page, &l_ref, l_login,
                l_pass, &l_server, l_last,
            ]
            .iter()
            .map(|l| {
                f.layout_no_wrap((*l).to_owned(), font(13.0), Color32::WHITE)
                    .size()
                    .x
            })
            .fold(0.0_f32, f32::max)
        });
        let vx = VX.max(LX + widest.ceil() + 12.0);
        let vw = VR - vx;
        let text = |label: &str, value: String, ink: Color32, act: Act| {
            let shown = if value.is_empty() {
                // i18n: Calm File Properties: an empty value (no referer, no login)
                crate::i18n::t("None").to_owned()
            } else {
                value.clone()
            };
            let ink = if value.is_empty() { p.ink3 } else { ink };
            Row::Text {
                label: label.to_owned(),
                lines: wrap(ctx, &shown, vw),
                whole: value,
                ink,
                act,
            }
        };
        let mut rows = Vec::new();

        // From: the address, edited in place while it can be replaced (Refresh download address).
        let from_act = if self.address_editable(item) {
            Act::Edit(Field::Address)
        } else {
            Act::Copy
        };
        let from_ink = if self.error.is_some() { p.bad } else { p.ink };
        rows.push(text(l_from, self.address.clone(), from_ink, from_act));

        // Saved to: moving a finished file moves it; one that hasn't started gets a new
        // destination; one stopped part-way takes its part file and resume state along (#1739).
        let dest = match &self.move_to {
            Some(dir) => dir.join(&item.file_name),
            None => item.dest.clone(),
        };
        let move_act = match item.move_refused() {
            None => Act::Move(dest.parent().unwrap_or(Path::new(".")).to_path_buf()),
            Some(why) => Act::Why(crate::i18n::t(why)),
        };
        rows.push(text(l_saved, shown_path(&dest), p.ink, move_act));

        if let Some(added) = &item.added {
            rows.push(text(
                l_added,
                crate::app::calm::when_text(added),
                p.ink,
                Act::Copy,
            ));
        }

        // Checksum: the server's that didn't match (#2064), or the one it is checked against.
        if let Some(warning) = item.checksum_warning_text(false) {
            rows.push(text(l_check, warning, p.warn, Act::Copy));
        } else if let Some(hash) = &item.checksum {
            use mdm_engine::verify::Origin;
            let algo = hash.algo.name();
            let (line, ink) = if complete {
                let line = match hash.origin {
                    // i18n: Calm File Properties, Checksum: the finished file matches the hash its site published; {algorithm} is like "SHA-256"
                    Origin::Published => crate::i18n::t("Matches the site’s {algorithm}"),
                    // i18n: Calm File Properties, Checksum: the finished file matches the hash its server announced; {algorithm} is like "SHA-256"
                    Origin::Server => crate::i18n::t("Matches the server’s {algorithm}"),
                    // i18n: Calm File Properties, Checksum: the finished file matches the hash the user gave; {algorithm} is like "SHA-256"
                    Origin::User => crate::i18n::t("Matches your {algorithm}"),
                };
                (line, p.ok)
            } else {
                let line = match hash.origin {
                    Origin::Published => {
                        // i18n: Calm File Properties, Checksum: the file will be checked against the hash its site published once it is downloaded; {algorithm} is like "SHA-256"
                        crate::i18n::t("Checked against the site’s {algorithm} once it finishes")
                    }
                    Origin::Server => {
                        // i18n: Calm File Properties, Checksum: the file will be checked against the hash its server announced once it is downloaded; {algorithm} is like "SHA-256"
                        crate::i18n::t("Checked against the server’s {algorithm} once it finishes")
                    }
                    Origin::User => {
                        // i18n: Calm File Properties, Checksum: the file will be checked against the hash the user gave once it is downloaded; {algorithm} is like "SHA-256"
                        crate::i18n::t("Checked against your {algorithm} once it finishes")
                    }
                };
                (line, p.ink)
            };
            let line = crate::i18n::fmt(line, &[("algorithm", algo)]);
            rows.push(text(l_check, line, ink, Act::Copy));
        }

        // Connections: its own number (Connection settings, #1778), or what it gets now; a file
        // MDM's engine downloads.
        let engine_file = item.video.is_none()
            && item.gallery.is_none()
            && item.torrent.is_none()
            && item.remote.is_none();
        if engine_file {
            let n = self.own.connections.unwrap_or(self.connections).max(1);
            let n = crate::i18n::integer(u64::from(n));
            let line = match item.resumable {
                Some(true) => {
                    // i18n: Calm File Properties, Connections: {n} is the most connections the download uses; the server lets it continue where it stopped
                    crate::i18n::fmt(crate::i18n::t("Up to {n}, resumable"), &[("n", &n)])
                }
                Some(false) => {
                    // i18n: Calm File Properties, Connections: {n} is the most connections the download uses; the server doesn't let it continue where it stopped
                    crate::i18n::fmt(crate::i18n::t("Up to {n}, not resumable"), &[("n", &n)])
                }
                // i18n: Calm File Properties, Connections: {n} is the most connections the download uses (whether it can resume isn't known yet)
                None => crate::i18n::fmt(crate::i18n::t("Up to {n}"), &[("n", &n)]),
            };
            let act = if Self::request_editable(item) {
                if running {
                    Act::Why(crate::i18n::t(
                        "Pause the download to change how it connects",
                    ))
                } else {
                    Act::Connection
                }
            } else {
                Act::Copy
            };
            rows.push(text(l_conn, line, p.ink, act));
        }

        if !self.calm_more {
            return Plan { rows, vx };
        }
        // ---- Show details: the rest, in the same rows ----------------------------------------
        let edit_if = |f: Field, on: bool| if on { Act::Edit(f) } else { Act::Copy };
        rows.push(text(
            &l_desc,
            self.description.clone(),
            p.ink,
            Act::Edit(Field::Description),
        ));
        // A video's page, a file's referer (#795).
        let page = item.web_page().unwrap_or(crate::i18n::t("Unknown"));
        rows.push(text(l_page, page.to_owned(), p.ink, Act::Copy));
        rows.push(text(
            &l_ref,
            self.referer.clone(),
            p.ink,
            edit_if(Field::Referer, editable),
        ));
        rows.push(text(
            l_login,
            self.login.clone(),
            p.ink,
            edit_if(Field::Login, editable),
        ));
        let mut pass = text(
            l_pass,
            String::new(),
            p.ink,
            edit_if(Field::Password, editable),
        );
        if !self.password.is_empty()
            && let Row::Text {
                lines, whole, ink, ..
            } = &mut pass
        {
            *lines = vec!["••••••••".to_owned()];
            // Never copied nor said.
            whole.clear();
            *ink = p.ink;
        }
        rows.push(pass);
        // Through a debrid account (#44): off, downloaded directly.
        if let Some(service) = self.route.service(&item.url) {
            rows.push(Row::Through(crate::i18n::fmt(
                crate::i18n::t("Through {service}"),
                &[("service", service)],
            )));
        }
        rows.push(Row::Server(l_server));
        if !complete {
            let last = item.last_try.clone().unwrap_or_default();
            let last = if last.is_empty() {
                last
            } else {
                crate::model::date_text(&last)
            };
            rows.push(text(l_last, last, p.ink, Act::Copy));
        }
        Plan { rows, vx }
    }

    /// The editing value's rows replace its own: as many lines as it now takes.
    fn calm_edited_plan(&self, ctx: &egui::Context, plan: &mut Plan) {
        let Some(f) = self.calm_edit else { return };
        let vw = VR - plan.vx;
        for row in &mut plan.rows {
            if let Row::Text {
                lines,
                act: Act::Edit(g),
                ..
            } = row
                && *g == f
            {
                *lines = match f {
                    Field::Password => vec![String::new()],
                    Field::Address => wrap(ctx, &self.address, vw),
                    Field::Description => wrap(ctx, &self.description, vw),
                    Field::Referer => wrap(ctx, &self.referer, vw),
                    Field::Login => wrap(ctx, &self.login, vw),
                };
            }
        }
    }

    /// The window in the Calm design: `Done(())` as it closes (its × or Close, Show in Finder,
    /// Escape or Enter), the address checked as the classic window's OK checks it.
    pub(super) fn calm_window(&mut self, ctx: &egui::Context, item: &Item) -> Outcome<()> {
        // A running video's stream changes (the next one, a new address): followed.
        if self.stream || item.video.is_some() && item.live.is_some() {
            let now = item.file_address();
            self.stream = *now != item.url;
            if self.stream {
                now.as_str().clone_into(&mut self.address);
            }
        }
        if self.calm_edit == Some(Field::Address) && !self.address_editable(item) {
            self.calm_edit = None;
        }
        let mut plan = self.calm_plan(ctx, item);
        self.calm_edited_plan(ctx, &mut plan);
        let rows: f32 = plan.rows.iter().map(Row::height).sum();
        let size = [W, (ROWS_TOP + rows + BELOW).round()];
        let p = pal();
        window(
            ctx,
            &format!("properties-{}", self.id),
            "File Properties",
            size,
            false,
            p.bg,
            |ui, o| self.calm_body(ui, o, size, &p, item, &plan),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn calm_body(
        &mut self,
        ui: &mut Ui,
        o: Pos2,
        size: [f32; 2],
        p: &Pal,
        item: &Item,
        plan: &Plan,
    ) -> Outcome<()> {
        let title = crate::i18n::os_text(crate::i18n::t("File Properties"));
        let s = Sheet::of(ui, &title, o, size);
        // The sheet draws its own × where the title bar is merged into it.
        #[cfg(target_os = "macos")]
        if s.merged {
            crate::unix::macos_window_buttons_of(&title, false);
        }
        let id = self.id;
        let o = s.full.min;
        let painter = ui.painter().clone();
        let complete = item.status == Status::Complete;

        // ---- the header: the file, how far it is, × ---------------------------------------
        if s.merged {
            // Its empty part moves the window, as the title bar it stands in for.
            let band = Rect::from_min_size(o, vec2(s.full.width(), 69.0));
            let drag = ui.interact(band, Id::unique(("calm-props-drag", id)), Sense::drag());
            if drag.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        }
        paint_file_icon(
            ui,
            &painter,
            Rect::from_min_size(o + vec2(23.5, 22.0), vec2(34.3, 40.0)),
            &item.file_name,
        );
        let close_rc = Rect::from_min_size(o + vec2(W - 47.0, 28.2), vec2(26.0, 26.0));
        let tx = o.x + 73.0;
        let tw = if s.merged {
            close_rc.left() - 12.0 - tx
        } else {
            s.full.right() - 21.0 - tx
        };
        title_text(&painter, tx, o.y + 31.2, &item.file_name, p.ink, tw);
        // Finished or in progress, and its size; the window's own error (a bad address) or the
        // download's in their place.
        let failed = self.error.clone().or_else(|| item.error.clone());
        let (meta, meta_ink) = match &failed {
            Some(e) => (e.clone(), p.bad),
            None => {
                let state = if complete {
                    // i18n: Calm File Properties: the line under the file's name for a finished download
                    crate::i18n::t("Finished")
                } else {
                    // i18n: Calm File Properties: the line under the file's name for a download not finished yet
                    crate::i18n::t("In progress")
                };
                let size = item.size.map(|b| {
                    let (n, u) = bytes(b);
                    format!("{n} {u}")
                });
                (
                    match size {
                        Some(size) => format!("{state} · {size}"),
                        None => state.to_owned(),
                    },
                    p.ink2,
                )
            }
        };
        let mw = text_mid(
            &painter,
            tx,
            o.y + 52.4,
            &[(meta.as_str(), 12.5, meta_ink)],
            tw,
            false,
        );
        if failed.is_some() {
            let rc = Rect::from_min_size(pos2(tx, o.y + 43.4), vec2(mw, 18.0));
            let resp = ui.interact(rc, Id::unique(("calm-props-failed", id)), Sense::click());
            if resp.hovered() {
                tip(ui, p, rc, &meta);
            }
            if resp.clicked() {
                ui.ctx().copy_text(meta.clone());
            }
        }
        let close =
            s.merged && sheet::close_x(ui, p, close_rc, Id::unique(("calm-props-close", id)));

        // ---- the rows ----------------------------------------------------------------------
        // Saved to's folder, once the picker answers.
        if let Some(dir) = winui::picked(ui.ctx(), &format!("move-to-{id}")) {
            self.move_to = Some(dir);
        }
        let mut y = o.y + ROWS_TOP;
        // A key the value being edited took (Enter ends it, Escape puts it back).
        let mut took_key = false;
        for (n, row) in plan.rows.iter().enumerate() {
            let h = row.height();
            let cy = y + ROW_PAD + LINE / 2.0 + TEXT_DY;
            let label_w = plan.vx - LX - 8.0;
            match row {
                Row::Text {
                    label,
                    lines,
                    whole,
                    ink,
                    act,
                } => {
                    text_mid(
                        &painter,
                        o.x + LX,
                        cy,
                        &[(label.as_str(), 13.0, p.ink3)],
                        label_w,
                        false,
                    );
                    let editing = matches!(act, Act::Edit(f) if self.calm_edit == Some(*f));
                    if editing && let Act::Edit(f) = act {
                        took_key |= self.calm_edit_row(ui, p, o, y, h, plan.vx, *f, lines.len());
                    } else {
                        self.calm_value(ui, p, o, y, h, plan.vx, n, label, lines, whole, *ink, act);
                    }
                }
                Row::Through(caption) => {
                    text_mid(
                        &painter,
                        o.x + LX,
                        cy,
                        // i18n: Calm File Properties: label before the switch that sends the download through the user's debrid account
                        &[(crate::i18n::t("Account"), 13.0, p.ink3)],
                        label_w,
                        false,
                    );
                    let editable = !complete && item.live.is_none();
                    let mut on = !self.direct;
                    let sw = Rect::from_min_size(pos2(o.x + plan.vx, cy - 9.5), vec2(32.0, 19.0));
                    sheet::switch(
                        ui,
                        p,
                        sw,
                        Id::unique(("calm-props-through", id)),
                        &mut on,
                        editable,
                        caption,
                    );
                    self.direct = !on;
                    text_mid(
                        &painter,
                        sw.right() + 10.0,
                        cy,
                        &[(
                            caption.as_str(),
                            13.0,
                            if editable { p.ink } else { p.ink3 },
                        )],
                        o.x + VR - sw.right() - 10.0,
                        false,
                    );
                }
                Row::Server(label) => {
                    text_mid(
                        &painter,
                        o.x + LX,
                        cy,
                        &[(label.as_str(), 13.0, p.ink3)],
                        label_w,
                        false,
                    );
                    let x = o.x + plan.vx;
                    let right = o.x + VR;
                    let seen = item
                        .snap
                        .as_ref()
                        .and_then(|s| s.server.as_ref())
                        .map(crate::whereis::Seen::from)
                        .or_else(|| item.server.clone());
                    let helpers = item.video.is_some() || item.gallery.is_some();
                    if item.torrent.is_some() || helpers && seen.is_none() {
                        let t = crate::i18n::t("not one server (peers, or a helper's)");
                        text_mid(&painter, x, cy, &[(t, 13.0, p.ink2)], right - x, false);
                    } else if seen.is_some() {
                        crate::whereis::line(
                            ui,
                            x,
                            cy + 5.0,
                            right,
                            seen.as_ref(),
                            &format!("props-{id}"),
                        );
                    } else {
                        let t = crate::i18n::t("known once it has run");
                        text_mid(&painter, x, cy, &[(t, 13.0, p.ink3)], right - x, false);
                    }
                }
            }
            y += h;
        }

        // ---- the foot: Show details (Files...) | Open, Close, Show in Finder ---------------
        let by = s.full.bottom() - FOOT_UP;
        let right = o.x + VR;
        let btn_w = |t: &str| medium_w(&painter, t, 13.0) + 30.0;
        #[cfg(target_os = "macos")]
        // i18n: Calm File Properties (macOS): the button that shows the file selected in Finder
        let reveal_t = crate::i18n::t("Show in Finder");
        #[cfg(windows)]
        // i18n: Calm File Properties (Windows): the button that shows the file selected in File Explorer
        let reveal_t = crate::i18n::t("Show in Explorer");
        #[cfg(not(any(target_os = "macos", windows)))]
        let reveal_t = crate::i18n::t("Show in folder");
        let close_t = crate::i18n::t("Close");
        // i18n: verb: opens the file
        let open_t = crate::i18n::t("Open");
        let reveal_rc = Rect::from_min_size(
            pos2(right - btn_w(reveal_t), by),
            vec2(btn_w(reveal_t), BTN_H),
        );
        let close_rc = Rect::from_min_size(
            pos2(reveal_rc.left() - 8.0 - btn_w(close_t), by),
            vec2(btn_w(close_t), BTN_H),
        );
        let reveal = foot_button(
            ui,
            p,
            reveal_rc,
            Id::unique(("calm-props-reveal", id)),
            reveal_t,
            Kind::Primary,
            true,
            None,
        )
        .clicked();
        let closed = foot_button(
            ui,
            p,
            close_rc,
            Id::unique(("calm-props-close-btn", id)),
            close_t,
            Kind::Ghost,
            true,
            None,
        )
        .clicked();
        // A finished file opens from here.
        if complete {
            let open_rc = Rect::from_min_size(
                pos2(close_rc.left() - 8.0 - btn_w(open_t), by),
                vec2(btn_w(open_t), BTN_H),
            );
            if foot_button(
                ui,
                p,
                open_rc,
                Id::unique(("calm-props-open", id)),
                open_t,
                Kind::Ghost,
                true,
                None,
            )
            .clicked()
            {
                crate::dialogs::open_download(&item.dest, item.moved_away);
            }
        }
        let more_t = if self.calm_more {
            crate::i18n::t("Hide details")
        } else {
            crate::i18n::t("Show details")
        };
        let more_rc = Rect::from_min_size(pos2(o.x + LX, by), vec2(btn_w(more_t), BTN_H));
        if foot_button(
            ui,
            p,
            more_rc,
            Id::unique(("calm-props-more", id)),
            more_t,
            Kind::Ghost,
            true,
            None,
        )
        .clicked()
        {
            self.calm_more = !self.calm_more;
            if !self.calm_more
                && matches!(
                    self.calm_edit,
                    Some(Field::Description | Field::Referer | Field::Login | Field::Password)
                )
            {
                self.calm_edit = None;
            }
        }
        if item.torrent.is_some() {
            // i18n: File Properties button that opens the selected torrent's file list
            let files_t = crate::i18n::t("Files...");
            let files_rc =
                Rect::from_min_size(pos2(more_rc.right() + 8.0, by), vec2(btn_w(files_t), BTN_H));
            if foot_button(
                ui,
                p,
                files_rc,
                Id::unique(("calm-props-files", id)),
                files_t,
                Kind::Ghost,
                true,
                None,
            )
            .clicked()
            {
                self.files_requested = true;
            }
        }
        if reveal {
            crate::dialogs::show_download_in_folder(&item.dest, item.moved_away);
        }

        let keys = !took_key && self.calm_edit.is_none();
        let shut = close
            || closed
            || reveal
            || keys && (winui::escape_pressed(ui) || winui::enter_pressed(ui));
        if !shut {
            Outcome::Open
        } else if self.address_ok(item) {
            Outcome::Done(())
        } else {
            self.error =
                Some(crate::i18n::t("The address must be an http(s) or ftp(s) address").into());
            self.calm_edit = Some(Field::Address);
            self.calm_focus = true;
            Outcome::Open
        }
    }

    /// A row's value, not being edited: lit on hover when a click changes it.
    #[allow(clippy::too_many_arguments)]
    fn calm_value(
        &mut self,
        ui: &mut Ui,
        p: &Pal,
        o: Pos2,
        y: f32,
        h: f32,
        vx: f32,
        n: usize,
        label: &str,
        lines: &[String],
        whole: &str,
        ink: Color32,
        act: &Act,
    ) {
        let painter = ui.painter().clone();
        let x = o.x + vx;
        let w = VR - vx;
        let widest = lines
            .iter()
            .map(|l| crate::app::calm::text_width(&painter, l, 13.0))
            .fold(0.0_f32, f32::max)
            .min(w);
        let changes = matches!(act, Act::Edit(_) | Act::Move(_) | Act::Connection);
        // The hover's area: the whole value where it changes, the text where it is copied.
        let area = if changes {
            Rect::from_min_max(pos2(x - 7.0, y + 2.0), pos2(o.x + VR + 7.0, y + h - 2.0))
        } else {
            Rect::from_min_max(
                pos2(x, y + ROW_PAD),
                pos2(x + widest.max(1.0), y + h - ROW_PAD),
            )
        };
        let rid = Id::unique(("calm-props-value", self.id, n));
        let resp = ui.interact(area, rid, Sense::click());
        if changes {
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            if resp.hovered() || resp.has_focus() {
                painter.rect_filled(area, CornerRadius::same(8), p.line);
            }
            if resp.has_focus() {
                painter.rect_stroke(
                    area,
                    CornerRadius::same(8),
                    egui::Stroke::new(2.0, p.accent),
                    egui::StrokeKind::Outside,
                );
            }
        }
        for (i, line) in lines.iter().enumerate() {
            text_mid(
                &painter,
                x,
                y + ROW_PAD + LINE / 2.0 + TEXT_DY + i as f32 * LINE,
                &[(line.as_str(), 13.0, ink)],
                w,
                false,
            );
        }
        let say = match act {
            // i18n: Calm File Properties: tooltip of a value that a click edits
            Act::Edit(_) => Some(crate::i18n::t("Click to change")),
            // i18n: Calm File Properties: tooltip of Saved to, which a click moves to another folder
            Act::Move(_) => Some(crate::i18n::t("Click to move it to another folder")),
            // i18n: Calm File Properties: tooltip of Connections, which a click opens Connection settings for
            Act::Connection => Some(crate::i18n::t("Click to change how it connects")),
            Act::Why(why) => Some(*why),
            Act::Copy => None,
        };
        if resp.hovered()
            && let Some(say) = say
        {
            tip(ui, p, area, say);
        }
        let pressed = resp.clicked()
            || resp.has_focus()
                && ui.input_mut(|i| {
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Space)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                });
        if !pressed {
            return;
        }
        match act {
            Act::Copy | Act::Why(_) => {
                if !whole.is_empty() {
                    ui.ctx().copy_text(whole.to_owned());
                }
            }
            Act::Edit(f) => {
                self.calm_before = self.field_mut(*f).clone();
                self.calm_edit = Some(*f);
                self.calm_focus = true;
            }
            Act::Move(from) => {
                let title = crate::i18n::t("Move to folder").to_owned();
                let from = from.clone();
                winui::start_pick(ui.ctx(), &format!("move-to-{}", self.id), move || {
                    crate::winui::file_dialog(&title)
                        .set_directory(from)
                        .pick_folder()
                });
            }
            Act::Connection => {
                if self.request.is_none() {
                    self.request_wanted = true;
                }
            }
        }
    }

    /// The value being edited, in place: a soft box around it, the text where it was. Enter or
    /// a click away keeps it, Escape puts it back. Returns whether it took a key the window
    /// would answer too.
    #[allow(clippy::too_many_arguments)]
    fn calm_edit_row(
        &mut self,
        ui: &mut Ui,
        p: &Pal,
        o: Pos2,
        y: f32,
        h: f32,
        vx: f32,
        f: Field,
        lines: usize,
    ) -> bool {
        let painter = ui.painter().clone();
        let x = o.x + vx;
        let w = VR - vx;
        let frame = Rect::from_min_max(pos2(x - 7.0, y + 2.0), pos2(o.x + VR + 7.0, y + h - 2.0));
        soft_frame(&painter, p, frame, true);
        let eid = Id::unique(("calm-props-edit", self.id, f as u8));
        let rc = Rect::from_min_size(pos2(x, y + ROW_PAD), vec2(w, lines.max(1) as f32 * LINE));
        let ink = p.ink;
        let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, wrap_w: f32| {
            let mut job =
                egui::text::LayoutJob::simple(text.as_str().to_owned(), font(13.0), ink, wrap_w);
            for s in &mut job.sections {
                s.format.line_height = Some(LINE);
            }
            ui.fonts_mut(|fonts| fonts.layout_job(job))
        };
        let label = match f {
            Field::Address => crate::i18n::t("From"),
            Field::Description => crate::i18n::t("Description:").trim_end_matches(':'),
            Field::Referer => crate::i18n::t("Referer:").trim_end_matches(':'),
            Field::Login => crate::i18n::t("Login"),
            Field::Password => crate::i18n::t("Password"),
        };
        let bad = self.error.is_some() && f == Field::Address;
        let value = self.field_mut(f);
        let resp = if f == Field::Password {
            let edit = egui::TextEdit::singleline(value)
                .id(eid)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .font(font(13.0))
                .text_color(ink)
                .password(true)
                .desired_width(w);
            ui.put(rc, edit)
        } else {
            let edit = egui::TextEdit::multiline(value)
                .id(eid)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .font(font(13.0))
                .text_color(if bad { p.bad } else { ink })
                .desired_width(w)
                .desired_rows(1)
                .layouter(&mut layouter);
            ui.put(rc, edit)
        };
        winui::name(&resp, label);
        if std::mem::take(&mut self.calm_focus) {
            resp.request_focus();
        }
        let mut took = false;
        let mut done = false;
        // Enter in the box ends it: one line, no new lines.
        let value = self.field_mut(f);
        if value.contains(['\n', '\r']) {
            value.retain(|c| c != '\n' && c != '\r');
            done = true;
            took = true;
        }
        if resp.changed() && f == Field::Address {
            self.error = None;
        }
        let near = resp.has_focus() || resp.lost_focus();
        if near && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            let before = std::mem::take(&mut self.calm_before);
            *self.field_mut(f) = before;
            if f == Field::Address {
                self.error = None;
            }
            done = true;
            took = true;
        }
        if near && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            done = true;
            took = true;
        }
        if resp.lost_focus() && !took {
            done = true;
        }
        if done {
            self.calm_edit = None;
            ui.memory_mut(|m| m.surrender_focus(eid));
        }
        took
    }
}
