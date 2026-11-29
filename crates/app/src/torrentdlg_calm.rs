//! Add torrent in the Calm layout (View → Interface → Calm), the prototype's "Add a torrent"
//! sheet: a header with the torrent's name and what it holds ("3 files · 659 MB · 214 peers"),
//! the magnet link or .torrent file, its files as a tree of rows with Calm check boxes, file
//! icons, names and sizes, where they go, Download in order and Keep sharing as switches, and
//! Cancel, Later and Download Now at the bottom right. It keeps the classic window's state
//! (`TorrentDialog`) and gives the same results; only the drawing is its own.

use egui::{Color32, Id, Pos2, Rect, Ui, pos2, vec2};

use super::{TorrentDialog, Tri, lookup_lines, tri_state, visible_rows};
use crate::app::calm::{Pal, ic, paint_file_icon, paint_icon, pal};
use crate::calm_sheet::{self as sheet, Btn, Tick};
use crate::dialogs::{Outcome, window};

/// The window's client size.
const SIZE: [f32; 2] = [600.0, 700.0];
const ROW_H: f32 = 32.0;

/// What only the Calm layout keeps between frames.
#[derive(Default)]
pub(super) struct View {
    list: sheet::ListState,
    /// The window's title bar is merged into the page (macOS).
    merged: bool,
}

impl TorrentDialog {
    /// The window in the Calm layout: `Done(())` on Download Now or Later, as the classic one's.
    pub(super) fn calm_window(
        &mut self,
        ctx: &egui::Context,
        rt: &tokio::runtime::Handle,
        allow_subfolder_choice: bool,
    ) -> Outcome<()> {
        let p = pal();
        window(
            ctx,
            "add-torrent",
            "Add torrent",
            SIZE,
            false,
            p.bg,
            |ui, o| self.calm_body(ui, o, &p, rt, allow_subfolder_choice),
        )
    }

    /// The classic window again after the Calm one: its title bar back.
    pub(super) fn leave_calm(&mut self) {
        sheet::unmerge(crate::i18n::t("Add torrent"), &mut self.calm_view.merged);
    }

