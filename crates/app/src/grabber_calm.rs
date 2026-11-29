//! Link grabber in the Calm layout (View → Interface → Calm), the prototype's "Files on this
//! page" sheet: a header with how many files and where they came from, a filter by type, the
//! links in their packages as rows with Calm check boxes, file icons, names, what looking them
//! up found and their sizes, the selected package's name, folder, password and archives, and
//! Cancel, Add to queue and Start at the bottom right. It keeps the classic window's state
//! (`Grabber`) and gives the same results; only the drawing is its own.

use egui::{Color32, Id, Pos2, Rect, Ui, pos2, vec2};

use super::{Grabber, LinkState, Row, state_text};
use crate::app::calm::{Pal, ic, paint_file_icon, paint_icon, pal};
use crate::calm_sheet::{self as sheet, Btn, Tick};
use crate::dialogs::{Outcome, window};
use crate::model::Category;

/// The window's client size.
const SIZE: [f32; 2] = [640.0, 610.0];
const ROW_H: f32 = 34.0;
/// The package card's height.
const CARD_H: f32 = 132.0;

/// What only the Calm layout keeps between frames.
#[derive(Default)]
pub(super) struct View {
    list: sheet::ListState,
    /// The window's title bar is merged into the page (macOS).
    merged: bool,
}

impl Grabber {
    /// The window in the Calm layout: `Done(start)` as the classic one's.
    pub(super) fn calm_window(&mut self, ctx: &egui::Context) -> Outcome<bool> {
        let p = pal();
        window(ctx, "grabber", "Link grabber", SIZE, true, p.bg, |ui, o| {
            self.calm_body(ui, o, &p)
        })
    }

    /// The classic window again after the Calm one: its title bar back, no filter by type.
    pub(super) fn leave_calm(&mut self) {
        self.only = None;
        sheet::unmerge(crate::i18n::t("Link grabber"), &mut self.calm_view.merged);
    }

