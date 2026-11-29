//! The progress window in the Calm layout (View → Interface → Calm): the file and how far it
//! is, a ring and the speed with its connections, this download's speed wave, then Status,
//! Speed limit and When done as cards, and the connections. It reads the same download and
//! keeps the same state as the classic window (`Progress`), and its controls give the same
//! actions; only the drawing is its own.

use std::time::{Duration, Instant};

use egui::{
    Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, ViewportId, pos2,
    vec2,
};
use mdm_engine::Snapshot;
use mdm_engine::download::ConnStatus;

use super::{
    Action, Progress, Tab, glide_frame, helper_line, pause_action, pause_button,
    rename_error_message, status_text, window_title,
};
use crate::app::calm::{
    Pal, alpha, arc_points, bold, bytes, eta, font, gradient_bar, gradient_text, hsl, line_galley,
    mb, paint_file_icon, paint_icon, pal, speed_color, speed_hue, speed_pair, speed_word, text_mid,
    text_width, tip,
};
use crate::model::{Item, Status};
use crate::winui::ButtonKind;

/// The window's width (points).
const W: f32 = 500.0;
/// The sides' margin.
const PAD: f32 = 16.0;
/// Connection rows in sight before the table scrolls.
const ROWS: usize = 4;
const ROW_H: f32 = 26.0;

const IC_MINI: &str = r#"<path d="M4 14h6v6M20 10h-6V4M14 10l6.5-6.5M3.5 20.5 10 14"/>"#;
const IC_X: &str = r#"<path d="M6 6l12 12M18 6 6 18"/>"#;
const IC_LOCK: &str = r#"<rect x="4.5" y="10.5" width="15" height="10.5" rx="3"/><path d="M8 10.5V7.8a4 4 0 0 1 8 0v2.7"/>"#;
const IC_LINK: &str = r#"<path d="M10.2 13.8a3.6 3.6 0 0 0 5.1 0l2.6-2.6a3.6 3.6 0 0 0-5.1-5.1l-.8.8"/><path d="M13.8 10.2a3.6 3.6 0 0 0-5.1 0l-2.6 2.6a3.6 3.6 0 0 0 5.1 5.1l.8-.8"/>"#;
const IC_CHECK: &str = r#"<path d="m5 12.5 4.5 4.5L19 7.5"/>"#;
const IC_GLOBE: &str = r#"<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>"#;
const IC_COPY: &str = r#"<rect x="8.5" y="8.5" width="11" height="11" rx="2.5"/><path d="M15.5 8.5V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v7.5a2 2 0 0 0 2 2h2.5"/>"#;
const IC_PAUSE: &str = r#"<path d="M8.5 5v14M15.5 5v14"/>"#;
const IC_PLAY: &str = r#"<path d="M8 5.5v13l10.5-6.5z" fill="currentColor"/>"#;
const IC_DOWN: &str = r#"<path d="m6 9 6 6 6-6"/>"#;

/// What only the Calm layout keeps between frames.
#[derive(Default)]
pub(super) struct View {
    /// The window has been drawn once (it opens with the details folded).
    opened: bool,
    /// This download's speed (MB/s) sampled every 0.7 s, oldest first (the wave).
    wave: Vec<f32>,
    sampled: Option<Instant>,
    /// The speed number as shown (it glides toward the real one).
    shown: f32,
    /// The page's height as last drawn: the window's.
    height: Option<f32>,
    /// The open list of a select (its key).
    menu: Option<&'static str>,
    /// When the address was copied (its button says so for a moment).
    copied: Option<Instant>,
}

/// A card row's left side: its label and, under it, a line that explains it.
struct Row<'a> {
    label: &'a str,
    note: Option<&'a str>,
    on: bool,
}

impl Progress {
    /// The window in the Calm layout: its own viewport, the same one the classic window uses
    /// (one per download), the same actions.
    pub(super) fn show_calm(
        &mut self,
        ctx: &egui::Context,
        item: &Item,
        snap: Option<&Snapshot>,
    ) -> Action {
        crate::crash::window("progress");
        // Calm's window opens compact: the connections are a click away (Show details).
        if !self.calm_view.opened {
            self.calm_view.opened = true;
            self.details = false;
        }
        let frac = item.fraction();
        let title = window_title(frac, &item.file_name);
        let segments: Vec<(u64, u64)> = match snap {
            Some(s) if !s.segments.is_empty() => s
                .segments
                .iter()
                .map(|g| (g.start, g.cursor.saturating_sub(g.start)))
                .collect(),
            _ => vec![(0, item.downloaded)],
        };
        let drawn = self.glide.step(
            ctx.input(|i| i.time),
            item.downloaded,
            &segments,
            item.status == Status::Complete,
        );
        let ring = match (frac, item.size.filter(|t| *t > 0)) {
            (Some(f), Some(t)) => (drawn.done / t as f64).clamp(0.0, 1.0).min(f),
            _ => 0.0,
        };
        self.sample_speed(item);
        let height = self.calm_view.height.unwrap_or(600.0);
        let shown = crate::dialogs::shown_size(ctx, [W, height]);
        let vid = ViewportId::from_hash_of(("progress", self.id));
        let key = Id::unique(("progress-pos", self.id));
        let mut builder = crate::quiet(crate::window_builder())
            .with_visible(false)
            .with_title(crate::i18n::os_text(&title))
            .with_inner_size(shown)
            .with_resizable(false)
            .with_icon(crate::app_icon())
            .with_maximize_button(false);
        // The page draws its own top row (the file, hiding, closing), as the main window's
        // Calm layout does: macOS keeps the window's frame without its title bar, elsewhere
        // the window has no frame of the system's.
        #[cfg(target_os = "macos")]
        {
            builder = builder
                .with_fullsize_content_view(true)
                .with_titlebar_shown(false)
                .with_title_shown(false)
                .with_titlebar_buttons_shown(false);
        }
        #[cfg(not(target_os = "macos"))]
        {
            builder = builder.with_decorations(false);
        }
        if let Some(p) = crate::dialogs::place(ctx, key, [W, height]) {
            builder = builder.with_position(p);
        }
        let minimize_hides = self.tray && self.minimize_to_tray;
        let segs = drawn.segments;
        let action = ctx.show_viewport_immediate(vid, builder, |ui, _| {
            crate::dialogs::keyboard_to_click(ui.ctx());
            crate::winui::name_window(ui, &title);
            let close = crate::dialogs::close_requested(ui);
            if !close
                && !self.minimized
                && minimize_hides
                && ui.ctx().input(|i| i.viewport().minimized == Some(true))
            {
                return Action::Hide;
            }
            let p = pal();
            let action = egui::CentralPanel::no_frame()
                .frame(egui::Frame::new().fill(p.bg))
                .show(ui, |ui| self.calm_page(ui, &p, item, snap, ring, &segs))
                .inner;
            crate::chrome::tell_screen_readers(ui.ctx());
            if close {
                return Action::Close;
            }
            if matches!(action, Action::None)
                && self.calm_view.menu.is_none()
                && crate::winui::escape_pressed(ui)
            {
                Action::Close
            } else {
                action
            }
        });
        crate::dialogs::follow_scale(ctx, vid, key, shown);
        let minimized = ctx.input_for(vid, |i| i.viewport().minimized) == Some(true);
        let ppp = ctx.input_for(vid, |i| i.pixels_per_point);
        if item.live.is_some() && !minimized {
            if let Some(every) = glide_frame(drawn.rate, item.size, ppp, self.main_shown) {
                ctx.request_repaint_after(every);
            }
            // The speed number glides, and the wave takes a sample every 0.7 s.
            let gliding = (self.calm_view.shown - (item.rate() / 1e6) as f32).abs() > 0.01;
            ctx.request_repaint_after(Duration::from_millis(if gliding { 40 } else { 700 }));
        }
        let closing = matches!(action, Action::Close | Action::Cancel | Action::Hide);
        // Shown in front without taking the focus (the app the download came from keeps it):
        // never activated, floated over the other apps' windows once it is on screen.
        crate::dialogs::keep_theme(ctx, vid, key, &title, pal().dark, !closing, false);
        #[cfg(target_os = "macos")]
        if !closing && !self.minimized && !crate::offscreen() {
            let floated = key.with("floated");
            if !ctx.data(|d| d.get_temp::<bool>(floated).unwrap_or(false))
                && crate::unix::macos_float_window(&title)
            {
                ctx.data_mut(|d| d.insert_temp(floated, true));
            }
        }
        if self.minimized && !self.minimized_sent {
            let shown = ctx.data(|d| d.get_temp::<bool>(key.with("shown")).unwrap_or(false));
            if shown {
                ctx.send_viewport_cmd_to(vid, egui::ViewportCommand::Minimized(true));
                self.minimized_sent = true;
                ctx.request_repaint();
            }
        } else if self.minimized_sent
            && ctx.input_for(vid, |i| i.viewport().minimized) == Some(false)
        {
            self.minimized = false;
            self.minimized_sent = false;
        }
        let action = self.pending_action(action);
        if matches!(action, Action::Close | Action::Cancel) {
            crate::dialogs::forget_place(ctx, key);
        }
        action
    }

