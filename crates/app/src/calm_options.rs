//! Options in the Calm design (View → Interface → Calm): the same settings as the classic
//! dialog's twelve pages, bound to the same fields and checked the same way, drawn as a list of
//! pages with cards of rows, a search field that finds a setting on any page, an Appearance page
//! and an About page with the update check. The entry dialogs (Site rules, DNS, Keys, Edit...)
//! are the classic ones. OK applies the draft as the classic dialog's OK does.

use egui::{
    Align, Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

use super::*;
use crate::app::calm::{Pal, alpha, bold, font, hex, ic, line_galley, paint_icon, pal, text_width};

/// The window's client size.
const SIZE: [f32; 2] = [860.0, 620.0];
const NAV_W: f32 = 184.0;
const BAR_H: f32 = 50.0;
const FOOT_H: f32 = 54.0;
/// The pages' numbers: the classic tabs' (0 General … 11 Remote), then Calm's own two.
pub(crate) const LOOK_PAGE: usize = 12;
pub(crate) const ABOUT_PAGE: usize = 13;
/// The navigation's order.
const ORDER: [usize; 14] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, LOOK_PAGE, ABOUT_PAGE];

/// What the app has now that the Appearance page shows (set by the app before each frame).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Look {
    pub interface: String,
    pub dark_mode_support: bool,
    pub always_dark: bool,
}

/// What the Calm pages ask the app to do at once (not on OK): the interface, light or dark, the
/// language picker, and closing for an update that is in place.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ask {
    Interface(&'static str),
    Mode {
        dark_mode_support: bool,
        always_dark: bool,
    },
    ChooseLanguage,
    RestartForUpdate,
}

/// About → Updates: where the check is.
#[derive(Default)]
enum Upd {
    #[default]
    Idle,
    Checking(crate::help::Slot),
    Latest,
    Failed(String),
    Found(crate::help::Release),
    Getting(crate::help::Release, crate::update::Job),
    /// In place: MDM closes for it at `at` (the new copy waits for it), or at once on Restart now.
    Ready(std::time::Instant),
    Opened,
    InstallFailed(crate::help::Release, String),
}

/// The Calm view's own state.
#[derive(Default)]
pub(crate) struct State {
    pub look: Look,
    pub rt: Option<tokio::runtime::Handle>,
    pub asks: Vec<Ask>,
    query: String,
    upd: Upd,
    /// Help → Check for updates opened this page: the check starts at once.
    pub check_now: bool,
}

impl State {
    pub(crate) fn new(look: Look) -> Self {
        State {
            look,
            ..Default::default()
        }
    }
}

/// Whether the interface is Calm.
pub(crate) fn on(look: &Look) -> bool {
    look.interface == "calm"
}

// ---- the window -------------------------------------------------------------------------------

impl OptionsDialog {
    /// The Calm window: `Done(())` on OK, `Closed` on Cancel, the close box or Escape.
    pub(super) fn calm_window(
        &mut self,
        ctx: &egui::Context,
        downloads: &std::path::Path,
        modal: bool,
    ) -> Outcome<()> {
        let p = pal();
        window(
            ctx,
            "options",
            "Mister Download Manager Configuration",
            SIZE,
            false,
            p.bg,
            |ui, o| self.calm_frame(ui, o, downloads, modal),
        )
    }

    /// The window's inside, its client area at `o`.
    fn calm_frame(
        &mut self,
        ui: &mut Ui,
        o: Pos2,
        downloads: &std::path::Path,
        modal: bool,
    ) -> Outcome<()> {
        let p = pal();
        // macOS: the title bar merged into the window (as Calm's main window), the window
        // buttons over the navigation column; the window's whole height is then ours.
        // (Set each frame: a reopened Options is a new window; the call only changes what differs.)
        #[cfg(target_os = "macos")]
        let merged =
            crate::unix::macos_unified_titlebar_of("Mister Download Manager Configuration", true);
        #[cfg(not(target_os = "macos"))]
        let merged = false;
        let full = if merged {
            ui.ctx().content_rect()
        } else {
            Rect::from_min_size(o, vec2(SIZE[0], SIZE[1]))
        };
        let painter = ui.painter().clone();
        // The navigation column.
        let nav = Rect::from_min_max(full.min, pos2(full.left() + NAV_W, full.bottom()));
        painter.rect_filled(nav, 0.0, p.side);
        painter.vline(nav.right(), nav.y_range(), Stroke::new(1.0, p.line));
        // The search field over the pages.
        let field = Rect::from_min_size(
            pos2(
                nav.right() + 20.0,
                full.top() + if merged { 12.0 } else { 11.0 },
            ),
            vec2(300.0, 28.0),
        );
        search_field(ui, &p, field, &mut self.calm.query);
        painter.hline(
            nav.right()..=full.right(),
            full.top() + BAR_H - 0.5,
            Stroke::new(1.0, p.line),
        );
        let finding = !self.calm.query.trim().is_empty();
        // The pages.
        let mut y = full.top() + if merged { 52.0 } else { 12.0 };
        for page in ORDER {
            let row = Rect::from_min_size(pos2(nav.left() + 10.0, y), vec2(NAV_W - 20.0, 30.0));
            if nav_item(ui, &p, row, page, !finding && self.page == page) {
                self.page = page;
                self.calm.query.clear();
            }
            y += 31.0;
        }
        // The page (or every page's matches).
        let body = Rect::from_min_max(
            pos2(nav.right() + 1.0, full.top() + BAR_H),
            pos2(full.right(), full.bottom() - FOOT_H),
        );
        self.calm_body(ui, &p, body, downloads);
        // The foot: Help, Cancel, OK.
        painter.hline(
            nav.right()..=full.right(),
            full.bottom() - FOOT_H + 0.5,
            Stroke::new(1.0, p.line),
        );
        let by = full.bottom() - FOOT_H / 2.0 - 14.0;
        let ok_t = crate::i18n::t("OK");
        let cancel_t = crate::i18n::t("Cancel");
        let ok_w = button_w(ui, ok_t).max(76.0);
        let cancel_w = button_w(ui, cancel_t).max(76.0);
        let ok_rc = Rect::from_min_size(pos2(full.right() - 20.0 - ok_w, by), vec2(ok_w, 28.0));
        let cancel_rc = Rect::from_min_size(
            pos2(ok_rc.left() - 8.0 - cancel_w, by),
            vec2(cancel_w, 28.0),
        );
        let ok = button(ui, &p, ok_rc, ok_t, true, true, "calm-opt-ok").clicked();
        let cancel = button(ui, &p, cancel_rc, cancel_t, true, false, "calm-opt-cancel").clicked();
        // i18n: noun: button that opens the help
        let help_t = crate::i18n::t("Help");
        let help_rc = Rect::from_min_size(
            pos2(nav.right() + 20.0, by),
            vec2(button_w(ui, help_t).max(64.0), 28.0),
        );
        if button(ui, &p, help_rc, help_t, true, false, "calm-opt-help").clicked() {
            crate::help::open_page("options.md");
        }
        let typing = ui.ctx().memory(|m| m.focused().is_some());
        if modal || select_open(ui) {
            Outcome::Open
        } else if cancel || (winui::escape_pressed(ui) && !self.recording_hotkey) {
            Outcome::Closed
        } else if ok || (!typing && winui::enter_pressed(ui)) {
            Outcome::Done(())
        } else {
            Outcome::Open
        }
    }

    fn calm_body(&mut self, ui: &mut Ui, p: &Pal, body: Rect, downloads: &std::path::Path) {
        let query = self.calm.query.trim().to_lowercase();
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(body)
                .layout(egui::Layout::top_down(Align::Min)),
        );
        child.set_clip_rect(body);
        child.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
        child.style_mut().spacing.scroll.bar_width = 6.0;
        let salt = if query.is_empty() {
            self.page
        } else {
            usize::MAX
        };
        egui::ScrollArea::vertical()
            .id_salt(("calm-opt-scroll", salt))
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                let left = ui.max_rect().left() + 28.0;
                let width = (ui.available_width() - 56.0).min(640.0);
                let top = ui.cursor().top();
                let mut r = Rows {
                    ui,
                    p: *p,
                    q: query.clone(),
                    x: left,
                    w: width,
                    y: top + 20.0,
                    title: None,
                    group: None,
                    card: None,
                    shown: 0,
                    any: false,
                    pages: 0,
                    n: 0,
                    key: String::new(),
                };
                if query.is_empty() {
                    self.calm_page(&mut r, self.page, downloads);
                } else {
                    for page in ORDER {
                        self.calm_page(&mut r, page, downloads);
                    }
                    if !r.any {
                        r.nothing_found();
                    }
                }
                let end = r.y + 40.0;
                let w = r.ui.available_width();
                r.ui.advance_cursor_after_rect(Rect::from_min_size(
                    pos2(left - 28.0, top),
                    vec2(w, end - top),
                ));
            });
    }

    fn calm_page(&mut self, r: &mut Rows, page: usize, downloads: &std::path::Path) {
        let (title, sub) = page_names(page);
        r.page(title, &sub);
        match page {
            0 => self.c_general(r),
            1 => self.c_file_types(r),
            2 => self.c_save_to(r, downloads),
            3 => self.c_downloads(r),
            4 => self.c_connection(r),
            5 => self.c_proxy(r),
            6 => self.c_logins(r),
            7 => self.c_accounts(r),
            8 => self.c_sounds(r),
            9 => self.c_regional(r),
            10 => self.c_archives(r),
            11 => self.c_remote(r),
            LOOK_PAGE => self.c_look(r),
            _ => self.c_about(r),
        }
        r.end_page();
    }
}

/// A page's name and the line under it.
fn page_names(page: usize) -> (&'static str, String) {
    let (t, s) = match page {
        0 => (
            // i18n: Calm Options: page name (the classic dialog's General tab)
            crate::i18n::t("General"),
            // i18n: Calm Options: the line under the General page's name
            crate::i18n::t("Startup, the notification area and the browsers."),
        ),
        1 => (
            // i18n: Calm Options: page name (the classic dialog's File types tab)
            crate::i18n::t("File types"),
            // i18n: Calm Options: the line under the File types page's name
            crate::i18n::t("What starts downloading on its own."),
        ),
        2 => (
            // i18n: Calm Options: page name (the classic dialog's Save to tab)
            crate::i18n::t("Save to"),
            // i18n: Calm Options: the line under the Save to page's name
            crate::i18n::t("Categories, file types and folders."),
        ),
        3 => (
            // i18n: Calm Options: page name (the classic dialog's Downloads tab)
            crate::i18n::t("Downloads"),
            // i18n: Calm Options: the line under the Downloads page's name
            crate::i18n::t("Dialogs and what happens when a link arrives."),
        ),
        4 => (
            // i18n: Calm Options: page name (the classic dialog's Connection tab)
            crate::i18n::t("Connection"),
            // i18n: Calm Options: the line under the Connection page's name
            crate::i18n::t("Connections, limits, DNS and site rules."),
        ),
        5 => (
            // i18n: Calm Options: page name (the classic dialog's Proxy / Socks tab)
            crate::i18n::t("Proxy"),
            // i18n: Calm Options: the line under the Proxy page's name
            crate::i18n::t("Proxy, SOCKS and the network adapter."),
        ),
        6 => (
            // i18n: Calm Options: page name (the classic dialog's Sites Logins tab)
            crate::i18n::t("Sites logins"),
            // i18n: Calm Options: the line under the Sites logins page's name
            crate::i18n::t("Passwords, cookies and certificates."),
        ),
        7 => (
            // i18n: Calm Options: page name (the classic dialog's Accounts tab)
            crate::i18n::t("Accounts"),
            // i18n: Calm Options: the line under the Accounts page's name
            crate::i18n::t("Debrid services."),
        ),
        8 => (
            // i18n: Calm Options: page name (the classic dialog's Sounds tab)
            crate::i18n::t("Sounds"),
            // i18n: Calm Options: the line under the Sounds page's name
            crate::i18n::t("A sound for each event."),
        ),
        9 => (
            // i18n: Calm Options: page name (the classic dialog's Regional tab)
            crate::i18n::t("Regional"),
            // i18n: Calm Options: the line under the Regional page's name
            crate::i18n::t("How dates and times are written."),
        ),
        10 => (
            // i18n: Calm Options: page name (the classic dialog's Archives tab)
            crate::i18n::t("Archives"),
            // i18n: Calm Options: the line under the Archives page's name
            crate::i18n::t("Extracting, and the link grabber."),
        ),
        11 => (
            // i18n: Calm Options: page name (the classic dialog's Remote tab)
            crate::i18n::t("Remote"),
            // i18n: Calm Options: the line under the Remote page's name
            crate::i18n::t("Control MDM from a phone on your network."),
        ),
        LOOK_PAGE => (
            // i18n: Calm Options: page name: the interface, light or dark, and the language
            crate::i18n::t("Appearance"),
            // i18n: Calm Options: the line under the Appearance page's name
            crate::i18n::t("Interface, theme and language."),
        ),
        _ => (
            // i18n: Calm Options: page name: the program's name, version, authors and updates
            crate::i18n::t("About"),
            "",
        ),
    };
    (t, s.to_owned())
}

/// A page's icon tile: its glyph and colour.
fn page_icon(page: usize) -> (&'static str, &'static str, Color32) {
    match page {
        0 => ("gear", GEAR, hex(0x8e8e93)),
        1 => ("doc", DOC, hex(0x3b82f6)),
        2 => ("folder", ic::FOLDER, hex(0x0ea5e9)),
        3 => ("down", ic::ALL, hex(0x22c55e)),
        4 => ("bolt", ic::BOLT, hex(0xf59e0b)),
        5 => ("shield", SHIELD, hex(0x14b8a6)),
        6 => ("padlock", ic::LOCK, hex(0x64748b)),
        7 => ("link", ic::LINK, hex(0x8b5cf6)),
        8 => ("music", MUSIC, hex(0xec4899)),
        9 => ("clock", ic::CLOCK, hex(0xf97316)),
        10 => ("zip", ZIP, hex(0xeab308)),
        11 => ("web", WEB, hex(0x06b6d4)),
        LOOK_PAGE => ("look", LOOK, hex(0x6366f1)),
        _ => ("info", INFO, hex(0x8e8e93)),
    }
}

const GEAR: &str = r#"<circle cx="12" cy="12" r="3"/><path d="M19 12a7 7 0 0 0-.1-1.2l2-1.5-2-3.4-2.3 1a7 7 0 0 0-2.1-1.2L14 3h-4l-.5 2.7a7 7 0 0 0-2.1 1.2l-2.3-1-2 3.4 2 1.5A7 7 0 0 0 5 12c0 .4 0 .8.1 1.2l-2 1.5 2 3.4 2.3-1c.6.5 1.3.9 2.1 1.2L10 21h4l.5-2.7c.8-.3 1.5-.7 2.1-1.2l2.3 1 2-3.4-2-1.5c.1-.4.1-.8.1-1.2z"/>"#;
const DOC: &str = r#"<path d="M7 3.5h7l4 4v13H7z"/><path d="M14 3.5v4h4M9.5 12.5h5M9.5 16h5"/>"#;
const SHIELD: &str =
    r#"<path d="M12 3.5 5 6v6c0 4 3 7 7 8.5 4-1.5 7-4.5 7-8.5V6z"/><path d="m9 12 2 2 4-4"/>"#;
const MUSIC: &str = r#"<path d="M9 18V6l10-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/>"#;
const ZIP: &str = r#"<path d="M7 3.5h10a1.5 1.5 0 0 1 1.5 1.5v14a1.5 1.5 0 0 1-1.5 1.5H7A1.5 1.5 0 0 1 5.5 19V5A1.5 1.5 0 0 1 7 3.5z"/><path d="M12 4v2m0 2v2m0 2v2"/>"#;
const WEB: &str = r#"<g transform="scale(1.5)"><circle cx="8" cy="8" r="6.25"/><path d="M1.9 8h12.2M8 1.75c1.9 1.8 2.8 3.9 2.8 6.25S9.9 12.45 8 14.25M8 1.75C6.1 3.55 5.2 5.65 5.2 8s.9 4.45 2.8 6.25"/></g>"#;
const LOOK: &str = r#"<rect x="3.5" y="5" width="17" height="14" rx="3"/><path d="M9.5 5v14"/><path d="M6 8.5h1.5M6 11h1.5"/>"#;
const INFO: &str = r#"<circle cx="12" cy="12" r="8"/><path d="M12 11v5M12 8h.01"/>"#;
pub(crate) const CHEVRON: &str = r#"<path d="m7 10 5 5 5-5"/>"#;

fn nav_item(ui: &mut Ui, p: &Pal, rc: Rect, page: usize, current: bool) -> bool {
    let resp = ui.interact(rc, Id::unique(("calm-opt-nav", page)), Sense::click());
    let painter = ui.painter();
    if current {
        painter.rect_filled(rc, CornerRadius::same(8), p.soft2);
    } else if resp.hovered() {
        painter.rect_filled(rc, CornerRadius::same(8), p.line);
    }
    let tile = Rect::from_min_size(
        pos2(rc.left() + 8.0, rc.center().y - 10.0),
        vec2(20.0, 20.0),
    );
    let (name, body, color) = page_icon(page);
    painter.rect_filled(tile, CornerRadius::same(6), color);
    paint_icon(
        ui,
        painter,
        name,
        body,
        Color32::WHITE,
        Rect::from_center_size(tile.center(), vec2(12.0, 12.0)),
        2.2,
    );
    let (title, _) = page_names(page);
    let g = line_galley(painter, &[(title, 12.5, p.ink)], rc.width() - 46.0);
    painter.galley(
        pos2(tile.right() + 9.0, rc.center().y - g.size().y / 2.0),
        g,
        p.ink,
    );
    resp.clicked()
}