    fn calm_body(
        &mut self,
        ui: &mut Ui,
        o: Pos2,
        p: &Pal,
        rt: &tokio::runtime::Handle,
        allow_subfolder_choice: bool,
    ) -> Outcome<()> {
        let (full, merged) = sheet::page(ui, crate::i18n::t("Add torrent"), o, SIZE);
        self.calm_view.merged |= merged;
        let busy = self.lookup.is_some();
        let has = self.meta.is_some();
        let (x0, x1) = (full.left() + sheet::PAD, full.right() - sheet::PAD);
        let (count, bytes) = self.selection();

        // ---- header: the torrent, what it holds, its peers --------------------------------
        let secs = self.started.map_or(0, |s| s.elapsed().as_secs());
        let status = self.progress.as_ref().map(|l| l.status());
        let peers = status
            .as_ref()
            .filter(|_| self.from_magnet)
            .map(|s| s.peers)
            .filter(|n| *n > 0)
            .map(|n| crate::i18n::tn(n as u64, "{n} peer", "{n} peers"));
        let (title, what) = match &self.meta {
            Some(m) => {
                let shown = m.files.iter().filter(|f| !f.padding).count();
                let files = crate::i18n::tn(shown as u64, "{n} file", "{n} files");
                (
                    m.name.clone(),
                    format!("{files} · {}", crate::model::size(m.total())),
                )
            }
            None if busy && self.from_magnet => (
                crate::i18n::t("Add torrent").to_owned(),
                crate::i18n::fmt(
                    // i18n: still going on; {n} = the seconds it has taken so far ("s" = seconds)
                    crate::i18n::t("Getting the file list from peers...  {n} s"),
                    &[("n", &crate::i18n::integer(secs))],
                ),
            ),
            None if busy => (
                crate::i18n::t("Add torrent").to_owned(),
                crate::i18n::t("Reading the torrent...").to_owned(),
            ),
            None => (
                crate::i18n::t("Add torrent").to_owned(),
                // i18n: Calm Add torrent: the line under its title before a torrent is read
                crate::i18n::t("A magnet link or a .torrent file").to_owned(),
            ),
        };
        let mut meta: Vec<(&str, Color32)> = vec![(what.as_str(), p.ink2)];
        if let Some(peers) = &peers {
            meta.push(("  ·  ", p.ink3));
            meta.push((peers.as_str(), p.ink2));
        }
        let single = self
            .meta
            .as_ref()
            .filter(|m| m.files.iter().filter(|f| !f.padding).count() == 1)
            .map(|m| m.name.clone());
        let tile = match &single {
            Some(name) => sheet::Tile::File(name),
            None => sheet::Tile::Icon("magnet", ic::MAGNET),
        };
        sheet::header(ui, p, full, merged, tile, &title, &meta, "add-torrent");

        // ---- the source: a magnet link, or a .torrent file --------------------------------
        let y = full.top() + sheet::HEAD_H + 6.0;
        let look_t = if busy {
            // i18n: button: stop looking the torrent up
            crate::i18n::t("Stop")
        } else {
            crate::i18n::t("Look up")
        };
        let look_w = sheet::button_w(ui, look_t).max(84.0);
        let look_rc = Rect::from_min_size(pos2(x1 - look_w, y + 1.0), vec2(look_w, sheet::BTN_H));
        let open_rc = Rect::from_min_size(
            pos2(look_rc.left() - 38.0, y + 1.0),
            vec2(30.0, sheet::BTN_H),
        );
        // i18n: noun: label before the torrent file or magnet link
        let source_l = crate::i18n::t("Torrent");
        let edit = sheet::input(
            ui,
            p,
            Rect::from_min_max(pos2(x0, y), pos2(open_rc.left() - 8.0, y + 30.0)),
            &mut self.source,
            !busy,
            false,
            false,
            // i18n: Calm Add torrent: in the empty box for the magnet link or the .torrent file
            Some(crate::i18n::t(
                "Paste a magnet link, or open a .torrent file",
            )),
            Id::unique("torrent-calm-source"),
            source_l,
        );
        if !self.focused {
            edit.request_focus();
            self.focused = true;
        }
        let title_open = crate::i18n::t("Open torrent file");
        if sheet::icon_button(
            ui,
            p,
            open_rc,
            "folder",
            ic::FOLDER,
            title_open,
            !busy,
            Id::unique("torrent-calm-open"),
        )
        .clicked()
        {
            // i18n: the kind of file the Open dialog lists
            let kind = crate::i18n::t("Torrent files").to_owned();
            let title = title_open.to_owned();
            crate::winui::start_pick(ui.ctx(), "torrent-file", move || {
                crate::winui::file_dialog(&title)
                    .add_filter(kind, &["torrent"])
                    .pick_file()
            });
        }
        if let Some(f) = crate::winui::picked(ui.ctx(), "torrent-file") {
            self.source = f.display().to_string();
            self.look_up(rt, ui.ctx());
        }
        let can_look = !busy && !self.source.trim().is_empty();
        let look_kind = if !has && !busy {
            Btn::Primary
        } else {
            Btn::Normal
        };
        let look = sheet::button(
            ui,
            p,
            look_rc,
            look_t,
            look_kind,
            can_look || busy,
            Id::unique("torrent-calm-look"),
        )
        .clicked()
            || (edit.has_focus()
                && can_look
                && crate::winui::enter_pressed(ui)
                && crate::winui::take_key(ui, egui::Key::Enter));
        if look && busy {
            if let Some(t) = self.lookup_task.take() {
                t.abort();
            }
            self.lookup = None;
            self.started = None;
        } else if look && can_look {
            self.look_up(rt, ui.ctx());
        }

        // ---- what went wrong, Select all / none -------------------------------------------
        let y = y + 40.0;
        let rename_err = if self.can_rename() {
            self.rename.candidate_error()
        } else {
            None
        };
        let none_t = crate::i18n::t("Select none");
        let all_t = crate::i18n::t("Select all");
        let none_w = sheet::button_w(ui, none_t);
        let all_w = sheet::button_w(ui, all_t);
        let none_rc = Rect::from_min_size(pos2(x1 - none_w, y), vec2(none_w, 26.0));
        let all_rc = Rect::from_min_size(pos2(none_rc.left() - 4.0 - all_w, y), vec2(all_w, 26.0));
        if let Some(e) = self.error.as_deref().or(rename_err.as_deref()) {
            sheet::line(
                ui,
                p,
                x0,
                y + 13.0,
                e,
                12.5,
                p.bad,
                all_rc.left() - 10.0 - x0,
            );
        }
        if sheet::button(
            ui,
            p,
            all_rc,
            all_t,
            Btn::Ghost,
            has,
            Id::unique("torrent-calm-all"),
        )
        .clicked()
            && let Some(m) = &self.meta
        {
            self.chosen = m.files.iter().map(|f| !f.padding).collect();
        }
        if sheet::button(
            ui,
            p,
            none_rc,
            none_t,
            Btn::Ghost,
            has,
            Id::unique("torrent-calm-none"),
        )
        .clicked()
        {
            self.chosen.iter_mut().for_each(|c| *c = false);
        }

        // ---- the files --------------------------------------------------------------------
        let foot_top = full.bottom() - sheet::FOOT_H;
        let lower_h = 36.0 * 3.0 + 22.0 + 34.0 * 2.0 + 12.0;
        let list_rc = Rect::from_min_max(
            pos2(x0 - 8.0, y + 32.0),
            pos2(x1 + 8.0, foot_top - lower_h - 8.0),
        );
        self.calm_files(ui, p, list_rc, status.as_ref(), secs);

        // ---- where ------------------------------------------------------------------------
        let folder_l = crate::i18n::t("Save to");
        let rename_l = crate::torrent_rename::TorrentRenamePlugin::label();
        let lw = sheet::label_w(ui, &[folder_l, rename_l]);
        let fx = x0 + lw;
        let mut y = list_rc.bottom() + 12.0;
        sheet::label(ui, p, x0, y + 15.0, folder_l, lw - 8.0);
        let folder_rc = Rect::from_min_max(pos2(fx, y), pos2(x1 - 38.0, y + 30.0));
        let no_folder = self.folder.trim().is_empty();
        if sheet::input(
            ui,
            p,
            folder_rc,
            &mut self.folder,
            true,
            false,
            no_folder,
            None,
            Id::unique("torrent-calm-folder"),
            folder_l,
        )
        .changed()
        {
            self.folder_edited = true;
        }
        // i18n: Calm Add torrent: tooltip of the button that chooses the folder the torrent goes to
        let choose_t = crate::i18n::t("Choose a folder");
        if sheet::icon_button(
            ui,
            p,
            Rect::from_min_size(pos2(x1 - 30.0, y + 1.0), vec2(30.0, sheet::BTN_H)),
            "folder",
            ic::FOLDER,
            choose_t,
            true,
            Id::unique("torrent-calm-browse"),
        )
        .clicked()
        {
            let from = self.folder.clone();
            crate::winui::start_pick(ui.ctx(), "torrent-folder", move || {
                rfd::FileDialog::new().set_directory(from).pick_folder()
            });
        }
        if let Some(d) = crate::winui::picked(ui.ctx(), "torrent-folder") {
            self.folder = d.display().to_string();
            self.folder_edited = true;
        }
        y += 36.0;
        let mut create_subfolder = self.create_subfolder && self.rename.is_dir;
        let can_create = has && self.rename.is_dir && !busy && allow_subfolder_choice;
        let create = sheet::check_row(
            ui,
            p,
            pos2(fx, y + 7.0),
            &mut create_subfolder,
            // i18n: Add torrent: keep a multi-file torrent inside its own outer folder; untick to use Save to directly
            crate::i18n::t("Create a folder for this torrent"),
            can_create,
            x1,
            Id::unique("torrent-calm-subfolder"),
        );
        if !allow_subfolder_choice && create.hovered() {
            crate::app::calm::tip(
                ui,
                p,
                create.rect,
                // i18n: tooltip of the greyed "Create a folder for this torrent" checkbox: debrid downloads cannot use it
                crate::i18n::t("This option is available for direct BitTorrent downloads"),
            );
        }
        if can_create && create.clicked() {
            self.create_subfolder = create_subfolder;
            self.layout_changed();
        }
        y += 36.0;
        // Rename: the main name and the extension (a folder's has none).
        let can_rename = has && self.can_rename() && !busy;
        sheet::label(ui, p, x0, y + 15.0, rename_l, lw - 8.0);
        let ext_on = can_rename && !self.rename.is_dir;
        let ext_w = 96.0;
        let stem_rc = Rect::from_min_max(pos2(fx, y), pos2(x1 - ext_w - 16.0, y + 30.0));
        let ext_rc = Rect::from_min_max(pos2(x1 - ext_w, y), pos2(x1, y + 30.0));
        let stem_bad = can_rename && self.rename.candidate_error().is_some();
        let stem_changed = sheet::input(
            ui,
            p,
            stem_rc,
            &mut self.rename.stem,
            can_rename,
            false,
            stem_bad,
            None,
            Id::unique("torrent-calm-stem"),
            rename_l,
        )
        .changed();
        ui.painter().text(
            pos2(stem_rc.right() + 8.0, y + 15.0),
            egui::Align2::CENTER_CENTER,
            ".",
            crate::app::calm::font(14.0),
            if ext_on { p.ink2 } else { p.ink3 },
        );
        // i18n: what a screen reader calls the box with the file's extension in Add torrent
        let ext_l = crate::i18n::t("Extension");
        let ext_changed = sheet::input(
            ui,
            p,
            ext_rc,
            &mut self.rename.ext,
            ext_on,
            false,
            false,
            None,
            Id::unique("torrent-calm-ext"),
            ext_l,
        )
        .changed();
        if (stem_changed || ext_changed)
            && can_rename
            && let Some(m) = self.meta.as_mut()
        {
            self.rename.apply_to_meta(m);
            self.tree = super::build_tree(m, self.create_subfolder);
        }
        y += 36.0;
        if let Some(m) = &self.meta {
            let goes = crate::torrents::dest_for(
                m,
                &crate::dialogs::resolve_path(&self.folder),
                None,
                self.create_subfolder,
            );
            let s = crate::i18n::fmt(
                // i18n: {folder} = the folder the torrent's files are saved in
                crate::i18n::t("Files go to: {folder}"),
                &[("folder", &crate::i18n::ltr(&goes.display().to_string()))],
            );
            sheet::line(ui, p, fx, y + 8.0, &s, 12.0, p.ink3, x1 - fx);
        }
        y += 22.0 + 6.0;

        // ---- switches: Download in order, Keep sharing ------------------------------------
        let sw_rc = |y: f32| Rect::from_min_size(pos2(x1 - 38.0, y + 6.0), vec2(38.0, 22.0));
        // i18n: Add torrent, a checkbox: download the files from their start, to watch a video while it downloads
        let order_t = crate::i18n::t("Download in order");
        sheet::line(
            ui,
            p,
            x0,
            y + 17.0,
            order_t,
            13.0,
            if has { p.ink } else { p.ink3 },
            x1 - 50.0 - x0,
        );
        let mut in_order = self.in_order;
        sheet::switch(
            ui,
            p,
            sw_rc(y),
            &mut in_order,
            has,
            Id::unique("torrent-calm-order"),
            order_t,
        );
        self.in_order = in_order;
        y += 34.0;
        let share_t = crate::i18n::t("Keep sharing torrents after they finish");
        sheet::line(ui, p, x0, y + 17.0, share_t, 13.0, p.ink, x1 - 50.0 - x0);
        let mut share = self.keep_sharing;
        if sheet::switch(
            ui,
            p,
            sw_rc(y),
            &mut share,
            true,
            Id::unique("torrent-calm-share"),
            share_t,
        ) {
            self.keep_sharing = share;
            self.sharing_asked = Some(share);
        }

        // ---- the footer: what is chosen, Cancel, Later, Download Now ----------------------
        let top = sheet::footer(ui, p, full);
        let ready = has
            && count > 0
            && !self.folder.trim().is_empty()
            && !busy
            && (!self.can_rename() || self.rename.candidate_error().is_none());
        let (row, left) = sheet::buttons_right(
            ui,
            p,
            x1,
            top,
            &[
                (crate::i18n::t("Download Now"), Btn::Primary, ready),
                // i18n: button: add it now, start downloading later
                (crate::i18n::t("Later"), Btn::Normal, ready),
                (crate::i18n::t("Cancel"), Btn::Ghost, true),
            ],
            "add-torrent",
        );
        if has {
            let note = crate::i18n::fmt(
                // i18n: the files chosen: {files} = "3 files", {size} = their total size
                crate::i18n::t("Selected: {files}, {size}"),
                &[
                    (
                        "files",
                        &crate::i18n::tn(count as u64, "{n} file", "{n} files"),
                    ),
                    ("size", &crate::model::size(bytes)),
                ],
            );
            sheet::line(
                ui,
                p,
                x0,
                top + sheet::BTN_H / 2.0,
                &note,
                12.0,
                p.ink3,
                left - x0 - 8.0,
            );
        }
        let now = row[0].clicked() || (ready && crate::winui::enter_pressed(ui));
        let later = row[1].clicked();
        if row[2].clicked() || crate::winui::escape_pressed(ui) {
            return Outcome::Closed;
        }
        if ready && (now || later) {
            self.start_now = Some(now);
            return Outcome::Done(());
        }
        Outcome::Open
    }