    /// The speed history of this download (the wave) and the number as it glides.
    fn sample_speed(&mut self, item: &Item) {
        let now = Instant::now();
        let running = item.status == Status::Downloading && item.live.is_some();
        let v = if running {
            (item.rate() / 1e6) as f32
        } else {
            0.0
        };
        let st = &mut self.calm_view;
        if running
            && st
                .sampled
                .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(700))
        {
            st.sampled = Some(now);
            st.wave.push(v);
            if st.wave.len() > 40 {
                st.wave.remove(0);
            }
            if st.wave.len() < 2 {
                st.wave.insert(0, v);
            }
        }
        st.shown += (v - st.shown) * 0.12;
        if (st.shown - v).abs() < 0.01 {
            st.shown = v;
        }
        st.shown = st.shown.max(0.0);
    }

    /// The page, top to bottom; returns what was asked for.
    fn calm_page(
        &mut self,
        ui: &mut Ui,
        p: &Pal,
        item: &Item,
        snap: Option<&Snapshot>,
        ring: f64,
        segs: &[(u64, f64)],
    ) -> Action {
        self.sync_rename_from_item(item);
        if let Some(wait) = self.poll_rename_autosave(Instant::now()) {
            ui.ctx()
                .request_repaint_after(wait + Duration::from_millis(15));
        }
        self.init_limits(item);
        let painter = ui.painter().clone();
        let o = ui.max_rect().min;
        let w = ui.max_rect().width();
        let (x0, x1) = (o.x + PAD, o.x + w - PAD);
        let mut action = Action::None;
        let running = item.status == Status::Downloading && !item.past_last_byte();
        let left = item.seconds_left();
        let frac = item.fraction();
        let status = status_text(item, snap, explained(item));

        // ---- header -----------------------------------------------------------------------
        let top = o.y + 14.0;
        let close = Rect::from_min_size(pos2(x1 - 26.0, top + 3.0), vec2(26.0, 26.0));
        let mini = close.translate(vec2(-28.0, 0.0));
        let drag = Rect::from_min_max(o, pos2(mini.left() - 4.0, top + 34.0));
        let dresp = ui.interact(
            drag,
            Id::unique(("calm-progress-drag", self.id)),
            Sense::drag(),
        );
        if dresp.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        paint_file_icon(
            ui,
            &painter,
            Rect::from_min_size(pos2(x0, top + 3.0), vec2(22.0, 26.0)),
            &item.file_name,
        );
        let tx = x0 + 32.0;
        text_mid(
            &painter,
            tx,
            top + 8.0,
            &[(item.file_name.as_str(), 13.0, p.ink)],
            mini.left() - 8.0 - tx,
            true,
        );
        let head = head_line(item, frac, left, &status);
        text_mid(
            &painter,
            tx,
            top + 25.0,
            &[(head.as_str(), 12.5, p.ink2)],
            mini.left() - 8.0 - tx,
            false,
        );
        // i18n: Calm progress window: tooltip of the button that hides the window (the download goes on, shown in the main window's island)
        let keep = crate::i18n::t("Keep it in the island");
        if icon_button(ui, p, &painter, mini, ("calm-mini", self.id), IC_MINI, keep).clicked() {
            action = Action::Hide;
        }
        // i18n: Calm progress window: tooltip of the button that closes the window (the download goes on)
        let close_t = crate::i18n::t("Close");
        if icon_button(
            ui,
            p,
            &painter,
            close,
            ("calm-close", self.id),
            IC_X,
            close_t,
        )
        .clicked()
        {
            action = Action::Close;
        }

        // ---- hero: the ring, the speed and its connections ---------------------------------
        let hero_bottom = top + 34.0 + 4.0 + 50.0;
        let rc = Rect::from_min_size(pos2(x0, hero_bottom - 44.0), vec2(44.0, 44.0));
        progress_ring(&painter, p, rc, ring as f32);
        let lx = rc.right() + 12.0;
        let big = match frac {
            // Cut, not rounded, as the line under the name is (3.96 % is 3.9, not 4.0).
            Some(f) => (
                format!("{:.1}", (f * 1000.0).floor() / 10.0),
                "%".to_owned(),
            ),
            None => {
                let (n, u) = bytes(item.downloaded);
                (n, format!(" {u}"))
            }
        };
        text_mid(
            &painter,
            lx,
            rc.top() + 13.0,
            &[(big.0.as_str(), 22.0, p.ink)],
            200.0,
            true,
        );
        let bw = painter
            .layout_no_wrap(big.0.clone(), bold(22.0), Color32::WHITE)
            .size()
            .x;
        text_mid(
            &painter,
            lx + bw + 2.0,
            rc.top() + 15.0,
            &[(big.1.as_str(), 13.0, p.ink3)],
            80.0,
            false,
        );
        let sub = sub_line(item, left, &status);
        text_mid(
            &painter,
            lx,
            rc.top() + 35.0,
            &[(sub.as_str(), 11.5, p.ink3)],
            w * 0.45,
            false,
        );
        self.speed_box(ui, p, &painter, x1, hero_bottom, item, snap, running);

        // ---- this download's speed wave ----------------------------------------------------
        let wave = Rect::from_min_size(pos2(o.x, hero_bottom + 6.0), vec2(w, 46.0));
        speed_wave(&painter, p, wave, &self.calm_view.wave);

        // ---- tabs --------------------------------------------------------------------------
        let tabs_top = wave.bottom() + 10.0;
        let tabs = [
            // i18n: Calm progress window: tab with how the download is going
            (Tab::Status, crate::i18n::t("Status")),
            // i18n: Calm progress window: tab with this download's speed limit
            (Tab::Limiter, crate::i18n::t("Speed limit")),
            // i18n: Calm progress window: tab with what happens when the download finishes
            (Tab::Completion, crate::i18n::t("When done")),
        ];
        if let Some(t) = segmented(
            ui,
            p,
            &painter,
            pos2(x0, tabs_top),
            &tabs,
            self.tab,
            self.id,
        ) {
            self.tab = t;
            self.calm_view.menu = None;
        }
        let mut y = tabs_top + 30.0 + 4.0 + 4.0;

        // ---- the tab's page ----------------------------------------------------------------
        let torrent = item.torrent.is_some();
        match self.tab {
            Tab::Status => {
                y = self.status_card(ui, p, &painter, x0, x1, y, item, snap, &status);
                y = self.rename_line(ui, p, &painter, x0, x1, y + 8.0, item);
                if self.details && !torrent {
                    y = connections(ui, p, &painter, x0, x1, y, item, snap, segs, self.id);
                }
            }
            Tab::Limiter => y = self.limit_card(ui, p, &painter, x0, x1, y, item),
            Tab::Completion => y = self.done_card(ui, p, &painter, x0, x1, y, item),
        }

        // ---- footer ------------------------------------------------------------------------
        let fy = y + 4.0 + 10.0;
        let mut right = x1;
        // Done: the toast's choices (Open, Show in folder) and Close, in place of Pause/Cancel.
        let done = item.status == Status::Complete;
        if done {
            // i18n: Calm progress window, the download finished: closes the window
            let close_t = crate::i18n::t("Close");
            let cw = button_width(&painter, close_t, false);
            let cr = Rect::from_min_size(pos2(right - cw, fy), vec2(cw, 28.0));
            if button(
                ui,
                p,
                &painter,
                cr,
                ("calm-done-close", self.id),
                close_t,
                None,
                true,
                true,
                true,
            )
            .clicked()
            {
                action = Action::Close;
            }
            right = cr.left() - 8.0;
            // i18n: Calm progress window, the download finished: opens the file
            let open_t = crate::i18n::t("Open");
            let ow = button_width(&painter, open_t, false);
            let or = Rect::from_min_size(pos2(right - ow, fy), vec2(ow, 28.0));
            if button(
                ui,
                p,
                &painter,
                or,
                ("calm-done-open", self.id),
                open_t,
                None,
                false,
                true,
                false,
            )
            .clicked()
            {
                action = Action::Open;
            }
            right = or.left() - 8.0;
            // i18n: Calm progress window, the download finished: shows the file in Finder (Explorer, the file manager)
            let reveal_t = crate::i18n::t("Show in folder");
            let rw = button_width(&painter, reveal_t, false);
            let rr = Rect::from_min_size(pos2(right - rw, fy), vec2(rw, 28.0));
            if button(
                ui,
                p,
                &painter,
                rr,
                ("calm-done-reveal", self.id),
                reveal_t,
                None,
                false,
                true,
                false,
            )
            .clicked()
            {
                action = Action::Reveal;
            }
        }
        if !done {
            let cancel_t = crate::i18n::t("Cancel");
            let cw = button_width(&painter, cancel_t, false);
            let cr = Rect::from_min_size(pos2(right - cw, fy), vec2(cw, 28.0));
            if button(
                ui,
                p,
                &painter,
                cr,
                ("calm-cancel", self.id),
                cancel_t,
                None,
                true,
                true,
                true,
            )
            .clicked()
            {
                action = Action::Cancel;
            }
            right = cr.left() - 8.0;
            let live = item.live_state();
            let endless = item.endless();
            let (label, kind) = pause_button(item.status, live, endless);
            let label = crate::i18n::t(label);
            let icon = if item.status == Status::Downloading {
                IC_PAUSE
            } else {
                IC_PLAY
            };
            let pw = button_width(&painter, label, true);
            let pr = Rect::from_min_size(pos2(right - pw, fy), vec2(pw, 28.0));
            if button(
                ui,
                p,
                &painter,
                pr,
                ("calm-pause", self.id),
                label,
                Some(icon),
                false,
                kind != ButtonKind::Disabled,
                false,
            )
            .clicked()
            {
                action = pause_action(item.status == Status::Downloading, live, endless);
            }
            right = pr.left() - 8.0;
            if item.got_web_page() {
                let open_t = crate::i18n::t("Open in browser");
                let ow = button_width(&painter, open_t, false);
                let orr = Rect::from_min_size(pos2(right - ow, fy), vec2(ow, 28.0));
                if button(
                    ui,
                    p,
                    &painter,
                    orr,
                    ("calm-open", self.id),
                    open_t,
                    None,
                    false,
                    true,
                    false,
                )
                .clicked()
                {
                    crate::launch::open_page(item.url.as_str());
                }
            }
        }
        if self.tab == Tab::Status && !torrent {
            let more = if self.details {
                // i18n: Calm progress window: button that folds away the connections
                crate::i18n::t("Hide details")
            } else {
                // i18n: Calm progress window: button that shows the connections again
                crate::i18n::t("Show details")
            };
            let mw = button_width(&painter, more, false);
            let mr = Rect::from_min_size(pos2(x0, fy), vec2(mw, 28.0));
            if button(
                ui,
                p,
                &painter,
                mr,
                ("calm-more", self.id),
                more,
                None,
                true,
                true,
                false,
            )
            .clicked()
            {
                self.details = !self.details;
            }
        }
        let height = (fy + 28.0 + 14.0 - o.y).ceil();
        if self.calm_view.height != Some(height) {
            self.calm_view.height = Some(height);
            ui.ctx().request_repaint();
        }
        action
    }

    /// The speed: the connections as bars, the number in its colours, "8 connections · Fast";
    /// its right edge at `right`, its bottom at `bottom`.
    #[allow(clippy::too_many_arguments)]
    fn speed_box(
        &mut self,
        ui: &Ui,
        p: &Pal,
        painter: &egui::Painter,
        right: f32,
        bottom: f32,
        item: &Item,
        snap: Option<&Snapshot>,
        running: bool,
    ) {
        let v = if running { self.calm_view.shown } else { 0.0 };
        let num = format!("{v:.1}");
        let unit_w = text_width(painter, "MB/s", 11.0);
        let num_w = painter
            .layout_no_wrap(num.clone(), bold(22.0), Color32::WHITE)
            .size()
            .x;
        let num_x = right - unit_w - 4.0 - num_w;
        let num_cy = bottom - 50.0 + 16.0;
        let (s1, s2) = speed_pair(v, p.dark);
        if v > 0.05 {
            gradient_text(ui, painter, num_x, num_cy, &num, bold(22.0), s1, s2);
        } else {
            painter.text(
                pos2(num_x, num_cy),
                Align2::LEFT_CENTER,
                &num,
                bold(22.0),
                p.ink2,
            );
        }
        painter.text(
            pos2(right, num_cy + 3.0),
            Align2::RIGHT_CENTER,
            "MB/s",
            font(11.0),
            p.ink3,
        );
        let lanes: Vec<f32> = if running {
            snap.map(|s| {
                s.connections
                    .iter()
                    .filter(|c| matches!(c.status, ConnStatus::Receiving))
                    .map(|c| c.speed as f32)
                    .collect()
            })
            .unwrap_or_default()
        } else {
            Vec::new()
        };
        let conns = if running {
            snap.map_or(0, |s| {
                s.connections
                    .iter()
                    .filter(|c| {
                        matches!(
                            c.status,
                            ConnStatus::Receiving
                                | ConnStatus::Connecting
                                | ConnStatus::Retrying(_)
                        )
                    })
                    .count()
            })
        } else {
            0
        };
        let word = if running { speed_word(v) } else { "" };
        let cap_y = bottom - 8.0;
        let conns_txt = crate::i18n::tn(conns as u64, "{n} connection", "{n} connections");
        let word_w = if word.is_empty() {
            0.0
        } else {
            painter
                .layout_no_wrap(crate::i18n::t(word).to_owned(), bold(11.5), Color32::WHITE)
                .size()
                .x
                + 14.0
        };
        let cap_w = text_width(painter, &conns_txt, 11.5) + word_w;
        painter.text(
            pos2(right - word_w, cap_y),
            Align2::RIGHT_CENTER,
            &conns_txt,
            font(11.5),
            p.ink3,
        );
        if !word.is_empty() {
            painter.text(
                pos2(right, cap_y),
                Align2::RIGHT_CENTER,
                crate::i18n::t(word),
                bold(11.5),
                speed_color(v, p.dark),
            );
            painter.text(
                pos2(right - word_w + 7.0, cap_y),
                Align2::CENTER_CENTER,
                "·",
                font(11.5),
                p.ink3,
            );
        }
        if !lanes.is_empty() {
            let column = (unit_w + 4.0 + num_w).max(cap_w);
            let maxl = lanes.iter().cloned().fold(1.0, f32::max);
            let n = lanes.len().min(40);
            let lx = right - column - 14.0 - n as f32 * 5.0 + 2.0;
            let bottom_c = if p.dark {
                hsl(speed_hue(v) / 360.0, 0.88, 0.60)
            } else {
                hsl(speed_hue(v) / 360.0, 0.88, 0.40)
            };
            for (k, l) in lanes.iter().take(n).enumerate() {
                let h = 5.0 + 21.0 * (l / maxl).clamp(0.15, 1.0);
                let x = lx + k as f32 * 5.0;
                gradient_bar(
                    painter,
                    Rect::from_min_max(pos2(x, bottom - h), pos2(x + 3.0, bottom)),
                    s2,
                    bottom_c,
                );
            }
        }
        let _ = item;
    }

    /// The Status card: the address, the state, the sizes, the speed, the time left, whether
    /// it can resume and where its server is. Returns its bottom.
    #[allow(clippy::too_many_arguments)]
    fn status_card(
        &mut self,
        ui: &Ui,
        p: &Pal,
        painter: &egui::Painter,
        x0: f32,
        x1: f32,
        y: f32,
        item: &Item,
        snap: Option<&Snapshot>,
        status: &str,
    ) -> f32 {
        let bg = painter.add(egui::Shape::Noop);
        let (ix0, ix1) = (x0 + 14.0, x1 - 14.0);
        // The address, as the list's rows show it: a padlock for https, the link badge, the
        // domain bright and the path faint; the copy button at the end.
        let addr = item.file_address().to_string();
        let cy = y + 20.0;
        let copy = Rect::from_center_size(pos2(ix1 - 11.0, cy), vec2(24.0, 24.0));
        let mut ax = ix0;
        if addr.starts_with("https") {
            paint_icon(
                ui,
                painter,
                "lock",
                IC_LOCK,
                p.ok,
                Rect::from_center_size(pos2(ax + 6.0, cy), vec2(12.0, 12.0)),
                2.0,
            );
            ax += 17.0;
        }
        let badge = Rect::from_center_size(pos2(ax + 8.0, cy), vec2(16.0, 16.0));
        painter.rect_filled(badge, CornerRadius::same(5), p.accent);
        paint_icon(
            ui,
            painter,
            "link",
            IC_LINK,
            Color32::WHITE,
            badge.shrink(2.5),
            2.4,
        );
        ax += 24.0;
        let (host, path) = crate::app::calm::host_and_path(&addr);
        text_mid(
            painter,
            ax,
            cy,
            &[(host.as_str(), 12.5, p.ink), (path.as_str(), 12.5, p.ink3)],
            copy.left() - 8.0 - ax,
            false,
        );
        let copied = self
            .calm_view
            .copied
            .is_some_and(|t| t.elapsed() < Duration::from_millis(1200));
        // i18n: Calm progress window: tooltip of the button that copies the download's address
        let copy_t = crate::i18n::t("Copy the address");
        // i18n: Calm progress window: said for a moment once the address is copied
        let done_t = crate::i18n::t("Copied");
        let cresp = icon_button(
            ui,
            p,
            painter,
            copy,
            ("calm-copy", self.id),
            IC_COPY,
            if copied { done_t } else { copy_t },
        );
        if cresp.clicked() {
            ui.ctx().copy_text(addr.clone());
            self.calm_view.copied = Some(Instant::now());
        }
        if copied {
            tip(ui, p, copy, done_t);
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        // The chips: the state, whether it resumes, the server.
        let chip_y = y + 46.0;
        let mut cx = ix0;
        let mut chip = |icon: Option<(&str, &str)>,
                        dot: Option<Color32>,
                        text: &str,
                        ink: Color32,
                        fill: Color32| {
            let tw = text_width(painter, text, 11.5);
            let lead = if icon.is_some() || dot.is_some() {
                16.0
            } else {
                0.0
            };
            let w = 10.0 + lead + tw + 10.0;
            if cx + w > ix1 {
                return;
            }
            let r = Rect::from_min_size(pos2(cx, chip_y), vec2(w, 22.0));
            painter.rect_filled(r, CornerRadius::same(11), fill);
            if let Some(c) = dot {
                painter.circle_filled(pos2(r.left() + 13.0, r.center().y), 3.0, c);
            }
            if let Some((key, svg)) = icon {
                paint_icon(
                    ui,
                    painter,
                    key,
                    svg,
                    ink,
                    Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(12.0, 12.0)),
                    2.0,
                );
            }
            text_mid(
                painter,
                r.left() + 10.0 + lead,
                r.center().y,
                &[(text, 11.5, ink)],
                tw + 2.0,
                false,
            );
            cx += w + 6.0;
        };
        let dot = match item.status {
            Status::Downloading => p.accent,
            Status::Stopped => p.warn,
            Status::Error => p.bad,
            Status::Complete => p.ok,
            Status::Queued => p.ink3,
        };
        let status_t = calm_ellipsis(status);
        chip(None, Some(dot), &status_t, p.ink, alpha(dot, 0.14));
        match item.resumable {
            // i18n: Calm progress window: a chip: the server lets a stopped download continue
            Some(true) => chip(
                Some(("ok", IC_CHECK)),
                None,
                crate::i18n::t("Resumable"),
                p.ok,
                alpha(p.ok, 0.13),
            ),
            // i18n: Calm progress window: a chip: the server doesn't let a stopped download continue
            Some(false) => chip(None, None, crate::i18n::t("Can’t resume"), p.ink2, p.line),
            None => {}
        }
        let seen = snap
            .and_then(|s| s.server.as_ref())
            .map(crate::whereis::Seen::from)
            .or_else(|| item.server.clone());
        if let Some(why) = item.video_helper() {
            chip(
                Some(("srv", IC_GLOBE)),
                None,
                &helper_line(&why),
                p.ink2,
                p.line,
            );
        } else if item.torrent.is_none()
            && item.gallery.is_none()
            && let Some(ms) = seen.as_ref().and_then(|s| s.rtt_ms)
        {
            // i18n: Calm progress window: a chip: how long the server takes to answer; {n} is milliseconds
            let t = crate::i18n::fmt(
                crate::i18n::t("Server {n} ms away"),
                &[("n", &ms.max(1).to_string())],
            );
            chip(Some(("srv", IC_GLOBE)), None, &t, p.ink2, p.line);
        }
        let mut ry = chip_y + 22.0 + 12.0;
        if explained(item) {
            // The reason takes the place of the numbers, which say nothing then.
            painter.line_segment([pos2(ix0, ry), pos2(ix1, ry)], Stroke::new(1.0, p.line));
            let why = crate::i18n::sentence_start(item.error.as_deref().unwrap_or_default());
            let mut job =
                egui::text::LayoutJob::simple(why.to_string(), font(12.0), p.ink, ix1 - ix0);
            job.wrap.max_rows = 4;
            let g = painter.layout_job(job);
            let h = g.size().y + 16.0;
            painter.galley(pos2(ix0, ry + 8.0), g, p.ink);
            ry += h;
        } else {
            // The numbers: four tiles, each a heading, the figure (its unit faint) and a line.
            painter.line_segment([pos2(ix0, ry), pos2(ix1, ry)], Stroke::new(1.0, p.line));
            let split = |t: String| -> (String, String) {
                match t.rsplit_once(' ') {
                    Some((n, u)) if n.chars().any(|c| c.is_ascii_digit()) => {
                        (n.to_owned(), format!(" {u}"))
                    }
                    _ => (t, String::new()),
                }
            };
            let pct = item
                .fraction()
                .map(|f| format!("{:.1}%", f * 100.0))
                .unwrap_or_default();
            let size = item.size.map_or_else(|| "—".to_owned(), size_text);
            let downloading = item.status == Status::Downloading && !item.past_last_byte();
            let (rate, rate_sub) = if downloading {
                let r = format!("{} MB/s", mb(item.rate()));
                let sub = self.limit.map(|l| l.after("")).unwrap_or_default();
                (
                    r,
                    sub.trim()
                        .trim_start_matches('(')
                        .trim_end_matches(')')
                        .to_owned(),
                )
            } else {
                ("—".to_owned(), String::new())
            };
            let left = item.seconds_left();
            let left_t = left.map_or_else(|| "—".to_owned(), eta);
            let by = match (downloading, left) {
                (true, Some(s)) => {
                    use chrono::Timelike;
                    let at = crate::clock::now()
                        + chrono::Duration::seconds(s.clamp(0.0, 86_400.0 * 30.0) as i64);
                    crate::i18n::fmt(
                        crate::i18n::t("done by {time}"),
                        &[("time", &crate::regional::clock_time(at.hour(), at.minute()))],
                    )
                }
                _ => String::new(),
            };
            // i18n: Calm progress window: under the downloaded size, "3.6% of 700 MB"
            let of = if item.size.is_some() {
                crate::i18n::fmt(
                    crate::i18n::t("{pct} of {size}"),
                    &[("pct", &pct), ("size", &size)],
                )
            } else {
                String::new()
            };
            let conns = snap
                .map(|s| s.connections.iter().filter(|c| c.speed > 0).count())
                .unwrap_or(0);
            let conns_t = if downloading && conns > 0 {
                crate::i18n::tn(conns as u64, "{n} connection", "{n} connections")
            } else {
                rate_sub.clone()
            };
            let tiles: [(&str, (String, String), String, Color32); 4] = [
                (
                    crate::i18n::t("Downloaded"),
                    split(size_text(item.downloaded)),
                    of,
                    p.ink,
                ),
                (
                    crate::i18n::t("Speed"),
                    split(rate),
                    if rate_sub.is_empty() {
                        conns_t
                    } else {
                        rate_sub
                    },
                    if downloading { p.accent_text } else { p.ink },
                ),
                (crate::i18n::t("Time left"), split(left_t), by, p.ink),
                (
                    crate::i18n::t("File size"),
                    split(size),
                    String::new(),
                    p.ink,
                ),
            ];
            let tw = (ix1 - ix0) / 4.0;
            let ty = ry + 12.0;
            for (k, (head, (num, unit), sub, ink)) in tiles.iter().enumerate() {
                let tx = ix0 + k as f32 * tw;
                if k > 0 {
                    painter.line_segment(
                        [pos2(tx - 1.0, ty + 2.0), pos2(tx - 1.0, ty + 50.0)],
                        Stroke::new(1.0, p.line),
                    );
                }
                let lx = tx + if k > 0 { 12.0 } else { 0.0 };
                let room = tw - if k > 0 { 16.0 } else { 6.0 };
                crate::app::calm::tracked(
                    painter,
                    lx,
                    ty + 6.0,
                    &head.to_uppercase(),
                    font(10.0),
                    p.ink3,
                    0.08,
                );
                text_mid(
                    painter,
                    lx,
                    ty + 26.0,
                    &[(num.as_str(), 17.0, *ink), (unit.as_str(), 11.5, p.ink3)],
                    room,
                    true,
                );
                if !sub.is_empty() {
                    text_mid(
                        painter,
                        lx,
                        ty + 45.0,
                        &[(sub.as_str(), 11.0, p.ink3)],
                        room,
                        false,
                    );
                }
            }
            ry = ty + 58.0;
        }
        let card = Rect::from_min_max(pos2(x0, y), pos2(x1, ry + 2.0));
        painter.set(bg, card_shape(p, card, 12));
        card.bottom()
    }

    /// The rename box and its button (the classic window's deferred rename). Returns its bottom.
    #[allow(clippy::too_many_arguments)]
    fn rename_line(
        &mut self,
        ui: &mut Ui,
        p: &Pal,
        painter: &egui::Painter,
        x0: f32,
        x1: f32,
        y: f32,
        item: &Item,
    ) -> f32 {
        let disabled_reason = (item.status != Status::Complete)
            .then_some(self.rename_disabled_reason)
            .flatten();
        let enabled = item.status != Status::Complete && disabled_reason.is_none();
        let validated = crate::deferred_rename::validate_name(&self.rename_text);
        let error_reason = if enabled {
            validated.as_ref().err().copied().map(rename_error_message)
        } else {
            None
        };
        let dirty = match &validated {
            Ok(norm) => *norm != self.rename_saved,
            Err(_) => false,
        };
        let saved = enabled && self.rename_show_saved && !dirty;
        // i18n: Calm progress window: once the new name is saved, in the Rename button's place
        let saved_t = crate::i18n::t("Saved");
        let label = if saved {
            saved_t
        } else {
            crate::i18n::t("Rename")
        };
        let bw = button_width(painter, label, false);
        let br = Rect::from_min_size(pos2(x1 - bw, y), vec2(bw, 26.0));
        let er = Rect::from_min_max(pos2(x0, y), pos2(br.left() - 8.0, y + 26.0));
        // i18n: Calm progress window: placeholder of the box for the name the file gets once downloaded
        let hint = crate::i18n::t("Rename the file");
        let hint = if item.file_name.is_empty() {
            hint.to_owned()
        } else {
            item.file_name.clone()
        };
        let edit = text_field(
            ui,
            p,
            painter,
            er,
            ("calm-rename", self.id),
            &mut self.rename_text,
            &hint,
            enabled,
            error_reason.is_some(),
            egui::Align::LEFT,
        );
        if edit.changed() {
            self.on_rename_text_changed(Instant::now());
        }
        let can_confirm = enabled
            && validated.is_ok()
            && (dirty || (!self.rename_text.trim().is_empty() && !self.rename_show_saved));
        let bresp = button(
            ui,
            p,
            painter,
            br,
            ("calm-rename-btn", self.id),
            label,
            None,
            false,
            can_confirm,
            false,
        );
        if saved {
            // The saved word in green over the disabled button.
            painter.rect_filled(br.shrink(1.0), CornerRadius::same(8), p.bg);
            painter.text(
                br.center(),
                Align2::CENTER_CENTER,
                saved_t,
                font(12.0),
                p.ok,
            );
        }
        let enter = edit.has_focus() && crate::winui::take_key(ui, egui::Key::Enter);
        let assistive = crate::winui::value_set_by_assistive(&edit);
        if let Some(reason) = error_reason.or(disabled_reason) {
            let why = crate::i18n::t(reason);
            if edit.hovered() || bresp.hovered() || (error_reason.is_some() && edit.has_focus()) {
                tip(ui, p, er, why);
            }
        }
        if enabled
            && (bresp.clicked() || enter || assistive)
            && let Ok(norm) = validated
            && (dirty || norm.is_some())
        {
            self.commit_rename(norm);
        }
        br.bottom()
    }

    /// Speed limit: the classic window's Speed Limiter, as a card. Returns its bottom.
    #[allow(clippy::too_many_arguments)]
    fn limit_card(
        &mut self,
        ui: &mut Ui,
        p: &Pal,
        painter: &egui::Painter,
        x0: f32,
        x1: f32,
        y: f32,
        item: &Item,
    ) -> f32 {
        let bg = painter.add(egui::Shape::Noop);
        let (ix0, ix1) = (x0 + 14.0, x1 - 14.0);
        let mut ry = y;
        let mut lines = Vec::new();
        let was_on = self.limiter;
        let remembered = self.remember;
        let mut typed = false;
        // i18n: Calm progress window, Speed limit: switch that limits this download's speed
        let l1 = crate::i18n::t("Limit this download’s speed");
        // i18n: Calm progress window, Speed limit: under the switch: other downloads are not slowed
        let n1 = crate::i18n::t("Others keep their own speed.");
        let rh = row(
            painter,
            p,
            ix0,
            ry,
            &Row {
                label: l1,
                note: Some(n1),
                on: true,
            },
        );
        switch(
            ui,
            p,
            painter,
            pos2(ix1, ry + rh / 2.0),
            ("calm-lim", self.id),
            &mut self.limiter,
            true,
            l1,
        );
        ry += rh;
        lines.push(ry);
        // i18n: Calm progress window, Speed limit: label before the box with the most this download may take
        let l2 = crate::i18n::t("Maximum speed");
        let rh = row(
            painter,
            p,
            ix0,
            ry,
            &Row {
                label: l2,
                note: None,
                on: self.limiter,
            },
        );
        let unit = crate::i18n::t("KBytes/sec");
        let uw = text_width(painter, unit, 12.0);
        painter.text(
            pos2(ix1, ry + rh / 2.0),
            Align2::RIGHT_CENTER,
            unit,
            font(12.0),
            p.ink3,
        );
        let br = Rect::from_min_size(
            pos2(ix1 - uw - 8.0 - 70.0, ry + rh / 2.0 - 14.0),
            vec2(70.0, 28.0),
        );
        let resp = text_field(
            ui,
            p,
            painter,
            br,
            ("calm-lim-kb", self.id),
            &mut self.limit_kb,
            "",
            self.limiter,
            false,
            egui::Align::RIGHT,
        );
        self.limit_kb.retain(|c| c.is_ascii_digit());
        typed |= resp.lost_focus()
            || (resp.has_focus() && crate::winui::enter_pressed(ui))
            || crate::winui::value_set_by_assistive(&resp);
        ry += rh;
        lines.push(ry);
        // i18n: Calm progress window, Speed limit: switch that keeps this limit for the file
        let l3 = crate::i18n::t("Remember for this file");
        // i18n: Calm progress window, Speed limit: under the switch: the limit stays when the download is stopped and resumed
        let n3 = crate::i18n::t("Kept when it stops and resumes.");
        let rh = row(
            painter,
            p,
            ix0,
            ry,
            &Row {
                label: l3,
                note: Some(n3),
                on: true,
            },
        );
        switch(
            ui,
            p,
            painter,
            pos2(ix1, ry + rh / 2.0),
            ("calm-rem", self.id),
            &mut self.remember,
            true,
            l3,
        );
        ry += rh;
        let kb: u64 = self.limit_kb.parse().unwrap_or(0);
        if (was_on != self.limiter || (self.limiter && typed) || remembered != self.remember)
            && !(self.limiter && kb == 0)
        {
            self.pending_limit = Some((self.limiter.then_some(kb * 1024), self.remember));
        }
        if item.torrent.is_some() {
            lines.push(ry);
            let up_was = self.up_on;
            let l4 = crate::i18n::t("Limit uploading");
            let rh = row(
                painter,
                p,
                ix0,
                ry,
                &Row {
                    label: l4,
                    note: None,
                    on: true,
                },
            );
            switch(
                ui,
                p,
                painter,
                pos2(ix1, ry + rh / 2.0),
                ("calm-up", self.id),
                &mut self.up_on,
                true,
                l4,
            );
            ry += rh;
            lines.push(ry);
            let l5 = crate::i18n::t("Maximum upload speed:");
            let l5 = l5.trim_end_matches(':');
            let rh = row(
                painter,
                p,
                ix0,
                ry,
                &Row {
                    label: l5,
                    note: None,
                    on: self.up_on,
                },
            );
            painter.text(
                pos2(ix1, ry + rh / 2.0),
                Align2::RIGHT_CENTER,
                unit,
                font(12.0),
                p.ink3,
            );
            let br = br.translate(vec2(0.0, ry + rh / 2.0 - 14.0 - br.top()));
            let resp = text_field(
                ui,
                p,
                painter,
                br,
                ("calm-up-kb", self.id),
                &mut self.up_kb,
                "",
                self.up_on,
                false,
                egui::Align::RIGHT,
            );
            self.up_kb.retain(|c| c.is_ascii_digit());
            let typed = resp.lost_focus()
                || (resp.has_focus() && crate::winui::enter_pressed(ui))
                || crate::winui::value_set_by_assistive(&resp);
            let kb: u64 = self.up_kb.parse().unwrap_or(0);
            if (up_was != self.up_on || (self.up_on && typed)) && !(self.up_on && kb == 0) {
                self.pending_upload = Some(self.up_on.then_some(kb * 1024));
            }
            ry += rh;
        }
        let card = Rect::from_min_max(pos2(x0, y), pos2(x1, ry));
        painter.set(bg, card_shape(p, card, 12));
        for l in lines {
            painter.line_segment([pos2(ix0, l), pos2(ix1, l)], Stroke::new(1.0, p.line));
        }
        card.bottom()
    }

    /// When done: the classic window's Options on completion, as a card. Returns its bottom.
    #[allow(clippy::too_many_arguments)]
    fn done_card(
        &mut self,
        ui: &mut Ui,
        p: &Pal,
        painter: &egui::Painter,
        x0: f32,
        x1: f32,
        y: f32,
        item: &Item,
    ) -> f32 {
        let bg = painter.add(egui::Shape::Noop);
        let (ix0, ix1) = (x0 + 14.0, x1 - 14.0);
        let mut ry = y;
        let mut lines = Vec::new();
        // Where it goes.
        // i18n: Calm progress window, When done: label before the folder and name the file is saved as
        let l0 = crate::i18n::t("Save to");
        let path = crate::dialogs::display_path(&item.dest);
        let rh = 36.0;
        text_mid(
            painter,
            ix0,
            ry + rh / 2.0,
            &[(l0, 13.0, p.ink)],
            120.0,
            false,
        );
        let lw = text_width(painter, l0, 13.0) + 20.0;
        let g = line_galley(painter, &[(path.as_str(), 12.0, p.ink2)], ix1 - ix0 - lw);
        let gw = g.size().x;
        painter.galley(pos2(ix1 - gw, ry + rh / 2.0 - g.size().y / 2.0), g, p.ink2);
        ry += rh;
        lines.push(ry);
        // i18n: Calm progress window, When done: switch for the window that says the download is complete
        let l1 = crate::i18n::t("Show “Download complete”");
        // i18n: Calm progress window, When done: under the switch while it is on: the rows below apply only when it is off
        let note = crate::i18n::t("Turn it off to choose what happens below.");
        let rh = row(
            painter,
            p,
            ix0,
            ry,
            &Row {
                label: l1,
                note: self.show_complete.then_some(note),
                on: true,
            },
        );
        switch(
            ui,
            p,
            painter,
            pos2(ix1, ry + rh / 2.0),
            ("calm-complete", self.id),
            &mut self.show_complete,
            true,
            l1,
        );
        ry += rh;
        let on = !self.show_complete;
        if cfg!(windows) {
            lines.push(ry);
            let l = crate::i18n::t("Hang up modem when done");
            let rh = row(
                painter,
                p,
                ix0,
                ry,
                &Row {
                    label: l,
                    note: None,
                    on,
                },
            );
            switch(
                ui,
                p,
                painter,
                pos2(ix1, ry + rh / 2.0),
                ("calm-hang", self.id),
                &mut self.hang_up,
                on,
                l,
            );
            ry += rh;
        }
        lines.push(ry);
        // i18n: Calm progress window, When done: what the computer does once the download is done
        let l2 = crate::i18n::t("When it finishes, the computer");
        let rh = row(
            painter,
            p,
            ix0,
            ry,
            &Row {
                label: l2,
                note: None,
                on,
            },
        );
        // i18n: Calm progress window, When done: the computer does nothing once the download is done
        let stays = crate::i18n::t("Stays on");
        let mut opts: Vec<&str> = vec![stays];
        opts.extend(
            crate::queue::TurnOff::LABELS
                .iter()
                .map(|l| crate::i18n::t(l)),
        );
        let cur = if self.turn_off_on {
            self.turn_off + 1
        } else {
            0
        };
        if let Some(i) = select(
            ui,
            p,
            painter,
            pos2(ix1, ry + rh / 2.0),
            "calm-turn-off",
            self.id,
            &mut self.calm_view.menu,
            &opts,
            cur,
            on,
        ) {
            self.turn_off_on = i > 0;
            if i > 0 {
                self.turn_off = i - 1;
            }
        }
        ry += rh;
        lines.push(ry);
        // i18n: Calm progress window, When done: switch that quits the app once the download is done
        let l3 = crate::i18n::t("Quit MDM when it’s done");
        let rh = row(
            painter,
            p,
            ix0,
            ry,
            &Row {
                label: l3,
                note: None,
                on,
            },
        );
        switch(
            ui,
            p,
            painter,
            pos2(ix1, ry + rh / 2.0),
            ("calm-exit", self.id),
            &mut self.exit,
            on,
            l3,
        );
        ry += rh;
        lines.push(ry);
        let force_on = on && self.turn_off_on;
        // i18n: Calm progress window, When done: switch that makes other apps quit when the computer shuts down
        let l4 = crate::i18n::t("Force apps to quit");
        // i18n: Calm progress window, When done: under the switch: for shutting down while an app asks to save
        let n4 = crate::i18n::t("For shutting down while something asks to save.");
        let rh = row(
            painter,
            p,
            ix0,
            ry,
            &Row {
                label: l4,
                note: Some(n4),
                on: force_on,
            },
        );
        switch(
            ui,
            p,
            painter,
            pos2(ix1, ry + rh / 2.0),
            ("calm-force", self.id),
            &mut self.force,
            force_on,
            l4,
        );
        ry += rh;
        let card = Rect::from_min_max(pos2(x0, y), pos2(x1, ry));
        painter.set(bg, card_shape(p, card, 12));
        for l in lines {
            painter.line_segment([pos2(ix0, l), pos2(ix1, l)], Stroke::new(1.0, p.line));
        }
        card.bottom()
    }
}