fn search_field(ui: &mut Ui, p: &Pal, rc: Rect, query: &mut String) {
    let id = Id::unique("calm-opt-search");
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    let painter = ui.painter().clone();
    painter.rect(
        rc,
        CornerRadius::same(9),
        p.line,
        Stroke::new(
            1.0,
            if focused {
                p.accent
            } else {
                Color32::TRANSPARENT
            },
        ),
        StrokeKind::Inside,
    );
    paint_icon(
        ui,
        &painter,
        "search",
        ic::SEARCH,
        p.ink3,
        Rect::from_center_size(pos2(rc.left() + 18.0, rc.center().y), vec2(15.0, 15.0)),
        1.7,
    );
    // ⌘F (Ctrl+F) goes to the field.
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
        ui.ctx().memory_mut(|m| m.request_focus(id));
    }
    let text = Rect::from_min_max(
        pos2(rc.left() + 32.0, rc.top()),
        pos2(rc.right() - 40.0, rc.bottom()),
    );
    let edit = egui::TextEdit::singleline(query)
        .id(id)
        .frame(egui::Frame::NONE)
        .font(font(13.0))
        .text_color(p.ink)
        .align(Align2::LEFT_CENTER)
        // i18n: Calm Options: the placeholder of the field that finds a setting on any page
        .hint_text(crate::i18n::t("Search settings"))
        .desired_width(text.width());
    let resp = ui.put(text, edit);
    if resp.has_focus() && winui::take_key(ui, egui::Key::Escape) {
        query.clear();
        ui.ctx().memory_mut(|m| m.surrender_focus(id));
    }
    let key = if cfg!(target_os = "macos") {
        "⌘F"
    } else {
        "Ctrl+F"
    };
    let kw = text_width(&painter, key, 11.0) + 12.0;
    let k = Rect::from_min_size(
        pos2(rc.right() - 8.0 - kw, rc.center().y - 9.0),
        vec2(kw, 18.0),
    );
    painter.rect_stroke(
        k,
        CornerRadius::same(6),
        Stroke::new(1.0, p.line2),
        StrokeKind::Inside,
    );
    painter.text(k.center(), Align2::CENTER_CENTER, key, font(11.0), p.ink3);
}

// ---- rows -------------------------------------------------------------------------------------

struct Card {
    bg: egui::layers::ShapeIdx,
    top: f32,
    rows: usize,
}

/// The page being laid out: its title, groups, cards and rows, top to bottom; with a search, only
/// the rows whose words match, under their page's and group's names.
pub(crate) struct Rows<'u> {
    pub(crate) ui: &'u mut Ui,
    pub(crate) p: Pal,
    q: String,
    pub(crate) x: f32,
    pub(crate) w: f32,
    pub(crate) y: f32,
    /// The page's title and line, drawn with its first row shown (while searching).
    title: Option<(String, String)>,
    group: Option<String>,
    card: Option<Card>,
    /// Rows shown on this page.
    shown: usize,
    /// Rows shown on any page.
    any: bool,
    /// Pages shown.
    pages: usize,
    /// Rows opened so far this frame, and the page's name: the controls' ids.
    n: usize,
    key: String,
}

const PAD: f32 = 14.0;

impl Rows<'_> {
    /// The rows of a page of another Calm window (the Scheduler's), `w` wide from `x`, the
    /// first at `y`; `key` keeps its controls' ids apart from other pages'.
    pub(crate) fn new<'u>(ui: &'u mut Ui, p: Pal, x: f32, w: f32, y: f32, key: &str) -> Rows<'u> {
        Rows {
            ui,
            p,
            q: String::new(),
            x,
            w,
            y,
            title: None,
            group: None,
            card: None,
            shown: 0,
            any: false,
            pages: 0,
            n: 0,
            key: key.to_owned(),
        }
    }

    /// The id of the next row's control `kind`.
    pub(crate) fn next_id(&self, kind: &str) -> Id {
        Id::unique(("calm-opt", kind, self.key.as_str(), self.n + 1))
    }

    fn finding(&self) -> bool {
        !self.q.is_empty()
    }

    pub(crate) fn page(&mut self, title: &str, sub: &str) {
        self.key = title.to_owned();
        self.shown = 0;
        self.title = Some((title.to_owned(), sub.to_owned()));
        if !self.finding() {
            self.draw_title();
        }
    }

    fn draw_title(&mut self) {
        let Some((title, sub)) = self.title.take() else {
            return;
        };
        if self.pages > 0 {
            self.y += 30.0;
        }
        self.pages += 1;
        let painter = self.ui.painter().clone();
        painter.text(
            pos2(self.x, self.y),
            Align2::LEFT_TOP,
            title,
            bold(20.0),
            self.p.ink,
        );
        self.y += 27.0;
        if !sub.is_empty() {
            let g = self.wrap(&sub, 12.5, self.p.ink3, self.w);
            let h = g.size().y;
            painter.galley(pos2(self.x, self.y + 3.0), g, self.p.ink3);
            self.y += 3.0 + h + 4.0;
        }
    }

    fn wrap(&self, text: &str, size: f32, ink: Color32, w: f32) -> std::sync::Arc<egui::Galley> {
        let mut job = egui::text::LayoutJob::single_section(
            text.to_owned(),
            egui::TextFormat {
                font_id: font(size),
                color: ink,
                line_height: Some((size * 1.4).round()),
                ..Default::default()
            },
        );
        job.wrap.max_width = w.max(20.0);
        self.ui.painter().layout_job(job)
    }

    pub(crate) fn group(&mut self, label: &str) {
        self.close_card();
        self.group = Some(label.to_owned());
    }

    pub(crate) fn close_card(&mut self) {
        if let Some(card) = self.card.take() {
            let rc = Rect::from_min_max(pos2(self.x, card.top), pos2(self.x + self.w, self.y));
            let (fill, edge) = card_look(&self.p);
            self.ui.painter().set(
                card.bg,
                egui::epaint::RectShape::new(
                    rc,
                    CornerRadius::same(12),
                    fill,
                    Stroke::new(1.0, edge),
                    StrokeKind::Inside,
                ),
            );
        }
    }

    pub(crate) fn end_page(&mut self) {
        self.close_card();
        self.group = None;
        self.title = None;
    }

    fn matches(&self, words: &[&str]) -> bool {
        !self.finding() || words.iter().any(|w| w.to_lowercase().contains(&self.q))
    }

    /// Before a row is drawn: the page's title, the group's label and the card.
    fn open(&mut self) {
        self.draw_title();
        self.any = true;
        self.shown += 1;
        self.n += 1;
        if self.card.is_none() {
            self.y += 20.0;
            if let Some(label) = self.group.take().filter(|l| !l.is_empty()) {
                self.ui.painter().text(
                    pos2(self.x + 2.0, self.y),
                    Align2::LEFT_TOP,
                    label.to_uppercase(),
                    bold(11.0),
                    self.p.ink3,
                );
                self.y += 21.0;
            }
            let bg = self.ui.painter().add(egui::Shape::Noop);
            self.card = Some(Card {
                bg,
                top: self.y,
                rows: 0,
            });
        }
        if let Some(card) = &mut self.card {
            if card.rows > 0 {
                self.ui.painter().hline(
                    self.x + PAD..=self.x + self.w - PAD,
                    self.y,
                    Stroke::new(1.0, self.p.line),
                );
            }
            card.rows += 1;
        }
    }

    /// A row: its label and description at the left, a control `ctl_w` wide at the right
    /// (`ctl` draws it into its rect); `on` false greys the label. None when a search hides it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn item<R>(
        &mut self,
        label: &str,
        desc: &str,
        desc_ink: Option<Color32>,
        on: bool,
        ctl_w: f32,
        ctl_h: f32,
        ctl: impl FnOnce(&mut Ui, Rect) -> R,
    ) -> Option<R> {
        if !self.matches(&[label, desc]) {
            return None;
        }
        self.open();
        let text_w = self.w - 2.0 * PAD - if ctl_w > 0.0 { ctl_w + 20.0 } else { 0.0 };
        let lg = (!label.is_empty()).then(|| {
            self.wrap(
                label,
                13.0,
                if on { self.p.ink } else { self.p.ink3 },
                text_w,
            )
        });
        let dg = (!desc.is_empty())
            .then(|| self.wrap(desc, 11.5, desc_ink.unwrap_or(self.p.ink3), text_w));
        let text_h = lg.as_ref().map_or(0.0, |g| g.size().y)
            + dg.as_ref().map_or(0.0, |g| g.size().y)
            + if lg.is_some() && dg.is_some() {
                1.0
            } else {
                0.0
            };
        let h = (text_h + 18.0).max(42.0).max(ctl_h + 14.0);
        let mut ty = self.y + (h - text_h) / 2.0;
        let painter = self.ui.painter().clone();
        if let Some(g) = lg {
            let gh = g.size().y;
            painter.galley(pos2(self.x + PAD, ty), g, self.p.ink);
            ty += gh + 1.0;
        }
        if let Some(g) = dg {
            painter.galley(pos2(self.x + PAD, ty), g, self.p.ink3);
        }
        let rc = Rect::from_min_size(
            pos2(self.x + self.w - PAD - ctl_w, self.y + (h - ctl_h) / 2.0),
            vec2(ctl_w, ctl_h),
        );
        let out = ctl(self.ui, rc);
        self.y += h;
        Some(out)
    }

    /// A row with its control under its words, as wide as the card (a list, a text box).
    pub(crate) fn block<R>(
        &mut self,
        label: &str,
        desc: &str,
        ctl_h: f32,
        ctl: impl FnOnce(&mut Ui, Rect) -> R,
    ) -> Option<R> {
        if !self.matches(&[label, desc]) {
            return None;
        }
        self.open();
        let w = self.w - 2.0 * PAD;
        let painter = self.ui.painter().clone();
        self.y += 11.0;
        if !label.is_empty() {
            let g = self.wrap(label, 13.0, self.p.ink, w);
            let h = g.size().y;
            painter.galley(pos2(self.x + PAD, self.y), g, self.p.ink);
            self.y += h + 1.0;
        }
        if !desc.is_empty() {
            let g = self.wrap(desc, 11.5, self.p.ink3, w);
            let h = g.size().y;
            painter.galley(pos2(self.x + PAD, self.y), g, self.p.ink3);
            self.y += h;
        }
        if !label.is_empty() || !desc.is_empty() {
            self.y += 8.0;
        }
        let rc = Rect::from_min_size(pos2(self.x + PAD, self.y), vec2(w, ctl_h));
        let out = ctl(self.ui, rc);
        self.y += ctl_h + 11.0;
        Some(out)
    }

    /// A line of words alone (a note), in `ink`.
    pub(crate) fn note(&mut self, text: &str, ink: Color32) {
        if text.is_empty() || !self.matches(&[text]) {
            return;
        }
        self.open();
        let w = self.w - 2.0 * PAD;
        let g = self.wrap(text, 11.5, ink, w);
        let h = g.size().y;
        self.ui
            .painter()
            .galley(pos2(self.x + PAD, self.y + 10.0), g, ink);
        self.y += h + 20.0;
    }

    fn nothing_found(&mut self) {
        let rc = Rect::from_min_size(pos2(self.x, self.y + 10.0), vec2(self.w, 72.0));
        dashed_box(self.ui.painter(), rc, self.p.line2);
        let painter = self.ui.painter();
        painter.text(
            pos2(rc.center().x, rc.top() + 26.0),
            Align2::CENTER_CENTER,
            // i18n: Calm Options: shown when the search field matches no setting
            crate::i18n::t("No setting matches"),
            font(13.0),
            self.p.ink,
        );
        painter.text(
            pos2(rc.center().x, rc.top() + 46.0),
            Align2::CENTER_CENTER,
            // i18n: Calm Options: under "No setting matches"
            crate::i18n::t("Try another word."),
            font(11.5),
            self.p.ink3,
        );
        self.y = rc.bottom();
    }

    // -- rows of one kind --

    /// A switch row; true when it was flipped.
    pub(crate) fn switch(&mut self, label: &str, desc: &str, v: &mut bool, enabled: bool) -> bool {
        let p = self.p;
        let id = self.next_id("switch");
        self.item(label, desc, None, enabled, 32.0, 19.0, |ui, rc| {
            switch(ui, &p, rc, v, enabled, id)
        })
        .unwrap_or(false)
    }

    /// A row of buttons (label, enabled); the one clicked.
    pub(crate) fn buttons(
        &mut self,
        label: &str,
        desc: &str,
        on: bool,
        btns: &[(&str, bool)],
    ) -> Option<usize> {
        self.buttons_ink(label, desc, None, on, btns)
    }

    pub(crate) fn buttons_ink(
        &mut self,
        label: &str,
        desc: &str,
        desc_ink: Option<Color32>,
        on: bool,
        btns: &[(&str, bool)],
    ) -> Option<usize> {
        let p = self.p;
        let widths: Vec<f32> = btns.iter().map(|(b, _)| button_w(self.ui, b)).collect();
        let total = widths.iter().sum::<f32>() + 6.0 * (btns.len().saturating_sub(1)) as f32;
        let key = self.next_id("buttons");
        self.item(label, desc, desc_ink, on, total, 26.0, |ui, rc| {
            let mut x = rc.left();
            let mut hit = None;
            for (i, ((b, enabled), w)) in btns.iter().zip(&widths).enumerate() {
                let r = Rect::from_min_size(pos2(x, rc.top()), vec2(*w, 26.0));
                if button(ui, &p, r, b, *enabled, false, (key, i)).clicked() {
                    hit = Some(i);
                }
                x += w + 6.0;
            }
            hit
        })
        .flatten()
    }

    /// A row with a drop-down list; the item chosen.
    pub(crate) fn select(
        &mut self,
        label: &str,
        desc: &str,
        items: &[String],
        at: usize,
        enabled: bool,
        width: f32,
    ) -> Option<usize> {
        let p = self.p;
        let id = self.next_id("select");
        self.item(label, desc, None, enabled, width, 28.0, |ui, rc| {
            select(ui, &p, rc, id, items, at, enabled)
        })
        .flatten()
    }

    /// A row with a drop-down list and buttons after it: the item chosen, the button clicked.
    #[allow(clippy::too_many_arguments)]
    fn select_buttons(
        &mut self,
        label: &str,
        desc: &str,
        items: &[String],
        at: usize,
        enabled: bool,
        width: f32,
        btns: &[(&str, bool)],
    ) -> (Option<usize>, Option<usize>) {
        let p = self.p;
        let id = self.next_id("select");
        let widths: Vec<f32> = btns.iter().map(|(b, _)| button_w(self.ui, b)).collect();
        let total = width + widths.iter().map(|w| w + 6.0).sum::<f32>();
        self.item(label, desc, None, enabled, total, 28.0, |ui, rc| {
            let sel = Rect::from_min_size(rc.min, vec2(width, 28.0));
            let chosen = select(ui, &p, sel, id, items, at, enabled);
            let mut x = sel.right() + 6.0;
            let mut hit = None;
            for (i, ((b, on), w)) in btns.iter().zip(&widths).enumerate() {
                let r = Rect::from_min_size(pos2(x, rc.top() + 1.0), vec2(*w, 26.0));
                if button(ui, &p, r, b, *on, false, (id, i)).clicked() {
                    hit = Some(i);
                }
                x += w + 6.0;
            }
            (chosen, hit)
        })
        .unwrap_or((None, None))
    }

    /// A row with segments; the one chosen.
    pub(crate) fn seg(
        &mut self,
        label: &str,
        desc: &str,
        items: &[&str],
        at: usize,
        enabled: bool,
    ) -> Option<usize> {
        let p = self.p;
        let w = seg_w(self.ui, items);
        self.item(label, desc, None, enabled, w, 27.0, |ui, rc| {
            seg(ui, &p, rc, items, at, enabled, label)
        })
        .flatten()
    }

    /// A row with a text box `width` wide.
    pub(crate) fn input(
        &mut self,
        label: &str,
        desc: &str,
        v: &mut String,
        enabled: bool,
        width: f32,
        masked: bool,
    ) {
        let p = self.p;
        let id = self.next_id("input");
        self.item(label, desc, None, enabled, width, 28.0, |ui, rc| {
            input(ui, &p, rc, v, enabled, masked, id)
        });
    }

    /// A row with a number box.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn number(
        &mut self,
        label: &str,
        desc: &str,
        v: &mut String,
        min: u64,
        max: u64,
        enabled: bool,
    ) {
        let p = self.p;
        let id = self.next_id("number");
        self.item(label, desc, None, enabled, 84.0, 28.0, |ui, rc| {
            number(ui, &p, rc, v, min, max, enabled, id)
        });
    }

    /// A row that is a sentence with number or text boxes in it (`slots`: name, width), the
    /// switch `check` before it when given. The boxes' rects, in `slots`' order.
    pub(crate) fn sentence(
        &mut self,
        template: &str,
        slots: &[(&str, f32)],
        check: Option<(&mut bool, bool)>,
        enabled: bool,
        desc: &str,
    ) -> Option<Vec<Rect>> {
        let names: Vec<&str> = slots.iter().map(|(n, _)| *n).collect();
        let pieces: Vec<winui::Piece> = winui::sentence_pieces(template, &names)
            .into_iter()
            .flatten()
            .collect();
        let words: String = pieces
            .iter()
            .filter_map(|p| match p {
                winui::Piece::Text(t) => Some(*t),
                winui::Piece::Slot(_) => None,
            })
            .collect::<Vec<_>>()
            .join(" ");
        if !self.matches(&[&words, desc]) {
            return None;
        }
        self.open();
        let p = self.p;
        let w = self.w - 2.0 * PAD;
        let dg = (!desc.is_empty()).then(|| self.wrap(desc, 11.5, p.ink3, w));
        let h = 42.0 + dg.as_ref().map_or(0.0, |g| g.size().y + 2.0);
        let cy = self.y + 21.0;
        let painter = self.ui.painter().clone();
        let mut x = self.x + PAD;
        let ink = if enabled { p.ink } else { p.ink3 };
        let mut rects = vec![Rect::NOTHING; slots.len()];
        if let Some((v, on)) = check {
            let rc = Rect::from_min_size(
                pos2(self.x + self.w - PAD - 32.0, cy - 9.5),
                vec2(32.0, 19.0),
            );
            switch(
                self.ui,
                &p,
                rc,
                v,
                on,
                Id::unique(("calm-opt", "sentence", self.key.as_str(), self.n)),
            );
        }
        for piece in &pieces {
            match piece {
                winui::Piece::Text(t) => {
                    let tw = text_width(&painter, t, 13.0);
                    painter.text(pos2(x, cy), Align2::LEFT_CENTER, *t, font(13.0), ink);
                    x += tw + 7.0;
                }
                winui::Piece::Slot(name) => {
                    if let Some(i) = slots.iter().position(|(n, _)| n == name) {
                        rects[i] = Rect::from_min_size(pos2(x, cy - 14.0), vec2(slots[i].1, 28.0));
                        x += slots[i].1 + 7.0;
                    }
                }
            }
        }
        if let Some(g) = dg {
            painter.galley(pos2(self.x + PAD, self.y + 38.0), g, p.ink3);
        }
        self.y += h;
        Some(rects)
    }
}