    fn calm_body(&mut self, ui: &mut Ui, o: Pos2, p: &Pal) -> Outcome<bool> {
        let (full, merged) = sheet::page(ui, crate::i18n::t("Link grabber"), o, SIZE);
        self.calm_view.merged |= merged;
        // Ctrl+V: the addresses in the pasted text (not while a box has the keys).
        let pasted: Option<String> = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Paste(t) => Some(t.clone()),
                _ => None,
            })
        });
        if let Some(t) = pasted.filter(|_| !self.editing) {
            let found = crate::transfer::import(&t);
            let from = crate::i18n::t("Pasted").to_owned();
            self.add(found, from, |_| false);
        }
        // A type filter left with nothing to show goes back to All.
        if let Some(c) = self.only
            && !self
                .links
                .iter()
                .any(|l| l.category() == c && !l.hidden(self.hide_pages, self.hide_images))
        {
            self.only = None;
        }
        let (x0, x1) = (full.left() + sheet::PAD, full.right() - sheet::PAD);
        let (ticked, shown, ticked_size, shown_size) = self.counts();

        // ---- header: how many files, from where -------------------------------------------
        // i18n: Link grabber: a package's row: {n} is its number of links
        let title = crate::i18n::tn(shown as u64, "{n} file", "{n} files");
        let source = self.source.clone();
        let size = shown_size.map(crate::model::size).unwrap_or_default();
        let mut meta: Vec<(&str, Color32)> = Vec::new();
        if !source.is_empty() {
            meta.push((source.as_str(), p.ink2));
        }
        if !size.is_empty() && shown > 0 {
            if !meta.is_empty() {
                meta.push(("  ·  ", p.ink3));
            }
            meta.push((size.as_str(), p.ink2));
        }
        sheet::header(
            ui,
            p,
            full,
            merged,
            sheet::Tile::Icon("link", ic::LINK),
            &title,
            &meta,
            "grabber",
        );

        // ---- the filter by type, Check all / Uncheck all ----------------------------------
        let bar_y = full.top() + sheet::HEAD_H + 6.0;
        let kinds = self.kinds();
        if !self.links.is_empty() {
            let mut items = vec![format!(
                "{} {}",
                // i18n: Calm Link grabber: the filter that shows every link, before their number ("All 8")
                crate::i18n::t("All"),
                crate::i18n::integer(kinds.iter().map(|k| k.1).sum::<usize>() as u64)
            )];
            items.extend(
                kinds
                    .iter()
                    .map(|(c, n)| format!("{} {}", c.shown(), crate::i18n::integer(*n as u64))),
            );
            let at = self
                .only
                .and_then(|c| kinds.iter().position(|k| k.0 == c))
                .map_or(0, |i| i + 1);
            // Only as many types as fit before the buttons: the rest are under All.
            let room = x1 - x0 - 200.0;
            let mut fit = items.len();
            while fit > 1 && sheet::seg_w(ui, &items[..fit]) > room {
                fit -= 1;
            }
            if fit > 1 || items.len() == 1 {
                let w = sheet::seg_w(ui, &items[..fit]);
                let rc = Rect::from_min_size(pos2(x0, bar_y), vec2(w, 28.0));
                if let Some(i) =
                    sheet::seg(ui, p, rc, &items[..fit], at, Id::unique("grabber-kind"))
                {
                    self.only = if i == 0 { None } else { Some(kinds[i - 1].0) };
                }
            }
        }
        // i18n: Link grabber button (IDM's): untick every link
        let none_t = crate::i18n::t("Uncheck all");
        // i18n: Link grabber button (IDM's): tick every link
        let all_t = crate::i18n::t("Check all");
        let any_links = shown > 0;
        let none_w = sheet::button_w(ui, none_t);
        let none_rc = Rect::from_min_size(pos2(x1 - none_w, bar_y), vec2(none_w, sheet::BTN_H));
        let all_w = sheet::button_w(ui, all_t);
        let all_rc = none_rc
            .translate(vec2(-all_w - 4.0, 0.0))
            .with_max_x(none_rc.left() - 4.0);
        if sheet::button(
            ui,
            p,
            all_rc,
            all_t,
            Btn::Ghost,
            any_links,
            Id::unique("grabber-all"),
        )
        .clicked()
        {
            let ks: Vec<usize> = (0..self.links.len())
                .filter(|&i| self.shows(&self.links[i]))
                .collect();
            for i in ks {
                self.links[i].on = true;
            }
        }
        if sheet::button(
            ui,
            p,
            none_rc,
            none_t,
            Btn::Ghost,
            any_links,
            Id::unique("grabber-none"),
        )
        .clicked()
        {
            self.links.iter_mut().for_each(|l| l.on = false);
        }

        // ---- the list ---------------------------------------------------------------------
        let foot_top = full.bottom() - sheet::FOOT_H;
        let has_pkg = self.current_package().is_some();
        let checks_h = 30.0;
        let card_h = if has_pkg { CARD_H + 12.0 } else { 0.0 };
        let list_top = bar_y + 36.0;
        let list_bottom = foot_top - 8.0 - card_h - checks_h;
        let list_rc = Rect::from_min_max(pos2(x0 - 8.0, list_top), pos2(x1 + 8.0, list_bottom));
        self.calm_list(ui, p, list_rc);

        // Under the list: Hide web pages, Hide images located on this web page.
        let cy = list_bottom + 6.0;
        let mut hide = self.hide_pages;
        let r = sheet::check_row(
            ui,
            p,
            pos2(x0, cy),
            &mut hide,
            // i18n: Link grabber check box (IDM's "Hide HTML files"): links to web pages are not shown
            crate::i18n::t("Hide web pages"),
            true,
            x0 + 200.0,
            Id::unique("grabber-hide-pages"),
        );
        self.hide_pages = hide;
        let mut hide = self.hide_images;
        sheet::check_row(
            ui,
            p,
            pos2(r.rect.right() + 22.0, cy),
            &mut hide,
            // i18n: Link grabber check box, ticked when it opens: the pictures shown on the browser's page (its images, not links to pictures), which "Download all links" sends with the links, are not shown
            crate::i18n::t("Hide images located on this web page"),
            true,
            x1,
            Id::unique("grabber-hide-images"),
        );

        // ---- the selected package ---------------------------------------------------------
        if has_pkg {
            let card = Rect::from_min_max(
                pos2(x0, cy + checks_h + 4.0),
                pos2(x1, cy + checks_h + 4.0 + CARD_H),
            );
            self.calm_package(ui, p, card);
        } else {
            self.editing = false;
        }

        // ---- the footer: what is chosen, Cancel, Add to queue, Start ----------------------
        let top = sheet::footer(ui, p, full);
        let count = crate::i18n::fmt(
            crate::i18n::t("{n} of {total} selected"),
            &[
                ("n", &crate::i18n::integer(ticked as u64)),
                ("total", &crate::i18n::integer(shown as u64)),
            ],
        );
        let any = ticked > 0;
        let (row, left) = sheet::buttons_right(
            ui,
            p,
            x1,
            top,
            &[
                // i18n: Link grabber button: download the ticked links now
                (crate::i18n::t("Start"), Btn::Primary, any),
                // i18n: Link grabber button: add the ticked links to the download queue without starting them (IDM's OK)
                (crate::i18n::t("Add to queue"), Btn::Normal, any),
                (crate::i18n::t("Cancel"), Btn::Ghost, true),
            ],
            "grabber",
        );
        let note = match ticked_size.filter(|_| any) {
            Some(b) => format!("{count}  ·  {}", crate::model::size(b)),
            None => count,
        };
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
        let (start, later, cancel) = (row[0].clicked(), row[1].clicked(), row[2].clicked());
        if cancel || crate::winui::escape_pressed(ui) {
            Outcome::Closed
        } else if any && (start || crate::winui::enter_pressed(ui)) {
            Outcome::Done(true)
        } else if any && later {
            Outcome::Done(false)
        } else {
            Outcome::Open
        }
    }

    /// The links shown and ticked, and their sizes added up (`None` while one is unknown).
    fn counts(&self) -> (usize, usize, Option<u64>, Option<u64>) {
        let mut out = (0, 0, Some(0u64), Some(0u64));
        for l in self.links.iter().filter(|l| self.shows(l)) {
            out.1 += 1;
            out.3 = out.3.zip(l.size).map(|(a, b)| a.saturating_add(b));
            if l.on {
                out.0 += 1;
                out.2 = out.2.zip(l.size).map(|(a, b)| a.saturating_add(b));
            }
        }
        out
    }

    /// The links' types (not counting the hidden web pages and pictures), with how many of
    /// each, in the order of the categories.
    fn kinds(&self) -> Vec<(Category, usize)> {
        let mut out: Vec<(Category, usize)> = Vec::new();
        for l in &self.links {
            if l.hidden(self.hide_pages, self.hide_images) {
                continue;
            }
            match out.iter_mut().find(|k| k.0 == l.category()) {
                Some(k) => k.1 += 1,
                None => out.push((l.category(), 1)),
            }
        }
        let order = |c: Category| {
            Category::BUILT_IN
                .iter()
                .position(|b| *b == c)
                .unwrap_or(match c {
                    Category::General => 100,
                    _ => 50,
                })
        };
        out.sort_by_key(|k| order(k.0));
        out
    }

    /// The package the card edits: the selected one, else the first that shows; none when
    /// nothing shows.
    fn current_package(&mut self) -> Option<usize> {
        let shown = self.shown();
        let has = |k: usize| shown.get(k).is_some_and(|s| s.links > 0);
        if !has(self.current) {
            self.current = (0..self.packages.len()).find(|k| has(*k)).unwrap_or(0);
        }
        has(self.current).then_some(self.current)
    }

    /// The rows: each package's row and (open) its links; with one package only its links.
    fn calm_rows(&self) -> (Vec<Row>, Vec<super::Shown>, bool) {
        let shown = self.shown();
        let mut by: Vec<Vec<usize>> = vec![Vec::new(); self.packages.len()];
        for (i, l) in self.links.iter().enumerate() {
            if self.shows(l) {
                by[l.pkg].push(i);
            }
        }
        let flat = shown.iter().filter(|s| s.links > 0).count() <= 1;
        let mut rows = Vec::new();
        for (k, links) in by.into_iter().enumerate() {
            if links.is_empty() {
                continue;
            }
            if !flat {
                rows.push(Row::Pkg(k));
            }
            if flat || self.packages[k].open {
                rows.extend(links.into_iter().map(Row::Link));
            }
        }
        (rows, shown, flat)
    }

    fn calm_list(&mut self, ui: &mut Ui, p: &Pal, rc: Rect) {
        if self.links.is_empty() {
            sheet::empty(
                ui,
                p,
                rc,
                ("link", ic::LINK),
                // i18n: Link grabber: the title in its empty list
                crate::i18n::t("No links yet"),
                // i18n: Link grabber, while it is empty
                crate::i18n::t(
                    "Paste links here (Ctrl+V), or send a page's links from the browser.",
                ),
            );
            return;
        }
        let (rows, shown, flat) = self.calm_rows();
        let mut toggle_link = None;
        let mut toggle_pkg = None;
        let mut flip = None;
        let mut st = std::mem::take(&mut self.calm_view.list);
        let ev = {
            let this = &*self;
            sheet::list(
                ui,
                p,
                rc,
                rows.len(),
                ROW_H,
                &mut st,
                "grabber",
                // i18n: what a screen reader calls Link grabber's list
                crate::i18n::t("Links"),
                |ui, k, row, _selected| match rows[k] {
                    Row::Pkg(n) => {
                        if this.calm_pkg_row(ui, p, row, n, shown[n]) {
                            toggle_pkg = Some(n);
                        }
                        let arrow = Rect::from_min_size(row.min, vec2(26.0, row.height()));
                        if ui
                            .interact(
                                arrow,
                                Id::unique(("grabber-calm-arrow", n)),
                                crate::winui::pointer_only(),
                            )
                            .clicked()
                        {
                            flip = Some(n);
                        }
                    }
                    Row::Link(i) => {
                        if this.calm_link_row(ui, p, row, i, !flat) {
                            toggle_link = Some(i);
                        }
                    }
                },
            )
        };
        self.calm_view.list = st;
        let at = |k: usize| rows.get(k).copied();
        if let Some(k) = ev.double_clicked {
            match at(k) {
                Some(Row::Pkg(n)) => flip = Some(n),
                Some(Row::Link(i)) => toggle_link = Some(i),
                None => {}
            }
        }
        if let Some(k) = ev.space {
            match at(k) {
                Some(Row::Pkg(n)) => toggle_pkg = Some(n),
                Some(Row::Link(i)) => toggle_link = Some(i),
                None => {}
            }
        }
        if let Some(Row::Pkg(n)) = ev.right.and_then(at)
            && !self.packages[n].open
        {
            flip = Some(n);
        }
        if let Some(Row::Pkg(n)) = ev.left.and_then(at)
            && self.packages[n].open
        {
            flip = Some(n);
        }
        if let Some(k) = self.calm_view.list.selected {
            match at(k) {
                Some(Row::Pkg(n)) => self.current = n,
                Some(Row::Link(i)) => self.current = self.links[i].pkg,
                None => self.calm_view.list.selected = None,
            }
        }
        if let Some(n) = flip {
            self.packages[n].open = !self.packages[n].open;
        }
        if let Some(n) = toggle_pkg {
            self.tick_package(n);
        }
        if let Some(i) = toggle_link {
            self.links[i].on = !self.links[i].on;
        }
    }

    /// A package's row: its arrow, box (mixed while only some of its links are ticked), folder,
    /// name, and how many files and bytes. Whether its box was clicked.
    fn calm_pkg_row(&self, ui: &mut Ui, p: &Pal, row: Rect, n: usize, s: super::Shown) -> bool {
        let pk = &self.packages[n];
        let painter = ui.painter().clone();
        let cy = row.center().y;
        let x = row.left() + 8.0;
        let (chev, body) = if pk.open {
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
        let tick = match (s.on, s.links) {
            (0, _) => Tick::Off,
            (a, b) if a == b => Tick::On,
            _ => Tick::Some,
        };
        let bx = Rect::from_min_size(pos2(x + 18.0, cy - 8.0), vec2(16.0, 16.0));
        let clicked = sheet::check_box(
            ui,
            p,
            bx,
            tick,
            true,
            Id::unique(("grabber-calm-pkg", n)),
            &pk.name,
        )
        .clicked();
        let tile = Rect::from_center_size(pos2(bx.right() + 22.0, cy), vec2(24.0, 24.0));
        painter.rect_filled(tile, egui::CornerRadius::same(7), p.soft);
        paint_icon(
            ui,
            &painter,
            "folder",
            ic::FOLDER,
            p.accent_text,
            Rect::from_center_size(tile.center(), vec2(14.0, 14.0)),
            1.8,
        );
        let files = crate::i18n::tn(s.links as u64, "{n} file", "{n} files");
        let what = match s.size {
            Some(b) => format!("{files} · {}", crate::model::size(b)),
            None => files,
        };
        let what_w = crate::app::calm::text_width(&painter, &what, 12.0);
        let nx = tile.right() + 10.0;
        let name = crate::i18n::isolate(&pk.name);
        let max = row.right() - 12.0 - what_w - 12.0 - nx;
        let g = crate::app::calm::line_galley_in(
            &painter,
            &[(name.as_str(), 13.0, p.ink)],
            max,
            crate::app::calm::Weight::Medium,
        );
        let nr = Rect::from_min_size(pos2(nx, (cy - g.size().y / 2.0).round()), g.size());
        let cut = g.elided;
        painter.galley(nr.min, g, p.ink);
        if cut && ui.rect_contains_pointer(nr) {
            crate::app::calm::tip(ui, p, nr, &pk.name);
        }
        sheet::text_right(&painter, row.right() - 12.0, cy, &what, 12.0, p.ink3);
        clicked
    }

    /// A link's row: its box, file icon, name, what looking it up found, and its size. Whether
    /// its box was clicked.
    fn calm_link_row(&self, ui: &mut Ui, p: &Pal, row: Rect, i: usize, indent: bool) -> bool {
        let l = &self.links[i];
        let painter = ui.painter().clone();
        let cy = row.center().y;
        let x = row.left() + if indent { 34.0 } else { 8.0 };
        let shown_name = l.shown_name();
        let bx = Rect::from_min_size(pos2(x, cy - 8.0), vec2(16.0, 16.0));
        let tick = if l.on { Tick::On } else { Tick::Off };
        let clicked = sheet::check_box(
            ui,
            p,
            bx,
            tick,
            true,
            Id::unique(("grabber-calm-link", i)),
            &shown_name,
        )
        .clicked();
        let icon = Rect::from_center_size(pos2(bx.right() + 21.0, cy), vec2(19.0, 23.0));
        if l.magnet {
            painter.rect_filled(
                icon.shrink2(vec2(-2.0, 0.5)),
                egui::CornerRadius::same(7),
                p.soft2,
            );
            paint_icon(
                ui,
                &painter,
                "magnet",
                ic::MAGNET,
                p.accent_text,
                Rect::from_center_size(icon.center(), vec2(13.0, 13.0)),
                1.8,
            );
        } else if l.is_page() {
            painter.rect_filled(
                icon.shrink2(vec2(-2.0, 0.5)),
                egui::CornerRadius::same(7),
                p.line,
            );
            paint_icon(
                ui,
                &painter,
                "link",
                ic::LINK,
                p.ink3,
                Rect::from_center_size(icon.center(), vec2(13.0, 13.0)),
                1.8,
            );
        } else {
            paint_file_icon(ui, &painter, icon, &l.name);
        }
        // What looking it up found, as the classic Status column says it.
        let state = if l.found.from_page && l.state == LinkState::Unchecked {
            crate::i18n::t("Not looked up").to_owned()
        } else if l.magnet && l.state == LinkState::Unchecked {
            crate::i18n::t("Magnet link").to_owned()
        } else {
            state_text(&l.state)
        };
        let full = match &l.state {
            LinkState::Failed { full, .. } => full.clone(),
            _ => state.clone(),
        };
        let ink = match l.state {
            LinkState::Online => p.ok,
            LinkState::Offline(_) | LinkState::Failed { .. } => p.bad,
            LinkState::NeedsLogin | LinkState::Busy => p.warn,
            _ => p.ink3,
        };
        let size = l.size.map(crate::model::size).unwrap_or_default();
        let size_w = 74.0;
        let right = row.right() - 12.0;
        sheet::text_right(&painter, right, cy, &size, 12.0, p.ink2);
        let state_w = crate::app::calm::text_width(&painter, &state, 11.5).min(150.0);
        let state_x = right - size_w - state_w;
        if !state.is_empty() {
            let g = crate::app::calm::line_galley(&painter, &[(state.as_str(), 11.5, ink)], 150.0);
            let r = Rect::from_min_size(pos2(state_x, (cy - g.size().y / 2.0).round()), g.size());
            painter.galley(r.min, g, ink);
            if full != state && ui.rect_contains_pointer(r) {
                crate::app::calm::tip(ui, p, r, &full);
            }
        }
        if l.state == LinkState::Checking {
            sheet::spinner(ui, p, pos2(state_x - 10.0, cy), 4.5);
        }
        let nx = icon.right() + 10.0;
        let name = crate::i18n::isolate(&shown_name);
        let ink = if l.on { p.ink } else { p.ink2 };
        sheet::line(ui, p, nx, cy, &name, 13.0, ink, state_x - 18.0 - nx);
        clicked
    }

    /// The selected package: its name and archive password, its folder and Browse, Extract when
    /// done and Delete archives after extracting.
    fn calm_package(&mut self, ui: &mut Ui, p: &Pal, card: Rect) {
        let painter = ui.painter().clone();
        sheet::card(&painter, p, card);
        // An empty folder's files go each to its category's folder, or all to General's with one
        // folder for every download (#1973), whose path the empty box then shows.
        let one = self.one_folder.then(|| {
            crate::model::save_folder(Category::General, true, &self.downloads, &self.dirs)
                .display()
                .to_string()
        });
        let k = self.current;
        let x0 = card.left() + 14.0;
        let x1 = card.right() - 14.0;
        // i18n: column title: file name
        let name_l = crate::i18n::t("Name");
        let folder_l = crate::i18n::t("Save to");
        let pw_l = crate::i18n::t("Password");
        let lw = sheet::label_w(ui, &[name_l, folder_l]);
        let fx = x0 + lw;
        // Row 1: the name, then the password.
        let y1 = card.top() + 12.0;
        let pw_lw = crate::app::calm::text_width(&painter, pw_l, 12.5) + 12.0;
        let pw_x = (fx + (x1 - fx) * 0.58).round();
        sheet::label(ui, p, x0, y1 + 15.0, name_l, lw - 8.0);
        let named = {
            let pk = &mut self.packages[k];
            sheet::input(
                ui,
                p,
                Rect::from_min_max(pos2(fx, y1), pos2(pw_x - 14.0, y1 + 30.0)),
                &mut pk.name,
                true,
                false,
                false,
                None,
                Id::unique("grabber-calm-name"),
                name_l,
            )
        };
        sheet::label(ui, p, pw_x, y1 + 15.0, pw_l, pw_lw);
        // i18n: what a screen reader calls Link grabber's password box
        let pw_name = crate::i18n::t("Archive password");
        let pw = {
            let pk = &mut self.packages[k];
            sheet::input(
                ui,
                p,
                Rect::from_min_max(pos2(pw_x + pw_lw, y1), pos2(x1, y1 + 30.0)),
                &mut pk.password,
                true,
                true,
                false,
                None,
                Id::unique("grabber-calm-password"),
                pw_name,
            )
        };
        ui.ctx().accesskit_node_builder(pw.id, |n| {
            n.set_author_id("grabber-password");
        });
        // Row 2: the folder, and Browse.
        let y2 = y1 + 38.0;
        sheet::label(ui, p, x0, y2 + 15.0, folder_l, lw - 8.0);
        // i18n: verb: choose a folder
        let browse_t = crate::i18n::t("Browse");
        let bw = sheet::button_w(ui, browse_t);
        // i18n: Link grabber, in the empty "Save to" box: each file goes to its category's folder (Options → Save to)
        let each = crate::i18n::t("Each file's category folder");
        let hint = one.as_deref().unwrap_or(each);
        let typed = {
            let pk = &mut self.packages[k];
            sheet::input(
                ui,
                p,
                Rect::from_min_max(pos2(fx, y2), pos2(x1 - bw - 8.0, y2 + 30.0)),
                &mut pk.folder,
                true,
                false,
                false,
                Some(hint),
                Id::unique("grabber-calm-folder"),
                folder_l,
            )
        };
        let browse_rc = Rect::from_min_size(pos2(x1 - bw, y2 + 1.0), vec2(bw, sheet::BTN_H));
        if sheet::button(
            ui,
            p,
            browse_rc,
            browse_t,
            Btn::Normal,
            true,
            Id::unique("grabber-calm-browse"),
        )
        .clicked()
        {
            let from = self.packages[k].folder.clone();
            crate::winui::start_pick(ui.ctx(), "grabber-folder", move || {
                rfd::FileDialog::new().set_directory(from).pick_folder()
            });
        }
        let mut chose = false;
        if let Some(dir) = crate::winui::picked(ui.ctx(), "grabber-folder") {
            self.packages[k].folder = dir.display().to_string();
            chose = true;
        }
        self.editing = named.has_focus() || typed.has_focus() || pw.has_focus();
        // Row 3: what becomes of its archives.
        let y3 = y2 + 44.0;
        let pk = &mut self.packages[k];
        let was = pk.extract;
        let mut extract = pk.extract;
        let r = sheet::check_row(
            ui,
            p,
            pos2(fx, y3),
            &mut extract,
            // i18n: Link grabber check box: extract the package's archives once they are downloaded
            crate::i18n::t("Extract when done"),
            true,
            x1,
            Id::unique("grabber-calm-extract"),
        );
        let mut delete = pk.delete;
        sheet::check_row(
            ui,
            p,
            pos2(r.rect.right() + 22.0, y3),
            &mut delete,
            // i18n: Link grabber check box: after extracting, the archives go to the Recycle Bin
            crate::i18n::t("Delete archives after extracting"),
            extract,
            x1,
            Id::unique("grabber-calm-delete"),
        );
        pk.extract = extract;
        pk.delete = delete;
        pk.folder_set |= typed.changed() || chose;
        pk.extract_set |= was != extract;
    }
}