/// A failure explained in a paragraph of its own (the site's page, an answer far smaller, a
/// failed merge): the Status card shows the reason in place of the sizes and times.
fn explained(item: &Item) -> bool {
    item.got_web_page() || item.got_other_answer() || item.merge_failed()
}

/// "Receiving data..." with a real ellipsis, as Calm writes it.
fn calm_ellipsis(s: &str) -> String {
    match s.strip_suffix("...") {
        Some(rest) => format!("{rest}…"),
        None => s.to_owned(),
    }
}

/// Bytes as Calm says them: "3.69 GB".
fn size_text(b: u64) -> String {
    let (n, u) = bytes(b);
    format!("{n} {u}")
}

/// The line under the file's name: "63% · 3 min left".
fn head_line(item: &Item, frac: Option<f64>, left: Option<f64>, status: &str) -> String {
    let mut parts = Vec::new();
    if let Some(f) = frac {
        parts.push(format!("{}%", (f * 100.0).floor() as u32));
    } else if item.downloaded > 0 {
        parts.push(size_text(item.downloaded));
    }
    parts.push(match (item.status, left) {
        (Status::Downloading, Some(s)) => time_left(s),
        // i18n: Calm progress window: a stopped download's line under its name
        (Status::Stopped, _) => crate::i18n::t("paused").to_owned(),
        _ => calm_ellipsis(status),
    });
    parts.join(" · ")
}