/// A card's fill and edge (`.scard`).
pub(crate) fn card_look(p: &Pal) -> (Color32, Color32) {
    if p.dark {
        (p.line, p.line)
    } else {
        (alpha(Color32::WHITE, 0.6), p.line2)
    }
}

fn dashed_box(painter: &egui::Painter, rc: Rect, ink: Color32) {
    let s = Stroke::new(1.0, ink);
    let pts = [
        rc.left_top(),
        rc.right_top(),
        rc.right_bottom(),
        rc.left_bottom(),
        rc.left_top(),
    ];
    for w in pts.windows(2) {
        painter.extend(egui::Shape::dashed_line(&[w[0], w[1]], s, 4.0, 3.0));
    }
}

// ---- controls ---------------------------------------------------------------------------------

pub(crate) fn switch(ui: &mut Ui, p: &Pal, rc: Rect, v: &mut bool, enabled: bool, id: Id) -> bool {
    let resp = ui.interact(
        rc,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let mut flipped = false;
    if enabled && resp.clicked() {
        *v = !*v;
        flipped = true;
    }
    let t = ui.ctx().animate_bool_with_time(id.with("anim"), *v, 0.18);
    let off = p.line2;
    let fill = lerp_color(off, p.accent, t);
    let a = if enabled { 1.0 } else { 0.45 };
    let painter = ui.painter();
    painter.rect_filled(rc, CornerRadius::same(10), alpha_mul(fill, a));
    let knob = pos2(rc.left() + 9.5 + 13.0 * t, rc.center().y);
    painter.circle_filled(knob + vec2(0.0, 0.5), 7.8, alpha(Color32::BLACK, 0.18 * a));
    painter.circle_filled(
        knob,
        7.5,
        alpha_mul(Color32::WHITE, if enabled { 1.0 } else { 0.8 }),
    );
    if resp.has_focus() {
        painter.rect_stroke(
            rc.expand(2.0),
            CornerRadius::same(12),
            Stroke::new(2.0, p.accent),
            StrokeKind::Outside,
        );
    }
    flipped
}

pub(crate) fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}

fn alpha_mul(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a)
}

pub(crate) fn button_w(ui: &Ui, label: &str) -> f32 {
    (text_width(ui.painter(), label, 12.0) + 24.0).ceil()
}

pub(crate) fn button(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    label: &str,
    enabled: bool,
    primary: bool,
    salt: impl std::hash::Hash + std::fmt::Debug,
) -> egui::Response {
    let resp = ui.interact(
        rc,
        Id::unique(("calm-opt-button", salt)),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let painter = ui.painter();
    let hover = enabled && resp.hovered();
    let (fill, edge, ink) = if primary {
        let f = if hover {
            lerp_color(p.accent, Color32::BLACK, 0.12)
        } else {
            p.accent
        };
        (f, Color32::TRANSPARENT, Color32::WHITE)
    } else {
        let f = if hover {
            lerp_color(p.bg, p.ink, 0.06)
        } else {
            p.bg
        };
        (f, p.line2, if enabled { p.ink } else { p.ink3 })
    };
    let a = if enabled { 1.0 } else { 0.55 };
    painter.rect(
        rc,
        CornerRadius::same(7),
        alpha_mul(fill, a),
        Stroke::new(1.0, edge),
        StrokeKind::Inside,
    );
    let g = line_galley(painter, &[(label, 12.0, ink)], rc.width() - 12.0);
    painter.galley(rc.center() - g.size() / 2.0, g, ink);
    if resp.has_focus() {
        painter.rect_stroke(
            rc.expand(2.0),
            CornerRadius::same(9),
            Stroke::new(2.0, p.accent),
            StrokeKind::Outside,
        );
    }
    resp
}

pub(crate) fn seg_w(ui: &Ui, items: &[&str]) -> f32 {
    items
        .iter()
        .map(|s| text_width(ui.painter(), s, 12.0) + 20.0)
        .sum::<f32>()
        + 2.0 * (items.len().saturating_sub(1)) as f32
        + 4.0
}

pub(crate) fn seg(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    items: &[&str],
    at: usize,
    enabled: bool,
    key: &str,
) -> Option<usize> {
    let painter = ui.painter().clone();
    painter.rect_filled(rc, CornerRadius::same(8), p.line);
    let mut x = rc.left() + 2.0;
    let mut out = None;
    for (i, s) in items.iter().enumerate() {
        let w = text_width(&painter, s, 12.0) + 20.0;
        let r = Rect::from_min_size(pos2(x, rc.top() + 2.0), vec2(w, rc.height() - 4.0));
        let resp = ui.interact(
            r,
            Id::unique(("calm-opt-seg", key, i)),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let on = i == at;
        if on {
            painter.rect_filled(
                r.translate(vec2(0.0, 1.0)),
                CornerRadius::same(6),
                alpha(Color32::BLACK, 0.10),
            );
            painter.rect_filled(
                r,
                CornerRadius::same(6),
                if p.dark {
                    lerp_color(p.bg, Color32::WHITE, 0.14)
                } else {
                    Color32::WHITE
                },
            );
        } else if enabled && resp.hovered() {
            painter.rect_filled(r, CornerRadius::same(6), p.line);
        }
        let ink = if !enabled {
            p.ink3
        } else if on {
            p.ink
        } else {
            p.ink2
        };
        painter.text(r.center(), Align2::CENTER_CENTER, *s, font(12.0), ink);
        if enabled && resp.clicked() && !on {
            out = Some(i);
        }
        x += w + 2.0;
    }
    out
}

fn open_key() -> Id {
    Id::unique("calm-opt-select-open")
}

pub(crate) fn select_open(ui: &Ui) -> bool {
    ui.ctx().data(|d| d.get_temp::<Id>(open_key())).is_some()
}

/// A drop-down list: the current item and a chevron; a click lists the items under it.
pub(crate) fn select(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    id: Id,
    items: &[String],
    at: usize,
    enabled: bool,
) -> Option<usize> {
    let resp = ui.interact(
        rc,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let painter = ui.painter().clone();
    let a = if enabled { 1.0 } else { 0.55 };
    let open = ui.ctx().data(|d| d.get_temp::<Id>(open_key())) == Some(id);
    painter.rect(
        rc,
        CornerRadius::same(7),
        alpha_mul(p.bg, a),
        Stroke::new(1.0, if open { p.accent } else { p.line2 }),
        StrokeKind::Inside,
    );
    let ink = if enabled { p.ink } else { p.ink3 };
    let current = items.get(at).map(String::as_str).unwrap_or("");
    let g = line_galley(&painter, &[(current, 12.5, ink)], rc.width() - 34.0);
    painter.galley(
        pos2(rc.left() + 9.0, rc.center().y - g.size().y / 2.0),
        g,
        ink,
    );
    paint_icon(
        ui,
        &painter,
        "chevron",
        CHEVRON,
        p.ink3,
        Rect::from_center_size(pos2(rc.right() - 13.0, rc.center().y), vec2(13.0, 13.0)),
        2.0,
    );
    if enabled && resp.clicked() {
        ui.ctx().data_mut(|d| {
            if open {
                d.remove::<Id>(open_key());
            } else {
                d.insert_temp(open_key(), id);
            }
        });
    }
    if !open {
        return None;
    }
    let mut chosen = None;
    let row_h = 26.0;
    let list_h = (items.len() as f32 * row_h + 8.0).min(280.0);
    let width = rc.width().max(
        items
            .iter()
            .map(|s| text_width(&painter, s, 12.5) + 40.0)
            .fold(0.0, f32::max)
            .min(420.0),
    );
    let screen = ui.ctx().content_rect();
    let mut at_pos = pos2(rc.left(), rc.bottom() + 4.0);
    if at_pos.y + list_h > screen.bottom() - 8.0 {
        at_pos.y = (rc.top() - 4.0 - list_h).max(screen.top() + 8.0);
    }
    at_pos.x = at_pos.x.min(screen.right() - width - 8.0);
    let area = egui::Area::new(id.with("pop"))
        .order(egui::Order::Foreground)
        .fixed_pos(at_pos)
        .show(ui.ctx(), |ui| {
            let frame = Rect::from_min_size(at_pos, vec2(width, list_h));
            let pp = ui.painter();
            pp.rect_filled(
                frame.translate(vec2(0.0, 6.0)).expand(2.0),
                CornerRadius::same(12),
                alpha(Color32::BLACK, if p.dark { 0.35 } else { 0.10 }),
            );
            pp.rect(
                frame,
                CornerRadius::same(10),
                if p.dark {
                    lerp_color(p.bg, Color32::WHITE, 0.06)
                } else {
                    Color32::WHITE
                },
                Stroke::new(1.0, p.line2),
                StrokeKind::Inside,
            );
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(frame.shrink(4.0)));
            inner.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
            egui::ScrollArea::vertical()
                .id_salt(id.with("pop-scroll"))
                .max_height(list_h - 8.0)
                .auto_shrink([false, true])
                .show(&mut inner, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    for (i, s) in items.iter().enumerate() {
                        let (r, resp) =
                            ui.allocate_exact_size(vec2(width - 8.0, row_h), Sense::click());
                        let lp = ui.painter();
                        if resp.hovered() {
                            lp.rect_filled(r, CornerRadius::same(6), p.soft2);
                        }
                        if i == at {
                            paint_icon(
                                ui,
                                lp,
                                "check",
                                ic::CHECK,
                                p.accent_text,
                                Rect::from_center_size(
                                    pos2(r.left() + 12.0, r.center().y),
                                    vec2(13.0, 13.0),
                                ),
                                2.0,
                            );
                        }
                        let g = line_galley(lp, &[(s, 12.5, p.ink)], r.width() - 32.0);
                        lp.galley(
                            pos2(r.left() + 24.0, r.center().y - g.size().y / 2.0),
                            g,
                            p.ink,
                        );
                        if resp.clicked() {
                            chosen = Some(i);
                        }
                    }
                });
        });
    let outside = ui.input(|i| i.pointer.any_click())
        && !area
            .response
            .rect
            .contains(ui.input(|i| i.pointer.interact_pos().unwrap_or_default()))
        && !resp.clicked();
    if chosen.is_some() || outside || winui::take_key(ui, egui::Key::Escape) {
        ui.ctx().data_mut(|d| d.remove::<Id>(open_key()));
    }
    chosen.filter(|i| *i != at)
}

pub(crate) fn input_frame(ui: &Ui, p: &Pal, rc: Rect, enabled: bool, focused: bool, bad: bool) {
    let painter = ui.painter();
    if focused {
        painter.rect_filled(rc.expand(3.0), CornerRadius::same(10), p.soft2);
    }
    let edge = if bad {
        p.bad
    } else if focused {
        p.accent
    } else {
        p.line2
    };
    painter.rect(
        rc,
        CornerRadius::same(7),
        alpha_mul(p.bg, if enabled { 1.0 } else { 0.55 }),
        Stroke::new(1.0, edge),
        StrokeKind::Inside,
    );
}

pub(crate) fn input(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    v: &mut String,
    enabled: bool,
    masked: bool,
    id: Id,
) -> egui::Response {
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    input_frame(ui, p, rc, enabled, focused, false);
    let edit = egui::TextEdit::singleline(v)
        .id(id)
        .frame(egui::Frame::NONE)
        .font(font(12.5))
        .text_color(if enabled { p.ink } else { p.ink3 })
        .align(Align2::LEFT_CENTER)
        .password(masked)
        .interactive(enabled)
        .desired_width(rc.width() - 18.0);
    ui.put(rc.shrink2(vec2(9.0, 0.0)), edit)
}

/// A whole number box in `min..=max`, as the classic one: digits only, Up and Down step it, left
/// it comes back into the range; red while out of it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn number(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    v: &mut String,
    min: u64,
    max: u64,
    enabled: bool,
    id: Id,
) -> egui::Response {
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    let ok = v.parse::<u64>().is_ok_and(|n| (min..=max).contains(&n));
    input_frame(ui, p, rc, enabled, focused, enabled && !ok);
    let edit = egui::TextEdit::singleline(v)
        .id(id)
        .frame(egui::Frame::NONE)
        .font(font(12.5))
        .text_color(if enabled { p.ink } else { p.ink3 })
        .align(Align2::RIGHT_CENTER)
        .interactive(enabled)
        .desired_width(rc.width() - 18.0);
    let resp = ui.put(rc.shrink2(vec2(9.0, 0.0)), edit);
    v.retain(|c| c.is_ascii_digit());
    v.truncate(max.to_string().len());
    if resp.has_focus() {
        let n = v.parse::<u64>().unwrap_or(min) as i64;
        let step = if winui::take_key(ui, egui::Key::ArrowUp) {
            1
        } else if winui::take_key(ui, egui::Key::ArrowDown) {
            -1
        } else {
            0
        };
        if step != 0 {
            *v = (n + step).clamp(min as i64, max as i64).to_string();
        }
    }
    if resp.lost_focus() {
        *v = winui::number_in(v, min, max).to_string();
    }
    resp
}

fn area(ui: &mut Ui, p: &Pal, rc: Rect, v: &mut String, enabled: bool, id: Id) {
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    input_frame(ui, p, rc, enabled, focused, false);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rc.shrink2(vec2(10.0, 7.0))));
    child.set_clip_rect(rc.shrink(1.0));
    egui::ScrollArea::vertical()
        .id_salt(id.with("scroll"))
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.add(
                egui::TextEdit::multiline(v)
                    .id(id)
                    .frame(egui::Frame::NONE)
                    .font(egui::FontId::monospace(11.5))
                    .text_color(if enabled { p.ink } else { p.ink3 })
                    .interactive(enabled)
                    .desired_width(rc.width() - 20.0)
                    .desired_rows(3),
            );
        });
}

/// Read-only text in a box (a category's file types, an address).
fn readonly(ui: &Ui, p: &Pal, rc: Rect, text: &str) {
    let painter = ui.painter();
    painter.rect(
        rc,
        CornerRadius::same(7),
        p.line,
        Stroke::NONE,
        StrokeKind::Inside,
    );
    let g = line_galley(painter, &[(text, 12.0, p.ink2)], rc.width() - 18.0);
    painter.galley(
        pos2(rc.left() + 9.0, rc.center().y - g.size().y / 2.0),
        g,
        p.ink2,
    );
}

/// A slider over `min..=max`; the new value while dragged or clicked.
fn slider(ui: &mut Ui, p: &Pal, rc: Rect, v: u32, min: u32, max: u32, id: Id) -> Option<u32> {
    let resp = ui.interact(rc, id, Sense::click_and_drag());
    let painter = ui.painter();
    let track = Rect::from_center_size(rc.center(), vec2(rc.width() - 16.0, 4.0));
    let t = if max > min {
        (v.clamp(min, max) - min) as f32 / (max - min) as f32
    } else {
        0.0
    };
    painter.rect_filled(track, CornerRadius::same(2), p.line2);
    let x = track.left() + track.width() * t;
    painter.rect_filled(
        Rect::from_min_max(track.min, pos2(x, track.bottom())),
        CornerRadius::same(2),
        p.accent,
    );
    painter.circle(
        pos2(x, rc.center().y),
        8.0,
        Color32::WHITE,
        Stroke::new(1.0, p.line2),
    );
    if (resp.dragged() || resp.clicked())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
        let n = min + ((max - min) as f32 * t).round() as u32;
        if n != v {
            return Some(n);
        }
    }
    None
}

/// Toggle chips (General's browsers).
fn chips_height(ui: &Ui, names: &[String], w: f32) -> f32 {
    let mut x = 0.0;
    let mut rows = 1.0;
    for n in names {
        let cw = text_width(ui.painter(), n, 12.0) + 24.0;
        if x > 0.0 && x + cw > w {
            rows += 1.0;
            x = 0.0;
        }
        x += cw + 6.0;
    }
    rows * 28.0 - 6.0 + 0.0
}