    /// The file tree as rows: a folder's arrow opens and closes it; every row's box (a folder's
    /// mixed while only some of its files are chosen) chooses or clears it all; sizes on the
    /// right. While it looks the torrent up: what is happening; before: what to do.
    fn calm_files(
        &mut self,
        ui: &mut Ui,
        p: &Pal,
        rc: Rect,
        status: Option<&mdm_torrent::LookupStatus>,
        secs: u64,
    ) {
        let painter = ui.painter().clone();
        if self.lookup.is_some() {
            let c = rc.center();
            match status.filter(|_| self.from_magnet) {
                Some(s) => {
                    sheet::spinner(ui, p, pos2(c.x, c.y - 40.0), 12.0);
                    let (now, sources, hint) = lookup_lines(s, secs);
                    painter.text(
                        pos2(c.x, c.y - 6.0),
                        egui::Align2::CENTER_CENTER,
                        now,
                        crate::app::calm::bold(13.0),
                        p.ink,
                    );
                    painter.text(
                        pos2(c.x, c.y + 14.0),
                        egui::Align2::CENTER_CENTER,
                        sources,
                        crate::app::calm::font(12.0),
                        p.ink3,
                    );
                    if let Some(hint) = hint {
                        let g = painter.layout(
                            hint.to_owned(),
                            crate::app::calm::font(12.0),
                            p.ink2,
                            rc.width() - 60.0,
                        );
                        painter.galley(pos2(c.x - g.size().x / 2.0, c.y + 34.0), g, p.ink2);
                    }
                }
                None => {
                    sheet::spinner(ui, p, pos2(c.x, c.y - 14.0), 12.0);
                    painter.text(
                        pos2(c.x, c.y + 18.0),
                        egui::Align2::CENTER_CENTER,
                        crate::i18n::t("Reading the file list..."),
                        crate::app::calm::font(12.5),
                        p.ink3,
                    );
                }
            }
            return;
        }
        if self.meta.is_none() {
            sheet::empty(
                ui,
                p,
                rc,
                ("magnet", ic::MAGNET),
                // i18n: Add torrent: the title in the empty list of files, before a torrent is read
                crate::i18n::t("No torrent yet"),
                // i18n: "Look up" is the button that reads the torrent: use its translation
                crate::i18n::t("Paste a magnet link or choose a .torrent file, then Look up."),
            );
            return;
        }
        let show_root = self.create_subfolder || !self.rename.is_dir;
        let rows = visible_rows(&self.tree, &self.open, show_root);
        let min_depth = rows.iter().map(|&n| self.tree[n].depth).min().unwrap_or(0);
        let (tree, open, chosen) = (&self.tree, &self.open, &self.chosen);
        let mut toggle = None;
        let mut flip = None;
        let mut st = std::mem::take(&mut self.calm_view.list);
        let ev = sheet::list(
            ui,
            p,
            rc,
            rows.len(),
            ROW_H,
            &mut st,
            "torrent",
            // What a screen reader calls the tree (its rows carry each file's name).
            crate::i18n::t("Files"),
            |ui, k, row, _selected| {
                let n = rows[k];
                let node = &tree[n];
                let painter = ui.painter().clone();
                let cy = row.center().y;
                let x = row.left() + 8.0 + 18.0 * (node.depth - min_depth) as f32;
                let is_dir = node.file.is_none();
                if is_dir {
                    let (chev, body) = if open[n] {
                        ("chevron-down", sheet::CHEVRON_DOWN)
                    } else {
                        ("chevron", sheet::CHEVRON)
                    };
                    paint_icon(
                        ui,
                        &painter,
                        chev,
                        body,
                        p.ink3,
                        Rect::from_center_size(pos2(x + 6.0, cy), vec2(12.0, 12.0)),
                        2.0,
                    );
                    let arrow =
                        Rect::from_min_max(pos2(x - 4.0, row.top()), pos2(x + 16.0, row.bottom()));
                    if ui
                        .interact(
                            arrow,
                            Id::unique(("torrent-calm-arrow", n)),
                            crate::winui::pointer_only(),
                        )
                        .clicked()
                    {
                        flip = Some(n);
                    }
                }
                let tick = match tri_state(node, chosen) {
                    Tri::All => Tick::On,
                    Tri::Some => Tick::Some,
                    Tri::None => Tick::Off,
                };
                let bx = Rect::from_min_size(pos2(x + 18.0, cy - 8.0), vec2(16.0, 16.0));
                if sheet::check_box(
                    ui,
                    p,
                    bx,
                    tick,
                    true,
                    Id::unique(("torrent-calm-node", n)),
                    &node.name,
                )
                .clicked()
                {
                    toggle = Some(n);
                }
                let icon = Rect::from_center_size(pos2(bx.right() + 21.0, cy), vec2(19.0, 23.0));
                if is_dir {
                    let t = Rect::from_center_size(icon.center(), vec2(24.0, 24.0));
                    painter.rect_filled(t, egui::CornerRadius::same(7), p.soft);
                    paint_icon(
                        ui,
                        &painter,
                        "folder",
                        ic::FOLDER,
                        p.accent_text,
                        Rect::from_center_size(t.center(), vec2(14.0, 14.0)),
                        1.8,
                    );
                } else {
                    paint_file_icon(ui, &painter, icon, &node.name);
                }
                let size = crate::model::size(node.size);
                let size_w = crate::app::calm::text_width(&painter, &size, 12.0);
                sheet::text_right(
                    &painter,
                    row.right() - 12.0,
                    cy,
                    &size,
                    12.0,
                    if is_dir { p.ink3 } else { p.ink2 },
                );
                let nx = icon.right() + 10.0;
                let name = crate::i18n::isolate(&node.name);
                let on = tick != Tick::Off;
                sheet::line(
                    ui,
                    p,
                    nx,
                    cy,
                    &name,
                    13.0,
                    if on { p.ink } else { p.ink2 },
                    row.right() - 24.0 - size_w - nx,
                );
            },
        );
        self.calm_view.list = st;
        let is_dir = |k: usize| self.tree[rows[k]].file.is_none();
        if let Some(k) = ev.double_clicked.filter(|k| *k < rows.len()) {
            if is_dir(k) {
                flip = Some(rows[k]);
            } else {
                toggle = Some(rows[k]);
            }
        }
        if let Some(k) = ev.space.filter(|k| *k < rows.len()) {
            toggle = Some(rows[k]);
        }
        if let Some(k) = ev.right.filter(|k| *k < rows.len() && is_dir(*k))
            && !self.open[rows[k]]
        {
            flip = Some(rows[k]);
        }
        if let Some(k) = ev.left.filter(|k| *k < rows.len() && is_dir(*k))
            && self.open[rows[k]]
        {
            flip = Some(rows[k]);
        }
        if let Some(n) = flip {
            self.open[n] = !self.open[n];
        }
        if let Some(n) = toggle {
            // A folder (or file): all of it on, unless it already is all on.
            let on = tri_state(&self.tree[n], &self.chosen) != Tri::All;
            for &f in &self.tree[n].files {
                self.chosen[f] = on;
            }
        }
    }
}