/// "3 min left".
fn time_left(secs: f64) -> String {
    // i18n: Calm progress window: how long the download still takes; {time} is "3 min", "40 s" or "1.2 h"
    crate::i18n::fmt(crate::i18n::t("{time} left"), &[("time", &eta(secs))])
}

/// The line under the percentage: "3 min left · done by 03:42", else the state.
fn sub_line(item: &Item, left: Option<f64>, status: &str) -> String {
    match (item.status, left) {
        (Status::Downloading, Some(s)) => {
            use chrono::Timelike;
            let at = crate::clock::now()
                + chrono::Duration::seconds(s.clamp(0.0, 86_400.0 * 30.0) as i64);
            let clock = crate::regional::clock_time(at.hour(), at.minute());
            format!(
                "{} · {}",
                time_left(s),
                // i18n: Calm progress window: when the download will be done; {time} is a clock time
                crate::i18n::fmt(crate::i18n::t("done by {time}"), &[("time", &clock)])
            )
        }
        _ => calm_ellipsis(status),
    }
}

/// The ring: a track and the accent arc from the top, clockwise, with the download glyph.
fn progress_ring(painter: &egui::Painter, p: &Pal, rc: Rect, f: f32) {
    let c = rc.center();
    let r = (rc.width() - 5.0) / 2.0;
    painter.circle_stroke(c, r, Stroke::new(5.0, p.line2));
    if f > 0.0 {
        let pts = arc_points(
            c,
            r,
            -std::f32::consts::FRAC_PI_2,
            std::f32::consts::TAU * f.min(1.0),
        );
        painter.add(egui::Shape::line(pts, Stroke::new(5.0, p.accent)));
    }
    let s = Stroke::new(1.6, p.accent_text);
    painter.line_segment([c + vec2(0.0, -4.0), c + vec2(0.0, 2.0)], s);
    painter.add(egui::Shape::line(
        vec![
            c + vec2(-2.4, -0.4),
            c + vec2(0.0, 2.0),
            c + vec2(2.4, -0.4),
        ],
        s,
    ));
    painter.line_segment([c + vec2(-4.0, 4.5), c + vec2(4.0, 4.5)], s);
}