fn chips(ui: &mut Ui, p: &Pal, rc: Rect, items: &mut [(String, bool)]) {
    let painter = ui.painter().clone();
    let (mut x, mut y) = (rc.left(), rc.top());
    for (i, (name, on)) in items.iter_mut().enumerate() {
        let cw = text_width(&painter, name, 12.0) + 24.0;
        if x > rc.left() && x + cw > rc.right() {
            x = rc.left();
            y += 28.0;
        }
        let r = Rect::from_min_size(pos2(x, y), vec2(cw, 22.0));
        let resp = ui.interact(r, Id::unique(("calm-opt-chip", i)), Sense::click());
        if resp.clicked() {
            *on = !*on;
        }
        let (fill, edge, ink) = if *on {
            (p.soft2, Color32::TRANSPARENT, p.accent_text)
        } else {
            (
                if resp.hovered() {
                    p.line
                } else {
                    Color32::TRANSPARENT
                },
                p.line2,
                p.ink2,
            )
        };
        painter.rect(
            r,
            CornerRadius::same(11),
            fill,
            Stroke::new(1.0, edge),
            StrokeKind::Inside,
        );
        painter.text(
            r.center(),
            Align2::CENTER_CENTER,
            name.as_str(),
            font(12.0),
            ink,
        );
        x += cw + 6.0;
    }
}

const TROW: f32 = 28.0;
/// Rows a table shows before it scrolls.
const TMAX: usize = 6;

fn table_height(rows: usize) -> f32 {
    TROW + TROW * rows.clamp(1, TMAX) as f32
}

/// A list of rows with columns (`cols`: title, share of the width); a click selects a row. The
/// row double-clicked, if any.
fn table(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    cols: &[(&str, f32)],
    rows: &[Vec<String>],
    sel: &mut Option<usize>,
    key: &str,
) -> Option<usize> {
    let painter = ui.painter().clone();
    painter.rect(
        rc,
        CornerRadius::same(10),
        p.bg,
        Stroke::new(1.0, p.line),
        StrokeKind::Inside,
    );
    let head = Rect::from_min_size(rc.min, vec2(rc.width(), TROW));
    painter.rect_filled(
        head,
        CornerRadius {
            nw: 10,
            ne: 10,
            sw: 0,
            se: 0,
        },
        p.line,
    );
    let xs: Vec<f32> = {
        let inner = rc.width() - 24.0;
        let mut acc = rc.left() + 12.0;
        cols.iter()
            .map(|(_, share)| {
                let x = acc;
                acc += inner * share;
                x
            })
            .collect()
    };
    let col_w = |i: usize| {
        let next = xs.get(i + 1).copied().unwrap_or(rc.right() - 12.0);
        next - xs[i] - 10.0
    };
    for (i, (t, _)) in cols.iter().enumerate() {
        let g = line_galley(&painter, &[(t, 11.5, p.ink3)], col_w(i));
        painter.galley(pos2(xs[i], head.center().y - g.size().y / 2.0), g, p.ink3);
    }
    let body = Rect::from_min_max(
        pos2(rc.left() + 1.0, head.bottom()),
        pos2(rc.right() - 1.0, rc.bottom() - 1.0),
    );
    let mut dbl = None;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
    child.set_clip_rect(body);
    child.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
    egui::ScrollArea::vertical()
        .id_salt(("calm-opt-table", key))
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            for (i, row) in rows.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(body.width(), TROW), Sense::click());
                let lp = ui.painter();
                if *sel == Some(i) {
                    lp.rect_filled(r, 0.0, p.soft2);
                } else if resp.hovered() {
                    lp.rect_filled(r, 0.0, p.line);
                }
                if i > 0 {
                    lp.hline(r.x_range(), r.top(), Stroke::new(1.0, p.line));
                }
                for (c, cell) in row.iter().enumerate().take(cols.len()) {
                    let g = line_galley(lp, &[(cell, 12.0, p.ink)], col_w(c));
                    lp.galley(pos2(xs[c], r.center().y - g.size().y / 2.0), g, p.ink);
                }
                if resp.clicked() {
                    *sel = Some(i);
                }
                if resp.double_clicked() {
                    *sel = Some(i);
                    dbl = Some(i);
                }
            }
        });
    dbl
}

/// The empty state in a table's place: its title and line, in a dashed box.
pub(crate) fn empty(ui: &Ui, p: &Pal, rc: Rect, title: &str, line: &str) {
    let painter = ui.painter();
    dashed_box(painter, rc, p.line2);
    painter.text(
        pos2(rc.center().x, rc.center().y - 9.0),
        Align2::CENTER_CENTER,
        title,
        font(13.0),
        p.ink,
    );
    painter.text(
        pos2(rc.center().x, rc.center().y + 10.0),
        Align2::CENTER_CENTER,
        line,
        font(11.5),
        p.ink3,
    );
}

/// A label without the colon a classic caption ends with ("Port:" → "Port").
pub(crate) fn bare(s: &str) -> &str {
    s.trim_end().trim_end_matches([':', '：']).trim_end()
}

// ---- pages ------------------------------------------------------------------------------------

impl OptionsDialog {
    fn c_general(&mut self, r: &mut Rows) {
        let portable = mdm_ipc::portable_dir().is_some();
        if portable {
            self.s.launch_on_startup = false;
        }
        let tray = crate::tray::available();
        // i18n: Calm Options → General: group of the settings for starting MDM and its icon in the notification area (menu bar on macOS)
        r.group(crate::i18n::t("Startup and the notification area"));
        let start_tip = if crate::can_start_in_tray() {
            crate::i18n::t("Started with the computer, it waits in the notification area")
        } else {
            crate::i18n::t(
                "Started with the computer, it starts minimized: no notification area shows its icon here",
            )
        };
        r.switch(
            crate::i18n::t("Launch Mister Download Manager on startup"),
            start_tip,
            &mut self.s.launch_on_startup,
            !portable,
        );
        r.switch(
            crate::i18n::t("Minimize to the notification area"),
            "",
            &mut self.s.minimize_to_tray,
            tray,
        );
        r.switch(
            crate::i18n::t("Keep running when closing the window"),
            crate::i18n::t(
                "Checked, closing the window keeps MDM running: it hides in the notification area when available, or minimizes to the taskbar otherwise, and downloads continue; unchecked, closing quits MDM",
            ),
            &mut self.s.close_to_tray,
            tray,
        );
        r.switch(
            crate::i18n::t("Show downloads when the notification area icon is clicked"),
            crate::i18n::t(
                "Checked, a click on MDM's icon shows what is downloading, with Pause and Cancel, and a double click opens the window; unchecked, a click shows or hides the window",
            ),
            &mut self.s.tray_panel,
            tray,
        );
        r.switch(
            crate::i18n::t("Confirm before deleting downloads"),
            "",
            &mut self.s.confirm_delete,
            true,
        );
        r.switch(
            crate::i18n::t("Keep private-window downloads in the list"),
            crate::i18n::t(
                "Checked, downloads from a browser's private window are saved in the list and are still there when MDM restarts; unchecked, they are kept in memory only and are gone when MDM closes. Their cookies are never saved",
            ),
            &mut self.s.keep_private_downloads,
            true,
        );
        r.switch(
            crate::i18n::t("Offer to download links copied to the clipboard"),
            "",
            &mut self.s.clipboard_autostart,
            true,
        );
        self.c_hotkey(r);
        // i18n: Calm Options → General: group of the browser integration settings
        r.group(crate::i18n::t("Browser integration"));
        r.switch(
            crate::i18n::t("Use advanced browser integration"),
            "",
            &mut self.s.advanced_integration,
            true,
        );
        // An IDM-era Chrome policy with no meaning for MDM's extension: shown greyed (D-021).
        let mut mv2 = self.s.mv2_extensions;
        r.switch(
            crate::i18n::t("Extend the availability of Manifest 2 Chrome extensions"),
            "",
            &mut mv2,
            false,
        );
        let p = r.p;
        let names: Vec<String> = self.s.browsers.iter().map(|(n, _)| n.clone()).collect();
        let h = chips_height(r.ui, &names, r.w - 2.0 * PAD);
        let browsers = &mut self.s.browsers;
        r.block(
            bare(crate::i18n::t(
                "Capture downloads from the following browsers:",
            )),
            "",
            h,
            |ui, rc| chips(ui, &p, rc, browsers),
        );
        let test = crate::i18n::t("Test browser integration...");
        if let Some(i) = r.buttons(
            bare(test).trim_end_matches('.'),
            "",
            true,
            &[(test, true), (crate::i18n::t("Add browser..."), false)],
        ) && i == 0
        {
            self.sub = Some(Sub::Test(crate::extension::Tester::new(
                self.s.advanced_integration,
            )));
        }
        if r.buttons(
            crate::i18n::t("Customize keys to prevent or force downloading with MDM"),
            "",
            true,
            &[(crate::i18n::t("Keys..."), true)],
        )
        .is_some()
        {
            self.sub = Some(Sub::Keys(self.s.capture_opened));
        }
        r.buttons(
            crate::i18n::t("Customize MDM menu items in context menu of browsers"),
            "",
            false,
            // i18n: verb: edit the item
            &[(crate::i18n::t("Edit..."), false)],
        );
        if r.buttons(
            crate::i18n::t("Customize MDM Download panels in browsers"),
            "",
            true,
            // i18n: verb: edit the item
            &[(crate::i18n::t("Edit..."), true)],
        )
        .is_some()
        {
            self.sub = Some(Sub::Panels(
                self.s.video_panel,
                PanelSize::of(&self.s),
                mdm_ipc::capture::clean_video_panel_scale(self.s.video_panel_scale),
                self.s.video_panel_sites.clone(),
                String::new(),
            ));
        }
    }

    /// General → Shortcut to show or hide window (#558): the recorder and Clear, as the classic.
    fn c_hotkey(&mut self, r: &mut Rows) {
        let s = &mut self.s;
        let supported = cfg!(any(windows, target_os = "macos"));
        let taken = supported
            && self.hotkey_taken
            && !self.recording_hotkey
            && !s.show_hide_hotkey.is_empty();
        let label = bare(crate::i18n::t("Shortcut to show or hide window:"));
        let (desc, desc_ink) = if taken {
            (
                crate::i18n::t("This shortcut is already in use"),
                Some(r.p.bad),
            )
        } else if !supported {
            (crate::i18n::t("Windows and macOS"), None)
        } else {
            ("", None)
        };
        let shown = if self.recording_hotkey {
            None
        } else if s.show_hide_hotkey.is_empty() {
            Some(crate::i18n::t("None").to_owned())
        } else {
            Some(crate::i18n::ltr(
                &crate::hotkey::Shortcut::parse(&s.show_hide_hotkey).map_or_else(
                    || s.show_hide_hotkey.clone(),
                    crate::hotkey::Shortcut::display,
                ),
            ))
        };
        let p = r.p;
        let clear_t = crate::i18n::t("Clear");
        let clear_w = button_w(r.ui, clear_t);
        let recording = &mut self.recording_hotkey;
        r.item(
            label,
            desc,
            desc_ink,
            supported,
            140.0 + 6.0 + clear_w,
            28.0,
            |ui, rc| {
                let box_rc = Rect::from_min_size(rc.min, vec2(140.0, 28.0));
                let resp = ui.interact(
                    box_rc,
                    Id::unique("calm-opt-hotkey"),
                    if supported {
                        Sense::click()
                    } else {
                        Sense::hover()
                    },
                );
                if supported && resp.clicked() {
                    *recording = !*recording;
                }
                if supported && *recording {
                    match ui.input(crate::hotkey::capture_from_egui) {
                        crate::hotkey::CaptureEvent::Recorded(sc) => {
                            s.show_hide_hotkey = sc.canonical();
                            *recording = false;
                            winui::take_key(ui, egui::Key::Escape);
                            winui::take_key(ui, egui::Key::Enter);
                        }
                        crate::hotkey::CaptureEvent::Clear => {
                            s.show_hide_hotkey.clear();
                            *recording = false;
                            winui::take_key(ui, egui::Key::Escape);
                        }
                        crate::hotkey::CaptureEvent::Cancel => {
                            *recording = false;
                            winui::take_key(ui, egui::Key::Escape);
                        }
                        crate::hotkey::CaptureEvent::None => {
                            if ui.input(|i| i.pointer.any_pressed()) && !resp.hovered() {
                                *recording = false;
                            }
                        }
                    }
                }
                input_frame(ui, &p, box_rc, supported, *recording, taken);
                let (text, ink) = match &shown {
                    _ if *recording => {
                        match ui.input(|i| crate::hotkey::pending_modifiers_preview(i.modifiers)) {
                            Some(mods) => (crate::i18n::ltr(&mods), p.ink),
                            None => (crate::i18n::t("Press keys...").to_owned(), p.ink3),
                        }
                    }
                    Some(t) if s.show_hide_hotkey.is_empty() => (t.clone(), p.ink3),
                    Some(t) => (t.clone(), if taken { p.bad } else { p.ink }),
                    None => (String::new(), p.ink),
                };
                let painter = ui.painter();
                let g = line_galley(painter, &[(&text, 12.5, ink)], box_rc.width() - 18.0);
                painter.galley(
                    pos2(box_rc.left() + 9.0, box_rc.center().y - g.size().y / 2.0),
                    g,
                    ink,
                );
                let clear_on = supported && (!s.show_hide_hotkey.is_empty() || *recording);
                let crc = Rect::from_min_size(
                    pos2(box_rc.right() + 6.0, rc.top() + 1.0),
                    vec2(clear_w, 26.0),
                );
                if button(ui, &p, crc, clear_t, clear_on, false, "hotkey-clear").clicked() {
                    s.show_hide_hotkey.clear();
                    *recording = false;
                }
            },
        );
    }

    fn c_file_types(&mut self, r: &mut Rows) {
        let p = r.p;
        // i18n: Calm Options → File types: group of the file types downloaded at once
        r.group(crate::i18n::t("Start automatically"));
        let types = &mut self.s.auto_types;
        r.block(
            crate::i18n::t("Automatically start downloading the following file types:"),
            "",
            78.0,
            |ui, rc| area(ui, &p, rc, types, true, Id::unique("calm-opt-auto-types")),
        );
        // i18n: button: put back the default list
        let default_t = crate::i18n::t("Default");
        if r.buttons("", "", true, &[(default_t, true)]).is_some() {
            self.s.auto_types = settings::DEFAULT_AUTO_TYPES.into();
        }
        // i18n: Calm Options → File types: group of the sites and addresses left to the browser
        r.group(crate::i18n::t("Leave to the browser"));
        let sites = &mut self.s.excluded_sites;
        r.block(
            crate::i18n::t("Don't start downloading automatically from the following sites:"),
            crate::i18n::t("(separate names by spaces)"),
            56.0,
            |ui, rc| area(ui, &p, rc, sites, true, Id::unique("calm-opt-excluded")),
        );
        if r.buttons("", "", true, &[(default_t, true)]).is_some() {
            self.s.excluded_sites = settings::DEFAULT_EXCLUDED_SITES.into();
        }
        if r.buttons(
            crate::i18n::t("Don't start downloading automatically from the following addresses:"),
            "",
            true,
            &[(crate::i18n::t("Edit list ..."), true)],
        )
        .is_some()
        {
            self.sub = Some(Sub::Addresses(self.s.excluded_addresses.join("\n")));
        }
        r.number(
            bare(crate::i18n::t(
                "Don't take files smaller than (KB, 0 = any size):",
            )),
            "",
            &mut self.min_kb,
            0,
            10_000_000,
            true,
        );
    }