/// The wave of this download's speed: a soft line and a fill that fades down.
fn speed_wave(painter: &egui::Painter, p: &Pal, r: Rect, wave: &[f32]) {
    let flat = [0.0f32, 0.0];
    let wave = if wave.len() >= 2 { wave } else { &flat[..] };
    let mx = wave.iter().cloned().fold(1.0, f32::max) * 1.25;
    let n = wave.len();
    let y_of = |v: f32| r.bottom() - 2.0 - v / mx * (r.height() - 6.0);
    let mut pts = Vec::with_capacity(n * 6);
    for k in 0..n - 1 {
        for j in 0..6 {
            let t = j as f32 / 6.0;
            let tt = (1.0 - (t * std::f32::consts::PI).cos()) / 2.0;
            let v = wave[k] * (1.0 - tt) + wave[k + 1] * tt;
            let x = r.left() + (k as f32 + t) / (n - 1) as f32 * r.width();
            pts.push(pos2(x, y_of(v)));
        }
    }
    pts.push(pos2(r.right(), y_of(wave[n - 1])));
    let mut m = egui::Mesh::default();
    for (k, pt) in pts.iter().enumerate() {
        m.colored_vertex(
            *pt,
            alpha(p.accent, 0.30 * (1.0 - (pt.y - r.top()) / r.height())),
        );
        m.colored_vertex(pos2(pt.x, r.bottom()), alpha(p.accent, 0.0));
        if k > 0 {
            let a = (k * 2) as u32;
            m.add_triangle(a - 2, a - 1, a);
            m.add_triangle(a - 1, a, a + 1);
        }
    }
    painter.add(m);
    painter.add(egui::Shape::line(pts, Stroke::new(1.75, p.accent)));
}

/// The segmented tabs; returns the one clicked.
fn segmented(
    ui: &Ui,
    p: &Pal,
    painter: &egui::Painter,
    at: Pos2,
    tabs: &[(Tab, &str)],
    cur: Tab,
    id: u64,
) -> Option<Tab> {
    let widths: Vec<f32> = tabs
        .iter()
        .map(|(_, l)| text_width(painter, l, 12.5) + 22.0)
        .collect();
    let total = widths.iter().sum::<f32>() + 2.0 * (tabs.len() as f32 - 1.0) + 4.0;
    let outer = Rect::from_min_size(at, vec2(total, 30.0));
    painter.rect_filled(outer, CornerRadius::same(8), p.line);
    let mut x = at.x + 2.0;
    let mut chosen = None;
    for ((t, l), w) in tabs.iter().zip(widths) {
        let r = Rect::from_min_size(pos2(x, at.y + 2.0), vec2(w, 26.0));
        let resp = ui.interact(r, Id::unique(("calm-ptab", id, *l)), Sense::click());
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, true, *t == cur, *l)
        });
        let on = *t == cur;
        if on {
            painter.rect_filled(
                r.translate(vec2(0.0, 1.0)),
                CornerRadius::same(6),
                alpha(Color32::BLACK, 0.12),
            );
            painter.rect_filled(r, CornerRadius::same(6), p.bg);
        }
        painter.text(
            r.center(),
            Align2::CENTER_CENTER,
            l,
            font(12.5),
            if on || resp.hovered() { p.ink } else { p.ink2 },
        );
        if resp.clicked() {
            chosen = Some(*t);
        }
        x += w + 2.0;
    }
    chosen
}