    fn c_save_to(&mut self, r: &mut Rows, downloads: &std::path::Path) {
        let p = r.p;
        // i18n: noun: label before the list of categories
        let cat_label = crate::i18n::t("Category");
        r.group(cat_label);
        let cats = Category::all();
        self.category = self.category.min(cats.len() - 1);
        let names: Vec<String> = cats.iter().map(|c| c.label().into_owned()).collect();
        // i18n: button: create a new item
        let new_t = crate::i18n::t("New");
        // i18n: verb: edit the item
        let edit_t = crate::i18n::t("Edit...");
        let (chosen, clicked) = r.select_buttons(
            cat_label,
            "",
            &names,
            self.category,
            true,
            200.0,
            &[(new_t, true), (edit_t, true)],
        );
        if let Some(i) = chosen {
            self.commit_cat_dir(downloads);
            self.category = i;
            self.cat_dir = display_dir(&self.s.category_dir(cats[i], downloads));
        }
        match clicked {
            Some(0) => {
                self.commit_cat_dir(downloads);
                self.cat_edit = Some(crate::categories::CategoryDialog::new());
            }
            Some(_) => {
                self.commit_cat_dir(downloads);
                let cat = cats[self.category];
                let folder = self.s.category_dir(cat, downloads);
                self.cat_edit = Some(crate::categories::CategoryDialog::edit(cat, &folder));
            }
            None => {}
        }
        let cat = cats[self.category];
        let label = cat.shown();
        let with_category = |template: &str| crate::i18n::fmt(template, &[("category", &label)]);
        let general = Category::General.shown();
        let with_general = |template: &str| crate::i18n::fmt(template, &[("category", &general)]);
        let locked = self.s.one_folder && cat != Category::General;
        let types = cat.types_text();
        r.block(
            &with_category(crate::i18n::t(
                "Automatically put in \"{category}\" category the following file types:",
            )),
            "",
            28.0,
            |ui, rc| readonly(ui, &p, rc, &types),
        );
        let dir_line = with_category(crate::i18n::t(
            "Default download directory for \"{category}\" category",
        ));
        // i18n: verb: choose a folder
        let browse_t = crate::i18n::t("Browse");
        let bw = button_w(r.ui, browse_t);
        let mut one = display_dir(&self.s.category_dir(Category::General, downloads));
        let cat_dir = &mut self.cat_dir;
        let mut browse = false;
        r.block(&dir_line, "", 28.0, |ui, rc| {
            let field = Rect::from_min_max(rc.min, pos2(rc.right() - bw - 8.0, rc.bottom()));
            if locked {
                input(
                    ui,
                    &p,
                    field,
                    &mut one,
                    false,
                    false,
                    Id::unique("calm-opt-catdir"),
                );
            } else {
                input(
                    ui,
                    &p,
                    field,
                    cat_dir,
                    true,
                    false,
                    Id::unique("calm-opt-catdir"),
                );
            }
            let b = Rect::from_min_size(pos2(rc.right() - bw, rc.top() + 1.0), vec2(bw, 26.0));
            browse = button(ui, &p, b, browse_t, !locked, false, "catdir-browse").clicked();
        });
        if browse && !locked {
            let (title, from) = (dir_line.clone(), self.cat_dir.clone());
            winui::start_pick(r.ui.ctx(), "options-category-folder", move || {
                crate::winui::file_dialog(&title)
                    .set_directory(from)
                    .pick_folder()
            });
        }
        if let Some(dir) = winui::picked(r.ui.ctx(), "options-category-folder")
            && !locked
        {
            self.cat_dir = display_dir(&dir);
        }
        if !locked {
            self.commit_cat_dir(downloads);
        }
        let template = crate::i18n::t("Change folder for \"{category}\" category on last selected");
        let line = if self.s.one_folder {
            with_general(template)
        } else {
            with_category(template)
        };
        r.switch(&line, "", &mut self.s.change_folder_on_last, true);
        let one_line = with_general(crate::i18n::t(
            "Save every download in \"{category}\" category's folder",
        ));
        r.switch(
            &one_line,
            crate::i18n::t(
                "New downloads of every category go to this one folder; their categories still sort the list. A download's folder can still be changed in the window that starts it, and the downloads already in the list stay where they are.",
            ),
            &mut self.s.one_folder,
            true,
        );
        // i18n: Calm Options → Save to: group of the settings about the downloaded files
        r.group(crate::i18n::t("Files"));
        r.switch(
            crate::i18n::t("Set file creation date as provided by the server"),
            "",
            &mut self.s.set_creation_date,
            true,
        );
        #[cfg(windows)]
        let tip = crate::i18n::t(
            "Windows checks the files marked this way: SmartScreen before a program first runs, Office's Protected View before a document opens. Unticked, or under Windows' policy \"Do not preserve zone information in file attachments\", no download is marked.",
        );
        #[cfg(target_os = "macos")]
        let tip = crate::i18n::t(
            "macOS checks the files marked this way: Gatekeeper before a program first opens. Unticked, no download is marked.",
        );
        #[cfg(all(unix, not(target_os = "macos")))]
        let tip = crate::i18n::t(
            "File managers show where the files marked this way came from. Unticked, no download is marked.",
        );
        r.switch(
            crate::i18n::t("Mark downloaded files as coming from the internet"),
            tip,
            &mut self.s.mark_downloads,
            true,
        );
        r.item(
            crate::i18n::t("Temporary directory"),
            crate::i18n::t("Not used: file parts are written next to the file"),
            None,
            false,
            0.0,
            0.0,
            |_, _| {},
        );
        let restore = crate::i18n::t("Restore the built-in categories");
        if r.buttons(
            restore,
            &crate::categories::restored_names(),
            true,
            // i18n: Calm Options → Save to: button that brings back the built-in categories (asks first)
            &[(crate::i18n::t("Restore..."), true)],
        )
        .is_some()
        {
            self.commit_cat_dir(downloads);
            let text = crate::i18n::fmt(
                crate::i18n::t(
                    "Bring back {names} as they were shipped: their names, file types and folders? Your own categories, General and Torrents stay as they are. Downloads already moved to General stay there.",
                ),
                &[("names", &crate::categories::restored_names())],
            );
            self.restore_ask = Some(crate::dialogs::Confirm::new(
                crate::i18n::mark("Restore the built-in categories"),
                text,
            ));
        }
    }

    fn c_downloads(&mut self, r: &mut Rows) {
        let p = r.p;
        // i18n: Calm Options → Downloads: group of the dialogs a download shows
        r.group(crate::i18n::t("Dialogs"));
        // i18n: verb: edit the item
        let edit_t = crate::i18n::t("Edit...");
        if r.buttons(
            crate::i18n::t("Customize \"Download progress\" dialog"),
            "",
            true,
            &[(edit_t, true)],
        )
        .is_some()
        {
            self.sub = Some(Sub::Progress {
                show: self.s.show_progress,
                minimized: self.s.show_progress_minimized,
            });
        }
        let s = &mut self.s;
        r.switch(
            crate::i18n::t("Show start download dialog"),
            "",
            &mut s.show_start_dialog,
            true,
        );
        let on = s.show_start_dialog;
        r.switch(
            crate::i18n::t("Do not start downloading, only add files to the queue"),
            "",
            &mut s.only_add_to_queue,
            !on,
        );
        r.switch(
            crate::i18n::t("Show download complete dialog"),
            "",
            &mut s.show_complete,
            true,
        );
        r.switch(
            crate::i18n::t("Don't show pop-ups while a full-screen app or presentation is running"),
            crate::i18n::t(
                "\"Download complete\" and the other windows MDM opens by itself wait while a full-screen game, app or video, a presentation or the locked screen is on, and show when you're back. The windows you open yourself, and links from your browser, always show",
            ),
            &mut s.hold_popups,
            true,
        );
        if let Some(until) = self.snoozed_until {
            let line = snooze_text(until);
            // i18n: link after "Download complete is snoozed until 14:30": ends the snooze now
            let resume = crate::i18n::t("Resume now");
            if r.buttons(&line, "", true, &[(resume, true)]).is_some() {
                self.resume_snooze = true;
                r.ui.ctx().request_repaint();
            }
        } else {
            r.note(
                crate::i18n::t("Note: These settings don't relate to queue processing"),
                p.ink3,
            );
        }
        let s = &mut self.s;
        // i18n: Calm Options → Downloads: group of the settings for adding downloads
        r.group(crate::i18n::t("While adding"));
        r.switch(
            crate::i18n::t(
                "Start downloading immediately while displaying \"Download File Info\" dialog",
            ),
            "",
            &mut s.start_immediately,
            true,
        );
        r.switch(
            crate::i18n::t("Show queue selection panel on pressing \"Download Later\" button"),
            "",
            &mut s.queue_panel_later,
            true,
        );
        r.switch(
            crate::i18n::t("Show queue selection panel on closing batch download dialogs"),
            "",
            &mut s.queue_panel_batch,
            true,
        );
        r.switch(
            crate::i18n::t("Ignore file modification time changes when resuming a download"),
            "",
            &mut s.ignore_mtime,
            true,
        );
        let dup: Vec<String> = DUPLICATE
            .iter()
            .map(|d| crate::i18n::t(d).to_owned())
            .collect();
        if let Some(i) = r.select(
            bare(crate::i18n::t("If a duplicate download link is added:")),
            "",
            &dup,
            s.duplicate_action as usize,
            true,
            280.0,
        ) {
            s.duplicate_action = i as u8;
        }
        // User-Agent (#668): Automatic (the default browser's) or the one typed.
        let agent = mdm_engine::agent::automatic();
        let tip = match mdm_engine::agent::automatic_browser() {
            Some(browser) => crate::i18n::fmt(
                crate::i18n::t("Your default browser's User-Agent: {browser}"),
                &[("browser", &browser)],
            ),
            None if mdm_engine::agent::looked_for() => crate::i18n::t(
                "Your default browser isn't one MDM knows: a current Chrome's User-Agent",
            )
            .to_owned(),
            None => crate::i18n::t("Looking for your default browser...").to_owned(),
        };
        let auto_t = crate::i18n::t("Automatic");
        // i18n: Calm Options → Downloads → User-Agent: the one typed in the box instead of the automatic one
        let custom_t = crate::i18n::t("Custom");
        let ua_label = bare(crate::i18n::t("User-Agent for manually added downloads:"));
        if let Some(i) = r.seg(
            ua_label,
            &tip,
            &[auto_t, custom_t],
            usize::from(!self.ua_auto),
            true,
        ) {
            self.ua_auto = i == 0;
            self.s.user_agent = if self.ua_auto {
                String::new()
            } else {
                agent.clone()
            };
        }
        let mut shown = agent;
        let ua_auto = self.ua_auto;
        let ua = &mut self.s.user_agent;
        r.block("", "", 28.0, |ui, rc| {
            if ua_auto {
                input(
                    ui,
                    &p,
                    rc,
                    &mut shown,
                    false,
                    false,
                    Id::unique("calm-opt-ua"),
                );
            } else {
                input(ui, &p, rc, ua, true, false, Id::unique("calm-opt-ua"));
            }
        });
        // i18n: Calm Options → Downloads: group of the virus checking setting
        r.group(crate::i18n::t("Safety"));
        r.buttons(
            crate::i18n::t("Virus checking settings"),
            "",
            false,
            &[(edit_t, false)],
        );
    }

    fn c_connection(&mut self, r: &mut Rows) {
        let p = r.p;
        r.group(crate::i18n::t("Max. connections number"));
        let limit = self.s.connection_limit();
        let at: u32 = self.conns.parse().unwrap_or(8).clamp(1, limit);
        let conns = &mut self.conns;
        r.item(
            crate::i18n::t("Default max. conn. number"),
            "",
            None,
            true,
            240.0,
            28.0,
            |ui, rc| {
                let s_rc = Rect::from_min_size(rc.min, vec2(150.0, 28.0));
                if let Some(n) = slider(
                    ui,
                    &p,
                    s_rc,
                    at,
                    1,
                    limit,
                    Id::unique("calm-opt-conns-slider"),
                ) {
                    *conns = n.to_string();
                }
                let n_rc = Rect::from_min_size(pos2(rc.right() - 76.0, rc.top()), vec2(76.0, 28.0));
                number(
                    ui,
                    &p,
                    n_rc,
                    conns,
                    1,
                    u64::from(limit),
                    true,
                    Id::unique("calm-opt-conns"),
                );
            },
        );
        let locked = mdm_engine::download::MAX_CONNECTIONS;
        let line = crate::i18n::fmt(
            crate::i18n::t("Allow more than {n} connections"),
            &[("n", &crate::i18n::integer(locked as u64))],
        );
        let was = self.s.many_connections;
        r.switch(&line, "", &mut self.s.many_connections, true);
        if was && !self.s.many_connections {
            if self.conns.parse::<u32>().is_ok_and(|n| n > locked) {
                self.conns = locked.to_string();
            }
            for (_, n) in &mut self.s.conn_exceptions {
                *n = (*n).min(locked);
            }
        }
        let rows: Vec<Vec<String>> = self
            .s
            .conn_exceptions
            .iter()
            .map(|(server, n)| vec![crate::i18n::ltr(server), n.to_string()])
            .chain(
                self.learned
                    .iter()
                    .filter(|(h, _)| {
                        !self
                            .s
                            .conn_exceptions
                            .iter()
                            .any(|(s, _)| s.eq_ignore_ascii_case(h))
                    })
                    .map(|(h, n)| {
                        let auto = crate::i18n::t("{n} (auto)");
                        vec![
                            crate::i18n::ltr(h),
                            crate::i18n::fmt(auto, &[("n", &crate::i18n::integer(u64::from(*n)))]),
                        ]
                    }),
            )
            .collect();
        let sel = &mut self.exc_rows.selected;
        let cols = [
            (crate::i18n::t("Server"), 0.7),
            (crate::i18n::t("Number"), 0.3),
        ];
        let dbl = r
            .block(
                bare(crate::i18n::t("Exceptions:")),
                "",
                table_height(rows.len()),
                |ui, rc| table(ui, &p, rc, &cols, &rows, sel, "exceptions"),
            )
            .flatten();
        let sel = self
            .exc_rows
            .selected
            .filter(|i| *i < self.s.conn_exceptions.len());
        let new_t = crate::i18n::t("New");
        let del_t = crate::i18n::t("Delete");
        let edit_t = crate::i18n::t("Edit");
        match r.buttons(
            "",
            "",
            true,
            &[
                (new_t, true),
                (edit_t, sel.is_some()),
                (del_t, sel.is_some()),
            ],
        ) {
            Some(0) => self.sub = Some(Sub::Exception(None, String::new(), "1".into())),
            Some(1) => {
                if let Some(i) = sel {
                    let (server, n) = self.s.conn_exceptions[i].clone();
                    self.sub = Some(Sub::Exception(Some(i), server, n.to_string()));
                }
            }
            Some(_) => {
                if let Some(i) = sel {
                    self.s.conn_exceptions.remove(i);
                    self.exc_rows.selected = None;
                }
            }
            None => {}
        }
        if let (Some(d), Some(i)) = (dbl, sel)
            && d == i
        {
            let (server, n) = self.s.conn_exceptions[i].clone();
            self.sub = Some(Sub::Exception(Some(i), server, n.to_string()));
        }
        // i18n: Calm Options → Connection: group of the download limits
        r.group(crate::i18n::t("Limits"));
        r.switch(
            crate::i18n::t("Download limits"),
            "",
            &mut self.s.limits_on,
            true,
        );
        let on = self.s.limits_on;
        if let Some(boxes) = r.sentence(
            crate::i18n::t(crate::quota::LIMITS_SENTENCE),
            &[("mb", 76.0), ("hours", 60.0)],
            None,
            on,
            "",
        ) {
            number(
                r.ui,
                &p,
                boxes[0],
                &mut self.mb,
                1,
                999_999,
                on,
                Id::unique("calm-opt-mb"),
            );
            number(
                r.ui,
                &p,
                boxes[1],
                &mut self.hours,
                1,
                999,
                on,
                Id::unique("calm-opt-hours"),
            );
        }
        r.switch(
            crate::i18n::t("Show warning before stopping downloads"),
            "",
            &mut self.s.limits_warn,
            on,
        );
        // i18n: Calm Options → Connection: group of DNS and Site rules
        r.group(crate::i18n::t("Network"));
        let names = dns_names();
        let (chosen, clicked) = r.select_buttons(
            bare(crate::i18n::t("DNS:")),
            "",
            &names,
            dns_index(&self.s),
            true,
            200.0,
            &[(crate::i18n::t("Settings..."), self.s.dns_mode != 0)],
        );
        if let Some(i) = chosen {
            set_dns_index(&mut self.s, i);
            if i > 0 {
                self.sub = Some(Sub::Dns(DnsEdit::from(&self.s)));
            }
        }
        if clicked.is_some() {
            self.sub = Some(Sub::Dns(DnsEdit::from(&self.s)));
        }
        let rules_t = crate::i18n::t("Site rules...");
        if r.buttons(
            bare(rules_t).trim_end_matches('.'),
            crate::i18n::t("Connection settings by site"),
            true,
            &[(rules_t, true)],
        )
        .is_some()
        {
            self.sub = Some(Sub::Rules(Box::new(RulesEdit {
                rows: rule_rows(&self.s),
                list: Default::default(),
                editing: None,
            })));
        }
    }