/// A card's background: a soft fill and a hairline.
fn card_shape(p: &Pal, r: Rect, radius: u8) -> egui::Shape {
    egui::Shape::Rect(egui::epaint::RectShape::new(
        r,
        CornerRadius::same(radius),
        p.line,
        Stroke::new(1.0, p.line),
        StrokeKind::Inside,
    ))
}

/// A card row's label and its note; returns the row's height.
fn row(painter: &egui::Painter, p: &Pal, x: f32, y: f32, r: &Row) -> f32 {
    let ink = if r.on { p.ink } else { p.ink3 };
    match r.note {
        Some(note) => {
            let h = 46.0;
            text_mid(painter, x, y + 15.0, &[(r.label, 13.0, ink)], 300.0, false);
            text_mid(painter, x, y + 32.0, &[(note, 11.5, p.ink3)], 330.0, false);
            h
        }
        None => {
            let h = 38.0;
            text_mid(
                painter,
                x,
                y + h / 2.0,
                &[(r.label, 13.0, ink)],
                300.0,
                false,
            );
            h
        }
    }
}

/// An on/off switch, its right edge and middle at `right_mid`; returns whether it was flipped.
#[allow(clippy::too_many_arguments)]
fn switch(
    ui: &Ui,
    p: &Pal,
    painter: &egui::Painter,
    right_mid: Pos2,
    id: (&str, u64),
    on: &mut bool,
    enabled: bool,
    label: &str,
) -> bool {
    let r = Rect::from_min_size(
        pos2(right_mid.x - 32.0, right_mid.y - 9.5),
        vec2(32.0, 19.0),
    );
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(r.expand(4.0), Id::unique(id), sense);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, *on, label));
    let clicked = enabled && resp.clicked();
    if clicked {
        *on = !*on;
    }
    let t = ui.ctx().animate_bool(Id::unique((id.0, id.1, "knob")), *on);
    let track = p.line2.lerp_to_gamma(p.accent, t);
    let fade = if enabled { 1.0 } else { 0.45 };
    painter.rect_filled(r, CornerRadius::same(10), track.gamma_multiply(fade));
    let kc = pos2(r.left() + 9.5 + 13.0 * t, r.center().y);
    painter.circle_filled(kc + vec2(0.0, 1.0), 7.5, alpha(Color32::BLACK, 0.2 * fade));
    // A greyed switch's knob is dimmed into the card, not seen through.
    painter.circle_filled(kc, 7.5, Color32::WHITE.lerp_to_gamma(p.bg, 1.0 - fade));
    clicked
}

/// A select, its right edge and middle at `right_mid`, its list under it while open; returns
/// the option picked.
#[allow(clippy::too_many_arguments)]
fn select(
    ui: &Ui,
    p: &Pal,
    painter: &egui::Painter,
    right_mid: Pos2,
    key: &'static str,
    id: u64,
    menu: &mut Option<&'static str>,
    opts: &[&str],
    cur: usize,
    enabled: bool,
) -> Option<usize> {
    let widest = opts
        .iter()
        .map(|o| text_width(painter, o, 12.5))
        .fold(0.0, f32::max);
    let w = widest + 18.0 + 22.0;
    let r = Rect::from_min_size(pos2(right_mid.x - w, right_mid.y - 14.0), vec2(w, 28.0));
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(r, Id::unique((key, id)), sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, enabled, opts[cur]));
    let open = *menu == Some(key);
    painter.rect_filled(r, CornerRadius::same(7), p.bg);
    painter.rect_stroke(
        r,
        CornerRadius::same(7),
        Stroke::new(1.0, if open { p.accent } else { p.line2 }),
        StrokeKind::Inside,
    );
    let ink = if enabled { p.ink } else { p.ink3 };
    text_mid(
        painter,
        r.left() + 9.0,
        r.center().y,
        &[(opts[cur], 12.5, ink)],
        widest + 4.0,
        false,
    );
    paint_icon(
        ui,
        painter,
        "chev",
        IC_DOWN,
        if enabled { p.ink2 } else { p.ink3 },
        Rect::from_center_size(pos2(r.right() - 13.0, r.center().y), vec2(12.0, 12.0)),
        2.0,
    );
    if resp.clicked() {
        *menu = if open { None } else { Some(key) };
    }
    if !open || !enabled {
        if open {
            *menu = None;
        }
        return None;
    }
    let mut picked = None;
    let mw = w.max(140.0);
    let list = egui::Area::new(Id::unique((key, id, "list")))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(r.right() - mw, r.bottom() + 4.0))
        .show(ui.ctx(), |ui| {
            let h = opts.len() as f32 * 28.0 + 10.0;
            let (rect, _) = ui.allocate_exact_size(vec2(mw, h), Sense::hover());
            let lp = ui.painter();
            lp.rect_filled(
                rect.translate(vec2(0.0, 4.0)),
                CornerRadius::same(12),
                alpha(Color32::BLACK, if p.dark { 0.45 } else { 0.14 }),
            );
            lp.rect_filled(rect, CornerRadius::same(12), p.bg);
            lp.rect_stroke(
                rect,
                CornerRadius::same(12),
                Stroke::new(1.0, p.line2),
                StrokeKind::Inside,
            );
            for (k, o) in opts.iter().enumerate() {
                let or = Rect::from_min_size(
                    pos2(rect.left() + 5.0, rect.top() + 5.0 + k as f32 * 28.0),
                    vec2(mw - 10.0, 28.0),
                );
                let oresp = ui.interact(or, Id::unique((key, id, k)), Sense::click());
                oresp.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, k == cur, *o)
                });
                let hot = oresp.hovered();
                if hot {
                    lp.rect_filled(or, CornerRadius::same(7), p.accent);
                }
                text_mid(
                    lp,
                    or.left() + 10.0,
                    or.center().y,
                    &[(o, 13.0, if hot { Color32::WHITE } else { p.ink })],
                    mw - 30.0,
                    k == cur,
                );
                if oresp.clicked() {
                    picked = Some(k);
                }
            }
        });
    let away = ui.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|at| !list.response.rect.contains(at) && !r.contains(at))
    });
    if picked.is_some() || away || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        *menu = None;
    }
    picked
}

/// A text box: a rounded field around egui's editor.
#[allow(clippy::too_many_arguments)]
fn text_field(
    ui: &mut Ui,
    p: &Pal,
    painter: &egui::Painter,
    r: Rect,
    id: (&str, u64),
    text: &mut String,
    hint: &str,
    enabled: bool,
    error: bool,
    align: egui::Align,
) -> egui::Response {
    let eid = Id::unique(id);
    let focused = ui.memory(|m| m.has_focus(eid));
    painter.rect_filled(r, CornerRadius::same(7), p.bg);
    let edge = if error {
        p.bad
    } else if focused {
        p.accent
    } else {
        p.line2
    };
    painter.rect_stroke(
        r,
        CornerRadius::same(7),
        Stroke::new(1.0, edge),
        StrokeKind::Inside,
    );
    let inner = r.shrink2(vec2(10.0, 0.0));
    if text.is_empty() && !focused && !hint.is_empty() {
        text_mid(
            painter,
            inner.left(),
            inner.center().y,
            &[(hint, 12.5, p.ink3)],
            inner.width(),
            false,
        );
    }
    let te = egui::TextEdit::singleline(text)
        .id(eid)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(font(12.5))
        .text_color(if enabled { p.ink } else { p.ink3 })
        .align(egui::Align2([align, egui::Align::Center]))
        .return_key(None)
        .interactive(enabled)
        .desired_width(inner.width());
    ui.put(inner, te)
}

fn button_width(painter: &egui::Painter, label: &str, icon: bool) -> f32 {
    (text_width(painter, label, 12.0) + 26.0 + if icon { 20.0 } else { 0.0 }).ceil()
}

/// A footer button: a hairline frame (none for a ghost), an optional icon and its label.
#[allow(clippy::too_many_arguments)]
fn button(
    ui: &Ui,
    p: &Pal,
    painter: &egui::Painter,
    r: Rect,
    id: (&str, u64),
    label: &str,
    icon: Option<&str>,
    ghost: bool,
    enabled: bool,
    danger: bool,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(r, Id::unique(id), sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let hot = enabled && resp.hovered();
    if hot {
        painter.rect_filled(r, CornerRadius::same(8), p.line);
    }
    if !ghost {
        painter.rect_stroke(
            r,
            CornerRadius::same(8),
            Stroke::new(1.0, p.line2),
            StrokeKind::Inside,
        );
    }
    let ink = if !enabled {
        p.ink3
    } else if danger && hot {
        p.bad
    } else if ghost && !hot {
        p.ink2
    } else {
        p.ink
    };
    let tw = text_width(painter, label, 12.0);
    let total = tw + if icon.is_some() { 20.0 } else { 0.0 };
    let mut x = r.center().x - total / 2.0;
    if let Some(ic) = icon {
        paint_icon(
            ui,
            painter,
            if ic == IC_PAUSE { "p-pause" } else { "p-play" },
            ic,
            ink,
            Rect::from_center_size(pos2(x + 6.5, r.center().y), vec2(13.0, 13.0)),
            2.0,
        );
        x += 20.0;
    }
    text_mid(
        painter,
        x,
        r.center().y,
        &[(label, 12.0, ink)],
        tw + 2.0,
        false,
    );
    resp
}

/// A small icon button with an instant tip (the header's, the copy button).
fn icon_button(
    ui: &Ui,
    p: &Pal,
    painter: &egui::Painter,
    r: Rect,
    id: (&str, u64),
    icon: &str,
    label: &str,
) -> egui::Response {
    let resp = ui.interact(r, Id::unique(id), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let hot = resp.hovered();
    if hot {
        painter.rect_filled(r, CornerRadius::same(7), p.line);
        tip(ui, p, r, label);
    }
    paint_icon(
        ui,
        painter,
        id.0,
        icon,
        if hot { p.ink } else { p.ink3 },
        Rect::from_center_size(r.center(), vec2(r.width() * 0.58, r.width() * 0.58)),
        2.0,
    );
    resp
}

/// The connections: their label, the map (one segment each, filled as far as it has come) and
/// the table. Returns its bottom.
#[allow(clippy::too_many_arguments)]
fn connections(
    ui: &Ui,
    p: &Pal,
    painter: &egui::Painter,
    x0: f32,
    x1: f32,
    y: f32,
    item: &Item,
    snap: Option<&Snapshot>,
    segs: &[(u64, f64)],
    id: u64,
) -> f32 {
    let mut y = y + 12.0;
    // i18n: Calm progress window: heading above the connections' map and table
    let heading = crate::i18n::t("Connections").to_uppercase();
    text_mid(
        painter,
        x0 + 2.0,
        y + 8.0,
        &[(heading.as_str(), 11.0, p.ink3)],
        300.0,
        true,
    );
    y += 16.0 + 5.0;
    // The map: the segments in the file's order, each filled as far as it has come.
    let mut parts: Vec<(u64, f64)> = segs.to_vec();
    parts.sort_by_key(|s| s.0);
    let total = item.size.filter(|t| *t > 0);
    let fills: Vec<f32> = match total {
        Some(t) if !parts.is_empty() => (0..parts.len())
            .map(|k| {
                let (start, done) = parts[k];
                let end = parts.get(k + 1).map_or(t, |n| n.0).max(start + 1);
                (done / (end - start) as f64).clamp(0.0, 1.0) as f32
            })
            .collect(),
        _ => vec![if item.status == Status::Complete {
            1.0
        } else {
            0.0
        }],
    };
    let n = fills.len().min(64);
    let gap = 3.0;
    let sw = ((x1 - x0 - gap * (n as f32 - 1.0)) / n as f32).max(2.0);
    for (k, f) in fills.iter().take(n).enumerate() {
        let r = Rect::from_min_size(pos2(x0 + k as f32 * (sw + gap), y), vec2(sw, 8.0));
        painter.rect_filled(r, CornerRadius::same(3), p.line);
        if *f > 0.0 {
            let fr = Rect::from_min_size(r.min, vec2((sw * f).max(3.0), 8.0));
            painter.rect_filled(fr, CornerRadius::same(3), alpha(p.accent, 0.85));
        }
    }
    y += 8.0 + 8.0;
    // The table: N., Downloaded, Speed, Info.
    let mut conns: Vec<_> = snap
        .map(|s| s.connections.iter().collect())
        .unwrap_or_default();
    conns.sort_by_key(|c| c.id);
    let head_h = 25.0;
    let body_h = ROW_H * ROWS as f32;
    let table = Rect::from_min_max(pos2(x0, y), pos2(x1, y + head_h + body_h));
    let head = Rect::from_min_max(table.min, pos2(x1, y + head_h));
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
    painter.rect_stroke(
        table,
        CornerRadius::same(10),
        Stroke::new(1.0, p.line),
        StrokeKind::Inside,
    );
    let inner = table.width() - 20.0 - 36.0;
    let unit = inner / 3.4;
    let cols = [
        x0 + 10.0,
        x0 + 10.0 + 34.0 + 12.0,
        x0 + 10.0 + 34.0 + 12.0 + unit + 12.0,
        x0 + 10.0 + 34.0 + 12.0 + 2.0 * (unit + 12.0),
    ];
    let widths = [34.0, unit, unit, x1 - 10.0 - cols[3]];
    let titles = [
        crate::i18n::t("N."),
        crate::i18n::t("Downloaded"),
        crate::i18n::t("Speed"),
        crate::i18n::t("Info"),
    ];
    for k in 0..4 {
        text_mid(
            painter,
            cols[k],
            head.center().y,
            &[(titles[k], 11.5, p.ink3)],
            widths[k],
            false,
        );
    }
    let body = Rect::from_min_max(pos2(x0, head.bottom()), table.max);
    let key = Id::unique(("calm-conn-scroll", id));
    let first = super::first_row(ui, key, body, conns.len(), ROWS);
    let clip = painter.with_clip_rect(body.shrink(1.0));
    for (k, c) in conns.iter().skip(first).take(ROWS).enumerate() {
        let top = body.top() + k as f32 * ROW_H;
        if k > 0 {
            clip.line_segment(
                [pos2(x0 + 1.0, top), pos2(x1 - 1.0, top)],
                Stroke::new(1.0, p.line),
            );
        }
        let cy = top + ROW_H / 2.0;
        let speed = if c.speed > 0 {
            format!("{} MB/s", mb(c.speed as f64))
        } else {
            "—".to_owned()
        };
        let info = match &c.status {
            ConnStatus::Connecting => calm_ellipsis(crate::i18n::t("Connecting...")),
            ConnStatus::Receiving => calm_ellipsis(crate::i18n::t("Receiving data...")),
            ConnStatus::Retrying(e) => crate::i18n::fmt(
                crate::i18n::t("Retrying: {error}"),
                &[("error", &crate::errors::describe(e))],
            ),
            // i18n: Calm progress window: a connection that has received all of its part
            ConnStatus::Finished => crate::i18n::t("Finished its part").to_owned(),
            ConnStatus::Failed(e) => crate::i18n::fmt(
                crate::i18n::t("Error: {error}"),
                &[("error", &crate::errors::describe(e))],
            ),
            ConnStatus::Retired { host, cap } => crate::i18n::fmt(
                &crate::i18n::tn(
                    u64::from(*cap),
                    "{host} allows {n} connection",
                    "{host} allows {n} connections",
                ),
                &[("host", &crate::i18n::ltr(host))],
            ),
        };
        let vals = [(c.id + 1).to_string(), size_text(c.downloaded), speed, info];
        for k in 0..4 {
            text_mid(
                &clip,
                cols[k],
                cy,
                &[(vals[k].as_str(), 12.0, p.ink)],
                widths[k],
                false,
            );
        }
    }
    // A thin bar while there are more rows than fit.
    if conns.len() > ROWS {
        let track = body.shrink2(vec2(0.0, 4.0));
        let h = (track.height() * ROWS as f32 / conns.len() as f32).max(14.0);
        let last = conns.len() - ROWS;
        let t = first as f32 / last as f32;
        let bar = Rect::from_min_size(
            pos2(x1 - 6.0, track.top() + (track.height() - h) * t),
            vec2(3.0, h),
        );
        painter.rect_filled(bar, CornerRadius::same(2), p.line2);
    }
    table.bottom()
}