    fn c_proxy(&mut self, r: &mut Rows) {
        let p = r.p;
        r.group(crate::i18n::t("Proxy / socks configuration"));
        let modes: Vec<String> = [
            "No proxy/socks",
            "Use system settings",
            "Use automatic configuration script",
            "Manual proxy/socks configuration",
        ]
        .iter()
        .map(|m| crate::i18n::t(m).to_owned())
        .collect();
        // i18n: Calm Options → Proxy: the list of how downloads connect (no proxy, the system's, a script, manual)
        let conn_t = crate::i18n::t("Connection");
        let get_t = crate::i18n::t("Get System");
        let (chosen, clicked) = r.select_buttons(
            conn_t,
            "",
            &modes,
            self.s.proxy_mode.min(3) as usize,
            true,
            250.0,
            &[(get_t, true)],
        );
        if let Some(i) = chosen {
            self.s.proxy_mode = i as u8;
            tick_manual_protocols(&mut self.s);
        }
        if clicked.is_some()
            && let Some(found) = system_proxy()
        {
            let s = &mut self.s;
            s.proxy_mode = 3;
            s.proxy_kind = found.kind;
            s.proxy_host = found.host;
            s.proxy_port = found.port;
            s.proxy_http = found.http;
            s.proxy_https = found.https;
        }
        let s = &mut self.s;
        let script = s.proxy_mode == 2;
        r.input(
            crate::i18n::t("Address"),
            crate::i18n::t("Use automatic configuration script"),
            &mut s.proxy_script,
            script,
            300.0,
            false,
        );
        let manual = s.proxy_mode == 3;
        let kind = s.manual_proxy().map_or(s.proxy_kind, |(kind, _, _)| kind);
        let login = manual && kind.has_login();
        r.input(
            crate::i18n::t("Proxy server address"),
            "",
            &mut s.proxy_host,
            manual,
            240.0,
            false,
        );
        let port = &mut s.proxy_port;
        r.number(crate::i18n::t("Port"), "", port, 1, 65535, manual);
        let labels: Vec<String> = ProxyKind::ALL
            .iter()
            .map(|k| k.label().to_owned())
            .collect();
        let at = ProxyKind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
        if let Some(i) = r.select(crate::i18n::t("Type"), "", &labels, at, manual, 140.0) {
            choose_proxy_kind(&mut self.s, ProxyKind::ALL[i]);
        }
        let s = &mut self.s;
        r.input(
            crate::i18n::t("UserName"),
            "",
            &mut s.proxy_user,
            login,
            240.0,
            false,
        );
        r.input(
            crate::i18n::t("Password"),
            "",
            &mut s.proxy_pass,
            login,
            240.0,
            true,
        );
        if kind.is_socks() {
            let mut remote = s
                .manual_proxy()
                .map_or(s.proxy_remote_dns, |(_, remote, _)| remote);
            if r.switch(
                crate::i18n::t("Look up site names through the proxy"),
                "",
                &mut remote,
                manual,
            ) {
                strip_proxy_scheme(s);
                s.proxy_remote_dns = remote;
            }
        } else {
            r.switch("http", "", &mut s.proxy_http, manual);
            r.switch("https", "", &mut s.proxy_https, manual);
            let mut ftp = false;
            r.switch(
                "ftp",
                crate::i18n::t(
                    "FTP downloads don't go through an HTTP proxy. Choose SOCKS5 or SOCKS4 to send them through the proxy.",
                ),
                &mut ftp,
                false,
            );
        }
        let caption = crate::i18n::t(
            "Use proxy/socks from a browser's request if there are download errors /\nfor the downloads intercepted from the browser",
        )
        .replace('\n', " ");
        r.switch(&caption, "", &mut s.proxy_from_browser, true);
        let socks_ftp = manual && kind.is_socks();
        let mut passive = s.ftp_passive || socks_ftp;
        r.switch(
            crate::i18n::t("Use FTP in PASV mode"),
            "",
            &mut passive,
            !socks_ftp,
        );
        if !socks_ftp {
            s.ftp_passive = passive;
        }
        // Test (#1558): one request through what the page says now.
        let running = self
            .proxy_test
            .as_ref()
            .is_some_and(|t| t.lock().unwrap().is_none());
        let status = self.proxy_test.as_ref().map(|t| {
            t.lock()
                .unwrap()
                .clone()
                .unwrap_or_else(|| (crate::i18n::t("Asking...").to_owned(), true))
        });
        let (line, ink) = match &status {
            Some((l, ok)) => (l.clone(), (!ok).then_some(p.bad)),
            None => (String::new(), None),
        };
        let test_t = crate::i18n::t("Test");
        // i18n: Calm Options → Proxy: the row of the Test button, which sends one request through the proxy
        let test_label = crate::i18n::t("Test the proxy");
        if r.buttons_ink(test_label, &line, ink, true, &[(test_t, !running)])
            .is_some()
        {
            self.start_proxy_test(r.ui.ctx());
        }
        // i18n: Calm Options → Proxy: group of the network adapter setting
        r.group(bare(crate::i18n::t("Network adapter:")));
        self.c_adapter(r);
    }

    fn start_proxy_test(&mut self, ctx: &egui::Context) {
        let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
        self.proxy_test = Some(slot.clone());
        let adapters = self.adapters_now();
        let opts = mdm_engine::Options {
            dns: self.s.dns(),
            route: mdm_engine::net::route_for(&self.s.net_adapter, &adapters),
            ..mdm_tools::net(self.s.proxy())
        };
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let line = match proxy_probe(&opts) {
                Ok((took, ip)) => (
                    crate::i18n::fmt(
                        crate::i18n::t("Answered in {ms} ms. The internet sees {ip}."),
                        &[
                            ("ms", &crate::i18n::integer(took.as_millis() as u64)),
                            ("ip", &ip),
                        ],
                    ),
                    true,
                ),
                Err(why) => (why, false),
            };
            *slot.lock().unwrap() = Some(line);
            ctx.request_repaint();
        });
    }

    fn c_adapter(&mut self, r: &mut Rows) {
        use mdm_engine::Route;
        let adapters = self.adapters_now();
        let chosen = self.s.net_adapter.trim().to_owned();
        let mut values: Vec<String> = vec![String::new()];
        let mut labels: Vec<String> = vec![crate::i18n::t("Any (the system chooses)").to_owned()];
        for a in &adapters {
            let ip =
                a.v4.first()
                    .map(|v| v.to_string())
                    .or(a.v6.first().map(|v| v.to_string()));
            values.push(a.name.clone());
            labels.push(match ip {
                Some(ip) => format!("{} \u{2014} {ip}", a.name),
                None => crate::i18n::fmt(
                    crate::i18n::t("{adapter} (not connected)"),
                    &[("adapter", &a.name)],
                ),
            });
        }
        if !chosen.is_empty() && !values.iter().any(|v| v.eq_ignore_ascii_case(&chosen)) {
            values.push(chosen.clone());
            labels.push(crate::i18n::fmt(
                crate::i18n::t("{adapter} (not connected)"),
                &[("adapter", &chosen)],
            ));
        }
        let at = values
            .iter()
            .position(|v| v.eq_ignore_ascii_case(&chosen))
            .unwrap_or(0);
        let (line, ok) = match mdm_engine::net::route_for(&self.s.net_adapter, &adapters) {
            Route::Any => (
                crate::i18n::t("Each connection takes the system's route.").to_owned(),
                true,
            ),
            Route::Down { label } => (
                crate::i18n::fmt(
                    crate::i18n::t(
                        "{adapter} is not connected: nothing is downloaded until it is back.",
                    ),
                    &[("adapter", &label)],
                ),
                false,
            ),
            Route::Bound(b) => {
                let ip = b.v4.map(|v| v.to_string()).or(b.v6.map(|v| v.to_string()));
                (
                    crate::i18n::fmt(
                        crate::i18n::t("Every connection goes through it, from {ip}."),
                        &[("ip", &crate::i18n::ltr(&ip.unwrap_or_default()))],
                    ),
                    true,
                )
            }
        };
        let p = r.p;
        let id = Id::unique("calm-opt-adapter");
        let label = bare(crate::i18n::t("Network adapter:"));
        if let Some(i) = r
            .item(
                label,
                &line,
                (!ok).then_some(p.bad),
                true,
                280.0,
                28.0,
                |ui, rc| select(ui, &p, rc, id, &labels, at, true),
            )
            .flatten()
        {
            self.s.net_adapter = values[i].clone();
        }
    }

    fn c_logins(&mut self, r: &mut Rows) {
        let p = r.p;
        r.group(crate::i18n::t("User names and passwords for servers/sites"));
        let rows: Vec<Vec<String>> = self
            .s
            .site_logins
            .iter()
            .map(|(site, user, pass)| vec![site.clone(), user.clone(), password_shown(pass)])
            .collect();
        let cols = [
            (crate::i18n::t("Site/path"), 0.55),
            (crate::i18n::t("User"), 0.25),
            (crate::i18n::t("Password"), 0.2),
        ];
        let kept = crate::secrets::vault().kept();
        let kept_line = kept_text(kept).map(crate::i18n::t).unwrap_or("");
        let sel = &mut self.login_rows.selected;
        let dbl = r
            .block("", kept_line, table_height(rows.len()), |ui, rc| {
                table(ui, &p, rc, &cols, &rows, sel, "logins")
            })
            .flatten();
        let sel = self.login_rows.selected.filter(|i| *i < rows.len());
        let clicked = r.buttons(
            "",
            "",
            true,
            &[
                (crate::i18n::t("New"), true),
                (crate::i18n::t("Edit"), sel.is_some()),
                (crate::i18n::t("Remove"), sel.is_some()),
            ],
        );
        match (clicked, sel) {
            (Some(0), _) => {
                self.sub = Some(Sub::Login(
                    None,
                    String::new(),
                    String::new(),
                    String::new(),
                ))
            }
            (Some(1), Some(i)) => {
                let (site, user, pass) = self.s.site_logins[i].clone();
                self.sub = Some(Sub::Login(Some(i), site, user, pass));
            }
            (Some(_), Some(i)) => {
                self.s.site_logins.remove(i);
                self.login_rows.selected = None;
            }
            _ => {}
        }
        if let (Some(d), Some(i)) = (dbl, sel)
            && d == i
        {
            let (site, user, pass) = self.s.site_logins[i].clone();
            self.sub = Some(Sub::Login(Some(i), site, user, pass));
        }
        // Cookies for video sites (#229).
        r.group(crate::i18n::t("Cookies for video sites"));
        let browsers = mdm_tools::proc::cookie_browsers();
        let at = self.cookie_browser.min(browsers.len() - 1);
        let on = !self.s.video_cookies.is_empty();
        let mut names = vec![crate::i18n::t("Off").to_owned()];
        names.extend(
            browsers
                .iter()
                .map(|b| crate::videodlg::browser_label(b).to_owned()),
        );
        let tip = crate::i18n::t(
            "yt-dlp signs in to video sites with this browser's cookies, read from its files on this computer only. Used when the browser's extension didn't pass the page's own: a pasted address, a playlist.",
        );
        let shown = if on { at + 1 } else { 0 };
        if let Some(i) = r.select(
            bare(crate::i18n::t("From browser:")),
            tip,
            &names,
            shown,
            true,
            200.0,
        ) {
            if i == 0 {
                self.s.video_cookies.clear();
            } else {
                self.cookie_browser = i - 1;
                self.s.video_cookies = browsers[i - 1].to_owned();
            }
        }
        let on = !self.s.video_cookies.is_empty();
        let pick_title = crate::i18n::t("Choose the profile's folder");
        let profile = &mut self.s.video_cookies_profile;
        let mut pick = false;
        r.item(
            bare(crate::i18n::t("Profile (optional):")),
            crate::i18n::t(
                "A profile's name or its folder. Empty: the profile used last. For a browser built on Chromium that isn't listed (Helium, Thorium...), choose Chromium and its profile's folder.",
            ),
            None,
            on,
            240.0,
            28.0,
            |ui, rc| {
                let field = Rect::from_min_max(rc.min, pos2(rc.right() - 34.0, rc.bottom()));
                input(ui, &p, field, profile, on, false, Id::unique("calm-opt-cookie-profile"));
                let b = Rect::from_min_size(pos2(rc.right() - 28.0, rc.top() + 1.0), vec2(28.0, 26.0));
                pick = button(ui, &p, b, "...", on, false, "cookie-profile").on_hover_text(pick_title).clicked();
            },
        );
        if pick {
            let title = pick_title.to_owned();
            winui::start_pick(r.ui.ctx(), "options-cookie-profile", move || {
                crate::winui::file_dialog(&title).pick_folder()
            });
        }
        if let Some(dir) = winui::picked(r.ui.ctx(), "options-cookie-profile") {
            self.s.video_cookies_profile = dir.display().to_string();
        }
        let chromium = on && !matches!(self.s.video_cookies.as_str(), "firefox" | "safari");
        if cfg!(windows) && chromium {
            r.note(
                crate::i18n::t(
                    "On Windows, Chrome, Edge and Brave may lock their cookies. Firefox works.",
                ),
                p.bad,
            );
        } else {
            r.note(
                crate::i18n::t("Read on this computer only, and sent only to the video's site."),
                p.ink3,
            );
        }
        r.switch(
            crate::i18n::t("Use my yt-dlp config file"),
            crate::i18n::t(
                "yt-dlp also reads its own config files (on Windows %APPDATA%\\yt-dlp\\config.txt, on Linux and macOS ~/.config/yt-dlp/config). Most of what MDM chooses, the folder, the name and the quality, still wins, but options there that skip or filter videos apply too.",
            ),
            &mut self.s.ytdlp_config,
            true,
        );
        // i18n: Calm Options → Sites logins: group of the allowed HTTPS certificates
        r.group(crate::i18n::t("Certificates"));
        if r.buttons(
            crate::i18n::t("Sites whose certificate you chose to trust"),
            "",
            true,
            &[(crate::i18n::t("Certificates..."), true)],
        )
        .is_some()
        {
            self.sub = Some(Sub::Certs(Default::default()));
        }
    }

    fn c_accounts(&mut self, r: &mut Rows) {
        let p = r.p;
        r.group(crate::i18n::t("Debrid service accounts"));
        let vault = crate::secrets::vault();
        let rows: Vec<Vec<String>> = self
            .s
            .debrid_accounts
            .iter()
            .map(|a| {
                vec![
                    a.service.name().to_owned(),
                    a.user.clone(),
                    if a.account().is_none() {
                        if vault.unread(&format!("debrid/{}", a.id))
                            && vault.kept() == crate::secrets::Kept::Locked
                        {
                            crate::i18n::t("in the locked keyring").to_owned()
                        } else {
                            crate::i18n::t("signed out: sign in again").to_owned()
                        }
                    } else {
                        a.state.clone()
                    },
                ]
            })
            .collect();
        let cols = [
            (crate::i18n::t("Service"), 0.3),
            (crate::i18n::t("Account"), 0.3),
            (crate::i18n::t("State"), 0.4),
        ];
        let sel = &mut self.account_rows.selected;
        if rows.is_empty() {
            r.block("", "", 70.0, |ui, rc| {
                empty(
                    ui,
                    &p,
                    rc,
                    crate::i18n::t("No accounts yet"),
                    crate::i18n::t("Add one to download file-host links through it."),
                )
            });
        } else {
            r.block("", "", table_height(rows.len()), |ui, rc| {
                table(ui, &p, rc, &cols, &rows, sel, "accounts")
            });
        }
        let sel = self.account_rows.selected.filter(|i| *i < rows.len());
        let clicked = r.buttons(
            "",
            "",
            true,
            &[
                (crate::i18n::t("Add..."), true),
                (crate::i18n::t("Remove"), sel.is_some()),
                (crate::i18n::t("Up"), sel.is_some_and(|i| i > 0)),
                (
                    crate::i18n::t("Down"),
                    sel.is_some_and(|i| i + 1 < rows.len()),
                ),
            ],
        );
        match (clicked, sel) {
            (Some(0), _) => self.sub = Some(Sub::Account(AccountEdit::default())),
            (Some(1), Some(i)) => {
                self.s.debrid_accounts.remove(i);
                self.account_rows.selected = None;
            }
            (Some(2), Some(i)) if i > 0 => {
                self.s.debrid_accounts.swap(i, i - 1);
                self.account_rows.selected = Some(i - 1);
            }
            (Some(3), Some(i)) if i + 1 < self.s.debrid_accounts.len() => {
                self.s.debrid_accounts.swap(i, i + 1);
                self.account_rows.selected = Some(i + 1);
            }
            _ => {}
        }
        r.note(
            crate::i18n::t(
                "Experimental: built from the services' public API documentation, not yet confirmed with real accounts.",
            ),
            p.warn,
        );
        r.switch(
            crate::i18n::t("Download supported file-host links through these accounts"),
            "",
            &mut self.s.debrid_on,
            true,
        );
        let on = self.s.debrid_on;
        r.switch(
            crate::i18n::t(
                "Send torrents and magnet links to the first account instead of to peers",
            ),
            "",
            &mut self.s.debrid_torrents,
            on,
        );
        r.note(
            crate::i18n::t(
                "A debrid service downloads a file host's link with your own paid account and gives MDM a direct link. Use only your own account: sharing an account or its links breaks the services' terms and can get it suspended. Downloads the browser already started stay as they are.",
            ),
            p.ink3,
        );
        let kept = vault.kept();
        if kept == crate::secrets::Kept::Looking {
            r.ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
        if let Some(text) = kept_text(kept) {
            r.note(crate::i18n::t(text), p.ink3);
        }
    }

    fn c_sounds(&mut self, r: &mut Rows) {
        r.group(crate::i18n::t(
            "Select sounds for Mister Download Manager events",
        ));
        let p = r.p;
        let play_t = crate::i18n::t("Play");
        let browse_t = crate::i18n::t("Browse...");
        let clear_t = crate::i18n::t("Clear");
        for (i, event) in SOUND_EVENTS.iter().enumerate() {
            let event = crate::i18n::t(event);
            let (on, file) = self.s.sounds[i].clone();
            let name = std::path::Path::new(file.as_str())
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| crate::i18n::t("None").to_owned());
            let has = !file.is_empty();
            let widths = [
                32.0,
                button_w(r.ui, play_t),
                button_w(r.ui, browse_t),
                button_w(r.ui, clear_t),
            ];
            let total = widths.iter().sum::<f32>() + 3.0 * 6.0 + 4.0;
            let mut on_now = on;
            let hit = r
                .item(event, &name, None, true, total, 26.0, |ui, rc| {
                    let mut x = rc.left();
                    switch(
                        ui,
                        &p,
                        Rect::from_min_size(pos2(x, rc.center().y - 9.5), vec2(32.0, 19.0)),
                        &mut on_now,
                        true,
                        Id::unique(("calm-opt-sound", i)),
                    );
                    x += 32.0 + 10.0;
                    let mut hit = None;
                    for (k, (label, enabled)) in [(play_t, has), (browse_t, true), (clear_t, has)]
                        .into_iter()
                        .enumerate()
                    {
                        let w = widths[k + 1];
                        let b = Rect::from_min_size(pos2(x, rc.top()), vec2(w, 26.0));
                        if button(ui, &p, b, label, enabled, false, ("sound", i, k)).clicked() {
                            hit = Some(k);
                        }
                        x += w + 6.0;
                    }
                    hit
                })
                .flatten();
            self.s.sounds[i].0 = on_now;
            match hit {
                Some(0) => play_sound(&self.s.sounds[i].1),
                Some(1) => {
                    let title = event.to_owned();
                    let kind = crate::i18n::t("Sounds").to_owned();
                    winui::start_pick(r.ui.ctx(), &format!("sound-{i}"), move || {
                        crate::winui::file_dialog(&title)
                            .add_filter(kind, &["wav"])
                            .pick_file()
                    });
                }
                Some(_) => self.s.sounds[i] = (false, String::new()),
                None => {}
            }
            if let Some(f) = winui::picked(r.ui.ctx(), &format!("sound-{i}")) {
                self.s.sounds[i] = (true, f.display().to_string());
            }
        }
    }

    fn c_regional(&mut self, r: &mut Rows) {
        let p = r.p;
        let reg = &mut self.s.regional;
        r.group(crate::i18n::t("Write dates and times"));
        let system_t = crate::i18n::t("As the system's region writes them");
        let own_t = bare(crate::i18n::t("My own way:"));
        // i18n: Calm Options → Regional: label of the choice between the system's way and the user's own way of writing dates
        if let Some(i) = r.seg(
            crate::i18n::t("Dates and times"),
            "",
            &[system_t, own_t],
            usize::from(reg.custom),
            true,
        ) {
            reg.custom = i == 1;
        }
        let on = reg.custom;
        let orders: Vec<String> = ["Day, month, year", "Month, day, year", "Year, month, day"]
            .iter()
            .map(|o| crate::i18n::t(o).to_owned())
            .collect();
        let order_at = match reg.order {
            DateOrder::Dmy => 0,
            DateOrder::Mdy => 1,
            DateOrder::Ymd => 2,
        };
        if let Some(i) = r.select(
            bare(crate::i18n::t("Date order:")),
            "",
            &orders,
            order_at,
            on,
            200.0,
        ) {
            reg.order = [DateOrder::Dmy, DateOrder::Mdy, DateOrder::Ymd][i];
        }
        let clocks = [
            crate::i18n::t("12-hour (9:41 PM)"),
            crate::i18n::t("24-hour (21:41)"),
        ];
        if let Some(i) = r.seg(
            bare(crate::i18n::t("Clock:")),
            "",
            &clocks,
            reg.clock24 as usize,
            on,
        ) {
            reg.clock24 = i == 1;
        }
        let days = [
            crate::i18n::t("Sunday"),
            crate::i18n::t("Monday"),
            crate::i18n::t("Saturday"),
        ];
        let day_at = match reg.week_start {
            1 => 1,
            6 => 2,
            _ => 0,
        };
        if let Some(i) = r.seg(
            bare(crate::i18n::t("First day of the week:")),
            "",
            &days,
            day_at,
            on,
        ) {
            reg.week_start = [0, 1, 6][i];
        }
        let now = crate::clock::now().naive_local();
        let sample = crate::regional::format_with(crate::regional::effective(reg), now);
        let sample = crate::i18n::ltr(&sample);
        let used = crate::i18n::t("Used by the list of downloads and the Scheduler.");
        r.item(
            bare(crate::i18n::t("Example:")),
            used,
            None,
            true,
            200.0,
            20.0,
            |ui, rc| {
                let g = line_galley(ui.painter(), &[(&sample, 13.0, p.ink2)], rc.width());
                ui.painter().galley(
                    pos2(rc.right() - g.size().x, rc.center().y - g.size().y / 2.0),
                    g,
                    p.ink2,
                );
            },
        );
    }

    fn c_archives(&mut self, r: &mut Rows) {
        let p = r.p;
        r.group(crate::i18n::t("Archives"));
        let s = &mut self.s;
        r.switch(
            crate::i18n::t("Extract archives when their download completes"),
            crate::i18n::t(
                "ZIP, 7Z, RAR, TAR, GZ and XZ; a split archive (.part1.rar, .7z.001) once\nevery volume is in. A file there already is kept: the new one is numbered.",
            )
            .replace('\n', " ")
            .as_str(),
            &mut s.extract_auto,
            true,
        );
        r.switch(
            if cfg!(windows) {
                crate::i18n::t("Then move the archives to the Recycle Bin")
            } else {
                crate::i18n::t("Then move the archives to the Trash")
            },
            "",
            &mut s.extract_delete,
            true,
        );
        let on = s.test_archives;
        if let Some(boxes) = r.sentence(
            crate::i18n::t(TEST_SENTENCE),
            &[("gb", 64.0)],
            Some((&mut s.test_archives, true)),
            on,
            "",
        ) {
            number(
                r.ui,
                &p,
                boxes[0],
                &mut self.test_gb,
                1,
                u64::from(TEST_GB_MAX),
                on,
                Id::unique("calm-opt-test-gb"),
            );
        }
        let s = &mut self.s;
        let into: Vec<String> = [
            "Into a folder named after it, when it holds several things",
            "Always into a folder named after it",
            "Straight into the archive's folder",
        ]
        .iter()
        .map(|t| crate::i18n::t(t).to_owned())
        .collect();
        if let Some(i) = r.select(
            bare(crate::i18n::t("What an archive holds goes:")),
            "",
            &into,
            s.extract_subfolder.min(2) as usize,
            true,
            280.0,
        ) {
            s.extract_subfolder = i as u8;
        }
        let hatch = self.hatch_zip.as_ref().filter(|_| s.extract_in_place);
        let checked = self
            .checking_7zip
            .as_ref()
            .and_then(|slot| slot.lock().unwrap().take());
        if let Some((exe, is_7zip)) = checked {
            self.checking_7zip = None;
            self.not_7zip = !is_7zip;
            if is_7zip {
                s.seven_zip_path = exe.display().to_string();
                self.seven_zip = Some(exe);
            }
        }
        let (rar, bad) = match (hatch, &self.seven_zip) {
            _ if self.not_7zip => (
                crate::i18n::t("That isn't 7-Zip's command line program (7z.exe).").to_owned(),
                true,
            ),
            (Some(path), _) => (
                crate::i18n::fmt(
                    crate::i18n::t("7z and RAR archives are extracted by HatchZip ({path})."),
                    &[("path", &crate::i18n::ltr(&path.display().to_string()))],
                ),
                false,
            ),
            (None, Some(path)) => (
                crate::i18n::fmt(
                    crate::i18n::t("7z and RAR archives are extracted by 7-Zip ({path})."),
                    &[("path", &crate::i18n::ltr(&path.display().to_string()))],
                ),
                false,
            ),
            (None, None) => (
                crate::i18n::t(
                    "7z and RAR archives need 7-Zip (7-zip.org), which isn't installed.",
                )
                .to_owned(),
                true,
            ),
        };
        let own = !s.seven_zip_path.is_empty();
        let tool_t = if own {
            crate::i18n::t("Find 7-Zip automatically")
        } else {
            crate::i18n::t("Use another program...")
        };
        // i18n: Calm Options → Archives: the row naming the program that extracts 7z and RAR archives
        let rar_label = crate::i18n::t("7z and RAR archives");
        if r.buttons_ink(
            rar_label,
            &rar,
            bad.then_some(p.bad),
            true,
            &[(tool_t, self.checking_7zip.is_none())],
        )
        .is_some()
        {
            self.not_7zip = false;
            if own {
                self.s.seven_zip_path.clear();
                self.seven_zip = crate::extractq::seven_zip_for("");
            } else {
                let title = crate::i18n::fmt(crate::i18n::t("Choose {name}"), &[("name", "7-Zip")]);
                winui::start_pick(r.ui.ctx(), "options-7zip", move || {
                    crate::winui::file_dialog(&title).pick_file()
                });
            }
        }
        if let Some(exe) = winui::picked(r.ui.ctx(), "options-7zip") {
            let slot: Checked7zip = Default::default();
            let (out, wake) = (slot.clone(), r.ui.ctx().clone());
            std::thread::spawn(move || {
                let is_7zip = crate::extractq::is_7zip(&exe);
                *out.lock().unwrap() = Some((exe, is_7zip));
                wake.request_repaint();
            });
            self.checking_7zip = Some(slot);
        }
        let has_hatchzip = self.hatch_zip.is_some();
        let s = &mut self.s;
        r.switch(
            if has_hatchzip {
                crate::i18n::t("Extract in place with HatchZip: only the files need room")
            } else {
                crate::i18n::t("Extract in place with HatchZip (hatchzip.dev, not installed)")
            },
            "",
            &mut s.extract_in_place,
            has_hatchzip,
        );
        let saved = s.archive_password_list().len() as u64;
        let saved_line = if saved > 0 {
            crate::i18n::tn(saved, "{n} saved", "{n} saved")
        } else {
            String::new()
        };
        let pw_t = crate::i18n::t("Archive passwords...");
        if r.buttons(
            bare(pw_t).trim_end_matches('.'),
            &saved_line,
            true,
            &[(pw_t, true)],
        )
        .is_some()
        {
            self.sub = Some(Sub::Passwords(self.s.archive_passwords.clone()));
        }
        let s = &mut self.s;
        r.group(crate::i18n::t("Link grabber"));
        r.switch(
            crate::i18n::t("Look links up when they arrive (name, size, online)"),
            "",
            &mut s.grabber_check,
            true,
        );
        r.switch(
            crate::i18n::t("Hide web pages"),
            "",
            &mut s.grabber_hide_pages,
            true,
        );
        r.switch(
            crate::i18n::t("Accept Click'n'Load from web pages (port 9666)"),
            "",
            &mut s.cnl_on,
            true,
        );
        let tip = crate::i18n::t(
            "Only a folder's files of these types, written as on the File types page (ISO ZIP R0*). Empty: every type.",
        );
        if let Some(boxes) = r.sentence(
            crate::i18n::t(FOLDER_SENTENCE),
            &[("depth", 60.0), ("types", 170.0)],
            None,
            true,
            tip,
        ) {
            number(
                r.ui,
                &p,
                boxes[0],
                &mut self.folder_depth,
                0,
                u64::from(mdm_engine::folder::MAX_DEPTH),
                true,
                Id::unique("calm-opt-depth"),
            );
            input(
                r.ui,
                &p,
                boxes[1],
                &mut self.s.grabber_types,
                true,
                false,
                Id::unique("calm-opt-grabber-types"),
            );
        }
    }

    fn c_remote(&mut self, r: &mut Rows) {
        let p = r.p;
        let adapters = self.adapters_now();
        r.group(crate::i18n::t("Remote control"));
        r.switch(
            crate::i18n::t("Let phones and computers on the local network control MDM"),
            "",
            &mut self.s.remote_on,
            true,
        );
        let on = self.s.remote_on;
        let chosen = self.s.remote_listen.trim().to_owned();
        let mut values = vec![String::new(), mdm_remote::addrs::THIS_COMPUTER.to_owned()];
        let mut labels = vec![
            crate::i18n::t("Every local network address").to_owned(),
            crate::i18n::t("This computer only (127.0.0.1)").to_owned(),
        ];
        for a in &adapters {
            for ip in
                a.v4.iter()
                    .map(|v| v.to_string())
                    .chain(a.v6.iter().map(|v| v.to_string()))
            {
                labels.push(format!("{} \u{2014} {ip}", a.name));
                values.push(ip);
            }
        }
        if !values.contains(&chosen) {
            labels.push(crate::i18n::fmt(
                crate::i18n::t("{adapter} (not connected)"),
                &[("adapter", &chosen)],
            ));
            values.push(chosen.clone());
        }
        let at = values.iter().position(|v| *v == chosen).unwrap_or(0);
        if let Some(i) = r.select(
            bare(crate::i18n::t("Listen on:")),
            "",
            &labels,
            at,
            on,
            280.0,
        ) {
            self.s.remote_listen = values[i].clone();
        }
        r.number(
            bare(crate::i18n::t("Port:")),
            "",
            &mut self.port,
            1024,
            65535,
            on,
        );
        let running = self.remote.as_ref().map(|r| r.status());
        let urls = self.remote.as_ref().map(|r| r.urls()).unwrap_or_default();
        let changed = self.remote_config() != crate::remote::config(&self.from);
        use mdm_remote::Status;
        let (line, ok) = match &running {
            _ if changed => (
                crate::i18n::t("The changes apply when you click OK.").to_owned(),
                true,
            ),
            None | Some(Status::Off) => (
                crate::i18n::t("Off: nothing on the network can reach MDM.").to_owned(),
                true,
            ),
            Some(Status::Listening(_)) => (
                crate::i18n::t("On. On the phone, open this address:").to_owned(),
                true,
            ),
            Some(Status::NoAddress) => (
                crate::i18n::t("No local network now: it starts when the computer joins one.")
                    .to_owned(),
                false,
            ),
            Some(Status::PortInUse(port)) => (
                crate::i18n::fmt(
                    crate::i18n::t("Port {port} is used by another program: choose another."),
                    &[("port", &port.to_string())],
                ),
                false,
            ),
            Some(Status::Failed(e)) => (
                crate::i18n::fmt(
                    crate::i18n::t("It could not start: {error}"),
                    &[("error", e)],
                ),
                false,
            ),
        };
        let fp = self
            .remote
            .as_ref()
            .and_then(|r| r.fingerprint())
            .map(|fp| {
                crate::i18n::fmt(
                    crate::i18n::t("Certificate (SHA-256): {fingerprint}"),
                    &[("fingerprint", &crate::i18n::ltr(&fp))],
                )
            });
        let status_t = crate::i18n::t("Status");
        r.item(
            status_t,
            &line,
            (!ok).then_some(p.bad),
            true,
            0.0,
            0.0,
            |_, _| {},
        );
        if !changed && let Some(first) = urls.first() {
            let first = first.clone();
            r.block("", fp.as_deref().unwrap_or(""), 28.0, |ui, rc| {
                readonly(ui, &p, rc, &first)
            });
        } else if let Some(fp) = &fp {
            r.note(fp, p.ink3);
        }
        r.group(bare(crate::i18n::t("Paired devices:")));
        let devices = self
            .remote
            .as_ref()
            .map(|r| r.devices())
            .unwrap_or_default();
        let when = |secs: i64| {
            crate::clock::local_at(secs)
                .map(|t| crate::regional::short_date_time(t.naive_local()))
                .unwrap_or_default()
        };
        let rows: Vec<Vec<String>> = devices
            .iter()
            .map(|d| vec![d.name.clone(), when(d.added), when(d.seen)])
            .collect();
        let cols = [
            (crate::i18n::t("Device"), 0.4),
            (crate::i18n::t("Paired"), 0.3),
            (crate::i18n::t("Last seen"), 0.3),
        ];
        let sel = &mut self.device_rows.selected;
        if rows.is_empty() {
            r.block("", "", 70.0, |ui, rc| {
                empty(
                    ui,
                    &p,
                    rc,
                    // i18n: Calm Options → Remote: shown in place of the empty list of paired devices
                    crate::i18n::t("No devices paired yet"),
                    // i18n: Calm Options → Remote: under "No devices paired yet"
                    crate::i18n::t("Pair a phone or a computer to control MDM from it."),
                )
            });
        } else {
            r.block("", "", table_height(rows.len()), |ui, rc| {
                table(ui, &p, rc, &cols, &rows, sel, "devices")
            });
        }
        let sel = self.device_rows.selected.filter(|i| *i < rows.len());
        let note = crate::i18n::t(
            "Only paired devices see or change anything. The first time, the phone's browser warns about MDM's own certificate: its fingerprint is the one above.",
        );
        let pair_t = crate::i18n::t("Pair a device...");
        let remove_t = crate::i18n::t("Remove");
        match r.buttons("", note, true, &[(pair_t, on), (remove_t, sel.is_some())]) {
            Some(0) if on => self.pair(),
            Some(1) => {
                if let (Some(i), Some(rm)) = (sel, &self.remote)
                    && let Some(d) = devices.get(i)
                {
                    rm.remove(&d.id);
                    self.device_rows.selected = None;
                }
            }
            _ => {}
        }
    }

    fn c_look(&mut self, r: &mut Rows) {
        let look = self.calm.look.clone();
        // i18n: Calm Options → Appearance: the main window's layout, Classic or Calm
        let iface_t = crate::i18n::t("Interface");
        // i18n: Calm Options → Appearance, under Interface
        let iface_d = crate::i18n::t("Classic is the original layout.");
        let classic_t = crate::i18n::tc("menu", "Classic");
        let calm_t = crate::i18n::tc("menu", "Calm");
        if let Some(i) = r.seg(
            iface_t,
            iface_d,
            &[classic_t, calm_t],
            usize::from(on(&look)),
            true,
        ) {
            self.calm
                .asks
                .push(Ask::Interface(if i == 1 { "calm" } else { "classic" }));
        }
        let at = if look.always_dark {
            2
        } else if look.dark_mode_support {
            0
        } else {
            1
        };
        // i18n: Calm Options → Appearance: light or dark (System follows the system's setting)
        let theme_t = crate::i18n::t("Theme");
        // i18n: Calm Options → Appearance → Theme: follow the system's light or dark setting
        let system_t = crate::i18n::t("System");
        // i18n: Calm Options → Appearance → Theme: always light
        let light_t = crate::i18n::t("Light");
        // i18n: Calm Options → Appearance → Theme: always dark
        let dark_t = crate::i18n::t("Dark");
        if let Some(i) = r.seg(theme_t, "", &[system_t, light_t, dark_t], at, true) {
            self.calm.asks.push(Ask::Mode {
                dark_mode_support: i != 1,
                always_dark: i == 2,
            });
        }
        let lang = crate::i18n::info(crate::i18n::code())
            .map_or_else(|| crate::i18n::code().to_owned(), |i| i.native.to_owned());
        // i18n: Calm Options → Appearance: the interface's language (the button opens the language list)
        let lang_t = crate::i18n::t("Language");
        let p = r.p;
        let w = (text_width(r.ui.painter(), &lang, 12.5) + 40.0).clamp(120.0, 260.0);
        let clicked = r
            .item(lang_t, "", None, true, w, 28.0, |ui, rc| {
                let resp = ui.interact(rc, Id::unique("calm-opt-language"), Sense::click());
                let painter = ui.painter();
                painter.rect(
                    rc,
                    CornerRadius::same(7),
                    p.bg,
                    Stroke::new(1.0, p.line2),
                    StrokeKind::Inside,
                );
                let g = line_galley(painter, &[(&lang, 12.5, p.ink)], rc.width() - 34.0);
                painter.galley(
                    pos2(rc.left() + 9.0, rc.center().y - g.size().y / 2.0),
                    g,
                    p.ink,
                );
                paint_icon(
                    ui,
                    painter,
                    "chevron",
                    CHEVRON,
                    p.ink3,
                    Rect::from_center_size(
                        pos2(rc.right() - 13.0, rc.center().y),
                        vec2(13.0, 13.0),
                    ),
                    2.0,
                );
                resp.clicked()
            })
            .unwrap_or(false);
        if clicked {
            self.calm.asks.push(Ask::ChooseLanguage);
        }
    }

    fn c_about(&mut self, r: &mut Rows) {
        let p = r.p;
        let blurb = crate::i18n::t("Downloads faster than IDM. Free, forever.");
        let version = crate::i18n::fmt(
            // i18n: Calm Options → About: {version} like "0.5.2"
            crate::i18n::t("Version {version}"),
            &[("version", env!("CARGO_PKG_VERSION"))],
        );
        if !r.matches(&["Mister Download Manager", blurb, &version]) && r.finding() {
            // Searching: the about page shows with its updates' switch only.
        } else {
            r.draw_title();
            r.any = true;
            let x = r.x;
            let mut y = r.y + 16.0;
            let painter = r.ui.painter().clone();
            let logo = Rect::from_min_size(pos2(x, y), vec2(64.0, 64.0));
            let img = egui::Image::new(egui::include_image!("../assets/icons/app/mdm-128.png"));
            if let Ok(egui::load::TexturePoll::Ready { texture }) =
                img.load_for_size(r.ui.ctx(), logo.size())
            {
                painter.image(
                    texture.id,
                    logo,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            y = logo.bottom() + 14.0;
            let name = "Mister Download Manager";
            painter.text(pos2(x, y), Align2::LEFT_TOP, name, bold(19.0), p.ink);
            y += 28.0;
            painter.text(pos2(x, y), Align2::LEFT_TOP, &version, font(12.5), p.ink3);
            y += 26.0;
            let g = r.wrap(blurb, 13.5, p.ink2, 520.0f32.min(r.w));
            let gh = g.size().y;
            painter.galley(pos2(x, y), g, p.ink2);
            y += gh + 16.0;
            // The card of who and what.
            let lines: [(&str, &str); 4] = [
                // i18n: Calm Options → About: label before who makes the program
                (crate::i18n::t("Made by"), "Ahmed Nefzaoui"),
                (
                    // i18n: Calm Options → About: label before who else built it
                    crate::i18n::t("With"),
                    // i18n: Calm Options → About: everyone else who built the program
                    crate::i18n::t("its contributors"),
                ),
                // i18n: Calm Options → About: label before the address of the source code
                (
                    crate::i18n::t("Source"),
                    "github.com/anefzaoui/misterdownloadmanager",
                ),
                (
                    // i18n: Calm Options → About: label before the license's name
                    crate::i18n::t("License"),
                    // i18n: Calm Options → About: the license's name
                    crate::i18n::t("GPL-3.0 or later"),
                ),
            ];
            let cw = 520.0f32.min(r.w);
            let card = Rect::from_min_size(pos2(x, y), vec2(cw, 8.0 + 37.0 * lines.len() as f32));
            let (fill, edge) = card_look(&p);
            painter.rect(
                card,
                CornerRadius::same(12),
                fill,
                Stroke::new(1.0, edge),
                StrokeKind::Inside,
            );
            let mut ly = card.top() + 4.0;
            for (k, (l, v)) in lines.iter().enumerate() {
                if k > 0 {
                    painter.hline(
                        card.left() + 14.0..=card.right() - 14.0,
                        ly,
                        Stroke::new(1.0, p.line),
                    );
                }
                let cy = ly + 18.5;
                painter.text(
                    pos2(card.left() + 14.0, cy),
                    Align2::LEFT_CENTER,
                    *l,
                    font(13.0),
                    p.ink3,
                );
                let g = line_galley(&painter, &[(v, 13.0, p.ink)], cw - 180.0);
                let gw = g.size().x;
                let at = pos2(card.right() - 14.0 - gw, cy - g.size().y / 2.0);
                if k == 2 {
                    let rc = Rect::from_min_size(at, g.size());
                    let resp =
                        r.ui.interact(rc, Id::unique("calm-opt-source"), Sense::click());
                    let ink = if resp.hovered() { p.accent_text } else { p.ink };
                    painter.galley(at, g, ink);
                    if resp.clicked() {
                        crate::launch::open(crate::help::REPO);
                    }
                } else {
                    painter.galley(at, g, p.ink);
                }
                ly += 37.0;
            }
            r.y = card.bottom();
            // Updates.
            r.y += 24.0;
            r.ui.painter().text(
                pos2(x + 2.0, r.y),
                Align2::LEFT_TOP,
                // i18n: Calm Options → About: heading of the update check
                crate::i18n::t("Updates").to_uppercase(),
                bold(11.0),
                p.ink3,
            );
            r.y += 21.0;
            self.c_updates(r, cw);
        }
        r.group("");
        r.switch(
            // i18n: Calm Options → About: switch for the automatic update check (a few seconds after every start, then once a day)
            crate::i18n::t("Check for updates automatically"),
            // i18n: Calm Options → About: under "Check for updates automatically"
            crate::i18n::t("A few seconds after every start, then once a day."),
            &mut self.s.update_check,
            true,
        );
    }

    /// About → Updates: the app's own check (`help::check`) and Update now (`update::Job`).
    fn c_updates(&mut self, r: &mut Rows, w: f32) {
        let p = r.p;
        let ctx = r.ui.ctx().clone();
        let install = mdm_tools::update::Install::detect();
        // Where the check and the job came to.
        let next = match &mut self.calm.upd {
            Upd::Checking(slot) => slot.lock().unwrap().take().map(|res| match res {
                Ok(crate::help::Found::Latest) => Upd::Latest,
                Ok(crate::help::Found::Newer(rel)) => Upd::Found(rel),
                Err(e) => Upd::Failed(e),
            }),
            Upd::Getting(rel, job) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                job.result().map(|res| match res {
                    Ok(crate::update::Next::Restart) => {
                        Upd::Ready(std::time::Instant::now() + std::time::Duration::from_secs(4))
                    }
                    Ok(crate::update::Next::Opened) => Upd::Opened,
                    Err(e) => Upd::InstallFailed(rel.clone(), e),
                })
            }
            Upd::Ready(at) => {
                if std::time::Instant::now() >= *at {
                    self.calm.asks.push(Ask::RestartForUpdate);
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_millis(250));
                }
                None
            }
            _ => None,
        };
        if let Some(n) = next {
            self.calm.upd = n;
        }
        let x = r.x;
        let y = r.y;
        let painter = r.ui.painter().clone();
        let check_t = crate::i18n::t("Check for updates");
        // A card with words at the left and a button at the right.
        let card =
            |ui: &mut Ui, title: &str, line: &str, btn: Option<&str>, extra: f32| -> (bool, Rect) {
                let rc = Rect::from_min_size(pos2(x, y), vec2(w, 62.0 + extra));
                painter.rect(
                    rc,
                    CornerRadius::same(12),
                    Color32::TRANSPARENT,
                    Stroke::new(1.0, p.line2),
                    StrokeKind::Inside,
                );
                let bw = btn.map_or(0.0, |b| button_w(ui, b) + 4.0);
                let tw = w - 28.0 - if bw > 0.0 { bw + 16.0 } else { 0.0 };
                let g = line_galley(&painter, &[(title, 13.0, p.ink)], tw);
                painter.galley(pos2(rc.left() + 14.0, rc.top() + 13.0), g, p.ink);
                let g = line_galley(&painter, &[(line, 11.5, p.ink3)], tw);
                painter.galley(pos2(rc.left() + 14.0, rc.top() + 33.0 + extra), g, p.ink3);
                let clicked = btn.is_some_and(|b| {
                    let br = Rect::from_min_size(
                        pos2(rc.right() - 14.0 - bw, rc.center().y - 14.0),
                        vec2(bw, 28.0),
                    );
                    button(ui, &p, br, b, true, true, ("upd", b)).clicked()
                });
                (clicked, rc)
            };
        let last = (self.s.update_checked > 0)
            .then(|| {
                crate::clock::local_at(self.s.update_checked)
                    .map(|t| crate::regional::short_date_time(t.naive_local()))
            })
            .flatten()
            .map(|t| {
                crate::i18n::fmt(
                    // i18n: Calm Options → About, under "Check for updates": {time} when the last check ran
                    crate::i18n::t("Last checked {time}."),
                    &[("time", &crate::i18n::ltr(&t))],
                )
            })
            .unwrap_or_default();
        let mut start_check = false;
        let mut start_job: Option<crate::help::Release> = None;
        let h;
        match &self.calm.upd {
            Upd::Idle | Upd::Latest | Upd::Failed(_) => {
                let bw = button_w(r.ui, check_t) + 8.0;
                let br = Rect::from_min_size(pos2(x, y), vec2(bw, 30.0));
                start_check = button(r.ui, &p, br, check_t, true, true, "upd-check").clicked();
                let (line, ink) = match &self.calm.upd {
                    Upd::Latest => (
                        crate::i18n::fmt(
                            crate::i18n::t(
                                "You have the latest version of Mister Download Manager ({version}).",
                            ),
                            &[("version", env!("CARGO_PKG_VERSION"))],
                        ),
                        p.ink3,
                    ),
                    Upd::Failed(e) => (
                        crate::i18n::fmt(
                            crate::i18n::t("Updates could not be checked: {error}"),
                            &[("error", e)],
                        ),
                        p.bad,
                    ),
                    _ => (last, p.ink3),
                };
                let g = r.wrap(&line, 11.5, ink, w);
                let gh = g.size().y;
                painter.galley(pos2(x, y + 36.0), g, ink);
                h = 36.0 + gh;
            }
            Upd::Checking(_) => {
                let t = r.ui.input(|i| i.time) as f32;
                let c = pos2(x + 8.0, y + 15.0);
                painter.circle_stroke(c, 6.0, Stroke::new(2.0, p.line2));
                let pts: Vec<Pos2> = (0..12)
                    .map(|k| {
                        let a = t * 9.0 + k as f32 * 0.13;
                        c + vec2(a.cos(), a.sin()) * 6.0
                    })
                    .collect();
                painter.add(egui::Shape::line(pts, Stroke::new(2.0, p.accent)));
                painter.text(
                    pos2(x + 22.0, y + 15.0),
                    Align2::LEFT_CENTER,
                    crate::i18n::t("Checking for updates..."),
                    font(13.0),
                    p.ink2,
                );
                ctx.request_repaint_after(std::time::Duration::from_millis(30));
                h = 30.0;
            }
            Upd::Found(rel) | Upd::InstallFailed(rel, _) => {
                let title = crate::i18n::fmt(
                    crate::i18n::t(
                        "Mister Download Manager {version} is available (released {date}).",
                    ),
                    &[("version", &rel.version), ("date", &rel.date)],
                );
                let managed = install == mdm_tools::update::Install::System;
                let failed = matches!(self.calm.upd, Upd::InstallFailed(..));
                let asset = crate::update::asset_for(install, &rel.version, &rel.assets)
                    .filter(|_| !failed);
                let line = match &self.calm.upd {
                    Upd::InstallFailed(_, e) => crate::i18n::fmt(
                        crate::i18n::t("The update couldn't be installed: {error}"),
                        &[("error", e)],
                    ),
                    _ if managed => crate::i18n::fmt(
                        crate::i18n::t(
                            "You have version {version}, from your system's package manager: update it there.",
                        ),
                        &[("version", env!("CARGO_PKG_VERSION"))],
                    ),
                    _ => crate::i18n::fmt(
                        crate::i18n::t("You have version {version}."),
                        &[("version", env!("CARGO_PKG_VERSION"))],
                    ),
                };
                let btn = if managed {
                    None
                } else if asset.is_some() {
                    // i18n: Calm Options → About: button that downloads the new version and installs it
                    Some(crate::i18n::t("Download and install"))
                } else {
                    Some(crate::i18n::t("Download"))
                };
                let (clicked, rc) = card(r.ui, &title, &line, btn, 0.0);
                h = rc.height();
                if clicked {
                    if asset.is_some() {
                        start_job = Some(rel.clone());
                    } else {
                        crate::launch::open(&rel.page);
                    }
                }
            }
            Upd::Getting(rel, job) => {
                let installing = job.installing();
                let fraction = job.progress.fraction().filter(|_| !installing);
                let title = if installing {
                    crate::i18n::t("Installing the update...").to_owned()
                } else {
                    crate::i18n::fmt(
                        // i18n: Calm Options → About, while the update downloads: {version} like "0.5.3"
                        crate::i18n::t("Downloading {version}"),
                        &[("version", &rel.version)],
                    )
                };
                let rc = Rect::from_min_size(pos2(x, y), vec2(w, 74.0));
                painter.rect(
                    rc,
                    CornerRadius::same(12),
                    Color32::TRANSPARENT,
                    Stroke::new(1.0, p.line2),
                    StrokeKind::Inside,
                );
                painter.text(
                    pos2(rc.left() + 14.0, rc.top() + 20.0),
                    Align2::LEFT_CENTER,
                    &title,
                    bold(13.0),
                    p.ink,
                );
                if let Some(f) = fraction {
                    painter.text(
                        pos2(rc.right() - 14.0, rc.top() + 20.0),
                        Align2::RIGHT_CENTER,
                        crate::i18n::percent(f64::from(f), 0),
                        font(12.5),
                        p.accent_text,
                    );
                }
                let bar = Rect::from_min_size(
                    pos2(rc.left() + 14.0, rc.top() + 34.0),
                    vec2(w - 28.0, 6.0),
                );
                painter.rect_filled(bar, CornerRadius::same(3), p.line);
                let (from, to) = match fraction {
                    Some(f) => (0.0, f.clamp(0.0, 1.0)),
                    None => {
                        let t = (r.ui.input(|i| i.time) as f32 * 0.7).fract();
                        ((t - 0.25).max(0.0), (t + 0.15).min(1.0))
                    }
                };
                painter.rect_filled(
                    Rect::from_min_max(
                        pos2(bar.left() + bar.width() * from, bar.top()),
                        pos2(bar.left() + bar.width() * to, bar.bottom()),
                    ),
                    CornerRadius::same(3),
                    p.accent,
                );
                painter.text(
                    pos2(rc.left() + 14.0, rc.top() + 56.0),
                    Align2::LEFT_CENTER,
                    // i18n: Calm Options → About, while the update downloads
                    crate::i18n::t("Your downloads keep going."),
                    font(11.5),
                    p.ink3,
                );
                h = rc.height();
            }
            Upd::Ready(_) => {
                let (clicked, rc) = card(
                    r.ui,
                    // i18n: Calm Options → About: the update is in place
                    crate::i18n::t("The update is installed"),
                    // i18n: Calm Options → About, under "The update is installed": MDM closes by itself in a moment, the new version starts
                    crate::i18n::t(
                        "MDM restarts in a moment to finish. Downloads resume where they were.",
                    ),
                    // i18n: Calm Options → About: button that closes MDM so the new version starts
                    Some(crate::i18n::t("Restart now")),
                    0.0,
                );
                if clicked {
                    self.calm.asks.push(Ask::RestartForUpdate);
                }
                h = rc.height();
            }
            Upd::Opened => {
                let line = crate::i18n::t("The update is open in your system's package installer.");
                let g = r.wrap(line, 12.5, p.ink2, w);
                let gh = g.size().y;
                painter.galley(pos2(x, y), g, p.ink2);
                h = gh;
            }
        }
        r.y = y + h;
        start_check |= std::mem::take(&mut self.calm.check_now)
            && matches!(self.calm.upd, Upd::Idle | Upd::Latest | Upd::Failed(_));
        if start_check && let Some(rt) = &self.calm.rt {
            self.s.update_checked = chrono::Utc::now().timestamp();
            self.calm.upd = Upd::Checking(crate::help::check(rt, &ctx));
        }
        if let (Some(rel), Some(rt)) = (start_job, &self.calm.rt)
            && let Some(asset) = crate::update::asset_for(install, &rel.version, &rel.assets)
        {
            let job = crate::update::Job::start(rt, &ctx, install, rel.assets.clone(), asset);
            self.calm.upd = Upd::Getting(rel, job);
        }
    }
}

/// "Download complete is snoozed until 14:30" (#741), as the classic page says it.
fn snooze_text(until: crate::finish::Until) -> String {
    match until {
        crate::finish::Until::At(t) => {
            use chrono::Timelike;
            let at = crate::clock::local_at(t)
                .map(|t| crate::regional::clock_time(t.hour(), t.minute()))
                .unwrap_or_default();
            crate::i18n::fmt(
                // i18n: Options, Downloads, under "Show download complete dialog": {time} when the snooze ends, like "14:30"
                crate::i18n::t("Download complete is snoozed until {time}"),
                &[("time", &crate::i18n::ltr(&at))],
            )
        }
        crate::finish::Until::Restart => {
            // i18n: Options, Downloads, under "Show download complete dialog": snoozed with "Until MDM restarts"
            crate::i18n::t("Download complete is snoozed until MDM restarts").to_owned()
        }
    }
}
