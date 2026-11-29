//! The Scheduler in the Calm design (View → Interface → Calm): the queues as a navigation
//! column, Download limits after them; on the right the queue's start and stop times as a big
//! clock, then cards of rows for the days, waking, what happens when the queue is done and the
//! retries, or the queue's files in order. The same draft as the classic window (`Scheduler`),
//! the same actions; only the drawing is its own.

use chrono::{Datelike, NaiveDate};
use egui::{
    Align, Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

use super::*;
use crate::app::calm::{Pal, alpha, bold, font, line_galley, paint_file_icon, paint_icon, pal};
use crate::options::calm::{
    CHEVRON, Rows, bare, button, button_w, card_look, empty, input, lerp_color, number, seg, seg_w,
    select_open, switch,
};

/// The window's client size.
const SIZE: [f32; 2] = [860.0, 610.0];
const NAV_W: f32 = 200.0;
const HEAD_H: f32 = 78.0;
const FOOT_H: f32 = 54.0;
/// The big clock's block: the chevrons above, the time, the chevrons under.
const CLOCK_H: f32 = 84.0;

const IC_QUEUE: &str = r#"<path d="M4 6.5h16M4 12h16M4 17.5h10"/>"#;
const IC_SYNC: &str = r#"<path d="M20 11a8 8 0 0 0-14.6-4.4L4 8"/><path d="M4 4v4h4"/><path d="M4 13a8 8 0 0 0 14.6 4.4L20 16"/><path d="M20 20v-4h-4"/>"#;
const IC_LIMIT: &str = r#"<path d="M4.5 16.5a8 8 0 1 1 15 0"/><path d="m12 13 3.5-4"/><circle cx="12" cy="13.5" r="1.2" fill="currentColor"/>"#;
const IC_UP: &str = r#"<path d="m7 14 5-5 5 5"/>"#;
const IC_LEFT: &str = r#"<path d="m14 7-5 5 5 5"/>"#;
const IC_RIGHT: &str = r#"<path d="m10 7 5 5-5 5"/>"#;

/// The week's buttons, Monday first, as indexes into the schedule's days (Sunday first).
const WEEK: [usize; 7] = [1, 2, 3, 4, 5, 6, 0];

/// What only the Calm layout keeps between frames.
#[derive(Default)]
pub(super) struct View {
    /// The clock field being edited: (0 start / 1 stop, 0 hours / 1 minutes / 2 seconds / 3
    /// AM-PM), with the digits typed into it so far.
    at: Option<(u8, u8)>,
    typed: String,
    /// The calendar under the date, open: the month it shows.
    cal: Option<NaiveDate>,
}

/// A label without its access key ("&Start now" → "Start now"), translated.
fn plain(s: &str) -> String {
    crate::chrome::plain(crate::i18n::t(s)).0
}

impl Scheduler {
    /// The Calm window: `Closed` on Close, the close box or Escape.
    pub(super) fn calm_window(
        &mut self,
        ctx: &egui::Context,
        items: &[Item],
        running: &[String],
        wake_error: Option<&str>,
        actions: &mut Vec<Action>,
        modal: bool,
    ) -> Outcome<()> {
        let p = pal();
        window(ctx, "scheduler", "Scheduler", SIZE, false, p.bg, |ui, o| {
            self.calm_frame(ui, o, items, running, wake_error, actions, modal)
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn calm_frame(
        &mut self,
        ui: &mut Ui,
        o: Pos2,
        items: &[Item],
        running: &[String],
        wake_error: Option<&str>,
        actions: &mut Vec<Action>,
        modal: bool,
    ) -> Outcome<()> {
        let p = pal();
        // macOS: the title bar merged into the window, its buttons over the navigation column.
        #[cfg(target_os = "macos")]
        let merged = crate::unix::macos_unified_titlebar_of(
            &crate::i18n::os_text(crate::i18n::t("Scheduler")),
            true,
        );
        #[cfg(not(target_os = "macos"))]
        let merged = false;
        let full = if merged {
            ui.ctx().content_rect()
        } else {
            Rect::from_min_size(o, vec2(SIZE[0], SIZE[1]))
        };
        let painter = ui.painter().clone();
        // A click anywhere but on the clock leaves its field (checked after everything).
        let clicked_somewhere = ui.input(|i| i.pointer.any_click());
        let mut clock_hit = false;

        // ---- the navigation: the queues, then Download limits ------------------------------
        let nav = Rect::from_min_max(full.min, pos2(full.left() + NAV_W, full.bottom()));
        painter.rect_filled(nav, 0.0, p.side);
        painter.vline(nav.right(), nav.y_range(), Stroke::new(1.0, p.line));
        if merged {
            crate::app::calm::drag_window(
                ui,
                Rect::from_min_max(
                    nav.min + vec2(80.0, 0.0),
                    pos2(full.right(), full.top() + 30.0),
                ),
                "calm-sched-drag",
            );
        }
        let top = full.top() + if merged { 50.0 } else { 16.0 };
        crate::app::calm::tracked(
            &painter,
            nav.left() + 20.0,
            top + 6.0,
            &crate::i18n::t("Queues").to_uppercase(),
            bold(10.5),
            p.ink3,
            0.08,
        );
        let list = Rect::from_min_max(
            pos2(nav.left(), top + 18.0),
            pos2(nav.right() - 1.0, nav.bottom() - 52.0),
        );
        let mut picked = None;
        {
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(list)
                    .layout(egui::Layout::top_down(Align::Min)),
            );
            child.set_clip_rect(list);
            child.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
            egui::ScrollArea::vertical()
                .id_salt("calm-sched-nav")
                .auto_shrink([false, false])
                .show(&mut child, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                    let n = self.queues.len();
                    for k in 0..=n {
                        if k == n {
                            ui.add_space(12.0);
                        }
                        let (rc, _) =
                            ui.allocate_exact_size(vec2(list.width(), 30.0), Sense::hover());
                        let rc = rc.shrink2(vec2(10.0, 0.0));
                        let (name, glyph, live) = match self.queues.get(k) {
                            Some(q) => (
                                crate::i18n::t(&q.name).to_owned(),
                                if q.sync {
                                    ("sync", IC_SYNC, crate::app::calm::hex(0x14b8a6))
                                } else {
                                    ("queue", IC_QUEUE, crate::app::calm::hex(0x3b82f6))
                                },
                                running.contains(&q.name),
                            ),
                            None => (
                                crate::i18n::t(LIMITS_LABEL).to_owned(),
                                ("limit", IC_LIMIT, crate::app::calm::hex(0xf59e0b)),
                                false,
                            ),
                        };
                        if nav_item(ui, &p, rc, k, &name, glyph, self.selected == k, live) {
                            picked = Some(k);
                        }
                    }
                });
        }
        if let Some(k) = picked
            && k != self.selected
        {
            self.selected = k;
            self.files_rows = Default::default();
            self.files_marked.clear();
            self.files_anchor = None;
            self.calm_view = View::default();
        }
        // New queue and Delete under the list.
        let deletable = self.selected >= 2 && self.selected < self.queues.len();
        let new_t = plain("&New queue");
        // i18n: verb: delete the queue
        let del_t = plain("&Delete");
        let by = nav.bottom() - 40.0;
        let new_w = button_w(ui, &new_t);
        let new_rc = Rect::from_min_size(pos2(nav.left() + 14.0, by), vec2(new_w, 28.0));
        let del_rc = Rect::from_min_size(
            pos2(new_rc.right() + 6.0, by),
            vec2(
                button_w(ui, &del_t).min(nav.right() - 14.0 - new_rc.right() - 6.0),
                28.0,
            ),
        );
        let new_queue = button(ui, &p, new_rc, &new_t, true, false, "calm-sched-new").clicked();
        let delete = button(
            ui,
            &p,
            del_rc,
            &del_t,
            deletable,
            false,
            "calm-sched-delete",
        )
        .clicked();

        // ---- the header: the queue's name and kind, its pages -------------------------------
        let on_queue = self.selected < self.queues.len();
        let is_running = on_queue && running.contains(&self.queues[self.selected].name);
        let head = Rect::from_min_max(
            pos2(nav.right() + 1.0, full.top()),
            pos2(full.right(), full.top() + HEAD_H),
        );
        let hx = head.left() + 28.0;
        let title_cy = head.top() + if merged { 30.0 } else { 28.0 };
        let (title, sub) = if on_queue {
            let q = &self.queues[self.selected];
            let kind = if q.sync {
                crate::i18n::t("Periodic synchronization")
            } else {
                crate::i18n::t("One-time downloading")
            };
            (crate::i18n::t(&q.name).to_owned(), kind.to_owned())
        } else {
            (
                crate::i18n::t(LIMITS_LABEL).to_owned(),
                // i18n: Calm Scheduler: the line under the Download limits page's name
                crate::i18n::t("Stop downloading once a set amount came in a set time.").to_owned(),
            )
        };
        let tabs: [String; 2] = [
            crate::i18n::t("Schedule").to_owned(),
            crate::i18n::t("Files in the queue").to_owned(),
        ];
        let tab_refs: Vec<&str> = tabs.iter().map(String::as_str).collect();
        let tabs_w = seg_w(ui, &tab_refs);
        let title_room = head.right() - 28.0 - if on_queue { tabs_w + 16.0 } else { 0.0 } - hx;
        let g = line_galley(&painter, &[(title.as_str(), 20.0, p.ink)], title_room);
        let g = {
            // Calm's titles are semibold.
            let mut job = (*g.job).clone();
            for s in &mut job.sections {
                s.format.font_id = bold(20.0);
            }
            painter.layout_job(job)
        };
        painter.galley(pos2(hx, title_cy - g.size().y / 2.0), g, p.ink);
        let sub_y = title_cy + 22.0;
        let w = crate::app::calm::text_mid(
            &painter,
            hx,
            sub_y,
            &[(sub.as_str(), 12.5, p.ink3)],
            title_room,
            false,
        );
        if is_running {
            let dot = pos2(hx + w + 12.0, sub_y);
            painter.circle_filled(dot, 3.5, p.ok);
            crate::app::calm::text_mid(
                &painter,
                dot.x + 8.0,
                sub_y,
                // i18n: Calm Scheduler: after the queue's kind, while the queue runs
                &[(crate::i18n::t("Running"), 12.5, p.ok)],
                200.0,
                false,
            );
        }
        if on_queue {
            let rc = Rect::from_min_size(
                pos2(head.right() - 28.0 - tabs_w, title_cy - 13.5),
                vec2(tabs_w, 27.0),
            );
            let at = if self.tab == Tab::Schedule { 0 } else { 1 };
            if let Some(t) = seg(ui, &p, rc, &tab_refs, at, true, "calm-sched-tabs") {
                self.tab = if t == 0 { Tab::Schedule } else { Tab::Files };
                self.calm_view.cal = None;
            }
        }
        painter.hline(
            head.left()..=head.right(),
            head.bottom() - 0.5,
            Stroke::new(1.0, p.line),
        );

        // ---- the page ------------------------------------------------------------------------
        let body = Rect::from_min_max(
            pos2(head.left(), head.bottom()),
            pos2(full.right(), full.bottom() - FOOT_H),
        );
        let mut start_row = false;
        let mut stop_row = false;
        if on_queue && self.tab == Tab::Files {
            self.calm_files(ui, &p, body, items);
        } else {
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(body)
                    .layout(egui::Layout::top_down(Align::Min)),
            );
            child.set_clip_rect(body);
            child.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
            child.style_mut().spacing.scroll.bar_width = 6.0;
            let salt = (self.selected, on_queue);
            egui::ScrollArea::vertical()
                .id_salt(("calm-sched-scroll", salt))
                .auto_shrink([false, false])
                .show(&mut child, |ui| {
                    let left = ui.max_rect().left() + 28.0;
                    let width = (ui.available_width() - 56.0).min(640.0);
                    let top = ui.cursor().top();
                    let key = format!("sched-{}", self.selected);
                    let mut r = Rows::new(ui, p, left, width, top + 6.0, &key);
                    if on_queue {
                        let (s, t) = self.calm_schedule(
                            &mut r,
                            items,
                            is_running,
                            wake_error,
                            &mut clock_hit,
                        );
                        start_row = s;
                        stop_row = t;
                    } else {
                        self.calm_limits(&mut r);
                    }
                    r.end_page();
                    let end = r.y + 28.0;
                    let w = r.ui.available_width();
                    r.ui.advance_cursor_after_rect(Rect::from_min_size(
                        pos2(left - 28.0, top),
                        vec2(w, end - top),
                    ));
                });
        }

        // ---- the foot: Help; Start now, Stop; Apply, Close ----------------------------------
        painter.hline(
            nav.right()..=full.right(),
            full.bottom() - FOOT_H + 0.5,
            Stroke::new(1.0, p.line),
        );
        let fy = full.bottom() - FOOT_H / 2.0 - 14.0;
        let close_t = plain("&Close");
        let apply_t = plain("&Apply");
        let start_t = plain("&Start now");
        let stop_t = plain("S&top");
        let dirty = {
            let (q, l) = self.state();
            (&q, &l) != (&self.applied.0, &self.applied.1)
        };
        let mut x = full.right() - 20.0;
        let mut place = |w: f32, gap: f32| {
            let rc = Rect::from_min_size(pos2(x - w, fy), vec2(w, 28.0));
            x -= w + gap;
            rc
        };
        let close_rc = place(button_w(ui, &close_t).max(76.0), 8.0);
        let apply_rc = place(button_w(ui, &apply_t).max(76.0), 20.0);
        let stop_rc = place(button_w(ui, &stop_t).max(64.0), 8.0);
        let start_rc = place(button_w(ui, &start_t).max(76.0), 8.0);
        let close = button(ui, &p, close_rc, &close_t, true, true, "calm-sched-close").clicked();
        let apply = button(ui, &p, apply_rc, &apply_t, dirty, false, "calm-sched-apply").clicked();
        let stop = button(
            ui,
            &p,
            stop_rc,
            &stop_t,
            is_running,
            false,
            "calm-sched-stop",
        )
        .clicked()
            || stop_row;
        let start = button(
            ui,
            &p,
            start_rc,
            &start_t,
            on_queue && !is_running,
            false,
            "calm-sched-start",
        )
        .clicked()
            || start_row;
        // i18n: noun: button that opens the help
        let help_t = crate::i18n::t("Help");
        let help_rc = Rect::from_min_size(
            pos2(nav.right() + 20.0, fy),
            vec2(button_w(ui, help_t).max(64.0), 28.0),
        );
        if button(ui, &p, help_rc, help_t, true, false, "calm-sched-help").clicked() {
            crate::help::open_page("queues-and-scheduler.md#the-scheduler-window");
        }

        if clicked_somewhere && !clock_hit {
            self.calm_view.at = None;
            self.calm_view.typed.clear();
        }
        if modal {
            return Outcome::Open;
        }
        if new_queue {
            self.new_queue();
        }
        if delete && deletable {
            let name = crate::i18n::t(&self.queues[self.selected].name).to_owned();
            let text = crate::i18n::fmt(
                crate::i18n::t("Delete the queue \"{queue}\"? Its downloads stay in the list."),
                &[("queue", &crate::i18n::isolate(&name))],
            );
            self.deleting = Some((
                self.selected,
                crate::dialogs::Confirm::new(crate::i18n::mark("Delete queue"), text),
            ));
        }
        if apply {
            self.apply(actions);
        }
        if start && on_queue && !is_running {
            self.apply(actions);
            actions.push(Action::Start(self.queues[self.selected].name.clone()));
        }
        if stop && on_queue && is_running {
            actions.push(Action::Stop(self.queues[self.selected].name.clone()));
        }
        // Escape first leaves the clock's field or the calendar, then closes the window.
        if (self.calm_view.at.is_some() || self.calm_view.cal.is_some())
            && winui::take_key(ui, egui::Key::Escape)
        {
            self.calm_view.at = None;
            self.calm_view.cal = None;
        }
        if select_open(ui) {
            return Outcome::Open;
        }
        if close || winui::escape_pressed(ui) {
            Outcome::Closed
        } else {
            Outcome::Open
        }
    }

    /// A queue's Schedule page; (Start now, Stop) pressed on its Up next row.
    fn calm_schedule(
        &mut self,
        r: &mut Rows,
        items: &[Item],
        is_running: bool,
        wake_error: Option<&str>,
        clock_hit: &mut bool,
    ) -> (bool, bool) {
        let p = r.p;
        let k = self.selected;
        let view = &mut self.calm_view;
        let f = &mut self.forms[k];

        // The clock: Start → Stop, each with its switch.
        r.y += 18.0;
        let painter = r.ui.painter().clone();
        let mut x = r.x + 2.0;
        for which in 0..2u8 {
            let (label, on, value) = if which == 0 {
                // i18n: Calm Scheduler: over the big start time (the queue starts then)
                (crate::i18n::t("Start"), &mut f.start_at_on, &mut f.start_at)
            } else {
                // i18n: Calm Scheduler: over the big stop time (the queue stops then)
                (crate::i18n::t("Stop"), &mut f.stop_at_on, &mut f.stop_at)
            };
            let lw = crate::app::calm::tracked(
                &painter,
                x,
                r.y + 8.0,
                &label.to_uppercase(),
                bold(10.5),
                p.ink3,
                0.08,
            );
            switch(
                r.ui,
                &p,
                Rect::from_min_size(pos2(x + lw + 10.0, r.y - 1.5), vec2(32.0, 19.0)),
                on,
                true,
                Id::unique(("calm-sched-clock-on", k, which)),
            );
            let w = clock_time(r.ui, &p, view, x, r.y + 22.0, value, *on, which, clock_hit);
            x += w.max(lw + 52.0);
            if which == 0 {
                painter.text(
                    pos2(x + 26.0, r.y + 22.0 + CLOCK_H / 2.0),
                    Align2::CENTER_CENTER,
                    "→",
                    font(28.0),
                    p.ink3,
                );
                x += 52.0;
            }
        }
        r.y += 22.0 + CLOCK_H;
        let f = &mut self.forms[k];
        let on = f.start_at_on;

        // When: once on a date, or on days of the week.
        // i18n: Calm Scheduler: a group of rows: when the queue starts
        r.group(crate::i18n::t("When"));
        let once_t = crate::i18n::t("Once").to_owned();
        let daily_t = crate::i18n::t("Daily").to_owned();
        if let Some(i) = r.seg(
            // i18n: Calm Scheduler: row label: whether the queue starts once (on a date) or every week on the days picked
            crate::i18n::t("Repeat"),
            "",
            &[once_t.as_str(), daily_t.as_str()],
            if f.once { 0 } else { 1 },
            on,
        ) {
            f.once = i == 0;
            view.cal = None;
        }
        let today = crate::clock::now().date_naive();
        if f.once {
            let past = on && f.date < today;
            let desc = if past {
                crate::i18n::t("This date has passed: the queue will not start")
            } else {
                ""
            };
            let date = &mut f.date;
            r.item(
                // i18n: Calm Scheduler: row label: the day a once-only queue starts
                crate::i18n::t("Date"),
                desc,
                Some(p.bad),
                on,
                220.0,
                28.0,
                |ui, rc| date_button(ui, &p, rc, date, on, view),
            );
        } else {
            let days = &mut f.days;
            r.block(
                // i18n: Calm Scheduler: over the days of the week a daily queue starts on
                crate::i18n::t("Every"),
                "",
                34.0,
                |ui, rc| week(ui, &p, rc, days, on, k),
            );
            if on && !f.days.iter().any(|d| *d) {
                r.note(
                    crate::i18n::t("No day is ticked: the queue will not start"),
                    p.bad,
                );
            }
        }
        self.calm_wake(r, wake_error);
        let f = &mut self.forms[k];
        r.switch(
            crate::i18n::t("Start download on Mister Download Manager startup"),
            "",
            &mut f.start_on_startup,
            true,
        );

        // When the queue is done.
        // i18n: Calm Scheduler: a group of rows: what happens once the queue has finished
        r.group(crate::i18n::t("When the queue is done"));
        let mut choices = vec![
            // i18n: Calm Scheduler: the first choice of "Turn off computer when done": leave the computer on
            crate::i18n::t("Don't turn off").to_owned(),
        ];
        choices.extend(TurnOff::LABELS.iter().map(|l| crate::i18n::t(l).to_owned()));
        let at = if f.turn_off_on { f.turn_off + 1 } else { 0 };
        let width = choices
            .iter()
            .map(|c| crate::app::calm::text_width(r.ui.painter(), c, 12.5) + 44.0)
            .fold(150.0, f32::max)
            .min(260.0);
        if let Some(i) = r.select(
            crate::i18n::t("Turn off computer when done"),
            "",
            &choices,
            at,
            true,
            width,
        ) {
            f.turn_off_on = i > 0;
            if i > 0 {
                f.turn_off = i - 1;
            }
        }
        let turn_off = f.turn_off_on;
        r.switch(
            crate::i18n::t("Force processes to terminate"),
            "",
            &mut f.force,
            turn_off,
        );
        r.switch(
            crate::i18n::t("Exit Mister Download Manager when done"),
            "",
            &mut f.exit,
            true,
        );
        // Dial-up is hung up through Windows' rasdial; macOS and Linux have no such command.
        r.switch(
            crate::i18n::t("Hang up modem when done"),
            if cfg!(windows) {
                ""
            } else {
                crate::i18n::t(crate::progress::NO_DIAL_UP)
            },
            &mut f.hang_up,
            cfg!(windows),
        );
        let open_t = crate::i18n::t("Open the following file when done:");
        r.switch(bare(open_t), "", &mut f.open_on, true);
        let open_on = f.open_on;
        let browse_t = crate::i18n::t("Browse...");
        let mut browse = false;
        let file = &mut f.open_file;
        r.block("", "", 28.0, |ui, rc| {
            let bw = button_w(ui, browse_t);
            let field = Rect::from_min_max(rc.min, pos2(rc.right() - bw - 8.0, rc.bottom()));
            input(
                ui,
                &p,
                field,
                file,
                open_on,
                false,
                Id::unique(("calm-sched-open-file", k)),
            );
            let b = Rect::from_min_size(pos2(field.right() + 8.0, rc.top() + 1.0), vec2(bw, 26.0));
            browse = button(
                ui,
                &p,
                b,
                browse_t,
                open_on,
                false,
                ("calm-sched-browse", k),
            )
            .clicked();
        });
        if browse && open_on {
            let title = crate::i18n::t("Open the following file when done").to_owned();
            winui::start_pick(r.ui.ctx(), "sched-open-file", move || {
                crate::winui::file_dialog(&title).pick_file()
            });
        }
        if let Some(path) = winui::picked(r.ui.ctx(), "sched-open-file") {
            f.open_file = path.display().to_string();
        }

        // Downloading: the retries, and what is next.
        // i18n: Calm Scheduler: a group of rows: how the queue's files are downloaded
        r.group(crate::i18n::t("Downloading"));
        let retries_t = bare(crate::i18n::t(
            "Number of retries for each file if downloading failed :",
        ))
        .to_owned();
        let retries_on = &mut f.retries_on;
        let retries = &mut f.retries;
        r.item(
            &retries_t,
            "",
            None,
            true,
            84.0 + 12.0 + 32.0,
            28.0,
            |ui, rc| {
                let on = *retries_on;
                number(
                    ui,
                    &p,
                    Rect::from_min_size(rc.min, vec2(84.0, 28.0)),
                    retries,
                    1,
                    9999,
                    on,
                    Id::unique(("calm-sched-retries", k)),
                );
                switch(
                    ui,
                    &p,
                    Rect::from_min_size(pos2(rc.right() - 32.0, rc.top() + 4.5), vec2(32.0, 19.0)),
                    retries_on,
                    true,
                    Id::unique(("calm-sched-retries-on", k)),
                );
            },
        );
        // Up next: the queue's first file still to download, and the queue's Start or Stop.
        let q = &self.queues[k];
        let by_id: std::collections::HashMap<u64, &Item> =
            items.iter().map(|i| (i.id, i)).collect();
        let files: Vec<&Item> = q
            .items
            .iter()
            .filter_map(|id| by_id.get(id).copied())
            .collect();
        let next = files
            .iter()
            .find(|i| i.status != model::Status::Complete)
            .copied();
        let desc = match next {
            Some(i) => {
                let mut parts = vec![i.file_name.clone()];
                if let Some(s) = i.size {
                    parts.push(model::size_list(s));
                }
                parts.push(crate::i18n::tn(
                    files.len() as u64,
                    // i18n: Calm Scheduler: after the next file's name and size: how many files the queue has
                    "{n} file in the queue",
                    "{n} files in the queue",
                ));
                parts.join(" · ")
            }
            None if files.is_empty() => crate::i18n::t("No files in this queue").to_owned(),
            None => crate::i18n::tn(
                files.len() as u64,
                "{n} file in the queue",
                "{n} files in the queue",
            ),
        };
        let start_t = plain("&Start now");
        let stop_t = plain("S&top");
        let label = if is_running { &stop_t } else { &start_t };
        let bw = button_w(r.ui, label).max(84.0);
        let pressed = r
            .item(
                crate::i18n::t("Up next"),
                &desc,
                None,
                true,
                bw,
                28.0,
                |ui, rc| {
                    button(ui, &p, rc, label, true, !is_running, ("calm-sched-run", k)).clicked()
                },
            )
            .unwrap_or(false);
        (pressed && !is_running, pressed && is_running)
    }

    /// "Wake the computer to run this queue", with when or why not under it (#142).
    fn calm_wake(&mut self, r: &mut Rows, wake_error: Option<&str>) {
        use crate::wake::Support;
        let p = r.p;
        let k = self.selected;
        let support = crate::wake::support();
        let mut q = self.queues[k].clone();
        let f = &mut self.forms[k];
        let can = support.can_tick();
        let enabled = f.start_at_on && can;
        let (note, link, error): (String, Option<&str>, bool) = match &support {
            Support::NeedsAdmin | Support::NoAlarm | Support::MacAdmin => (
                crate::i18n::t(support_reason(&support).unwrap_or("")).to_owned(),
                (support != Support::NoAlarm).then_some("How to allow it"),
                false,
            ),
            _ if !(f.wake && f.start_at_on) => {
                if !f.start_at_on {
                    (
                        crate::i18n::t(
                            "Tick \"Start download at\" first: the computer is woken for the start time",
                        )
                        .to_owned(),
                        None,
                        false,
                    )
                } else {
                    (String::new(), None, false)
                }
            }
            Support::TimersOff { .. } | Support::NotOnBattery => (
                crate::i18n::t(support_reason(&support).unwrap_or("")).to_owned(),
                Some("Change"),
                matches!(support, Support::TimersOff { .. }),
            ),
            Support::Ready => match wake_error {
                Some(e) => (e.to_owned(), None, true),
                None => {
                    f.apply_to(&mut q);
                    let now = crate::clock::now().naive_local();
                    match crate::wake::next_start(&q.schedule, now) {
                        Some(start) => (wake_note(crate::wake::wake_for(start, now)), None, false),
                        None => (String::new(), None, false),
                    }
                }
            },
        };
        let link_t = link.map(|l| crate::i18n::t(l).to_owned());
        let lw = link_t.as_ref().map_or(0.0, |l| button_w(r.ui, l) + 10.0);
        let mut shown = f.wake && can;
        let mut followed = false;
        let tip_t = crate::i18n::t(
            "The computer is woken a minute before the start time and kept awake while the queue runs. Mister Download Manager has to be running (it can wait in the notification area).",
        );
        r.item(
            crate::i18n::t(WAKE_LABEL),
            &note,
            Some(if error { p.bad } else { p.ink3 }),
            enabled,
            lw + 32.0,
            28.0,
            |ui, rc| {
                if let Some(l) = &link_t {
                    let b = Rect::from_min_size(rc.min + vec2(0.0, 1.0), vec2(lw - 10.0, 26.0));
                    followed =
                        button(ui, &p, b, l, true, false, ("calm-sched-wake-link", k)).clicked();
                }
                let s =
                    Rect::from_min_size(pos2(rc.right() - 32.0, rc.top() + 4.5), vec2(32.0, 19.0));
                let id = Id::unique(("calm-sched-wake", k));
                switch(ui, &p, s, &mut shown, enabled, id);
                if enabled {
                    ui.interact(s, id.with("tip"), Sense::hover())
                        .on_hover_text(tip_t);
                }
            },
        );
        if enabled {
            f.wake = shown;
        }
        if followed {
            match support {
                #[cfg(windows)]
                Support::TimersOff { .. } | Support::NotOnBattery => {
                    crate::win32::open_power_options()
                }
                _ if !crate::offscreen() => crate::help::open_page(
                    "queues-and-scheduler.md#wake-the-computer-to-run-a-queue",
                ),
                _ => {}
            }
        }
    }

    /// Download limits.
    fn calm_limits(&mut self, r: &mut Rows) {
        let p = r.p;
        let l = &mut self.limits;
        r.y += 2.0;
        r.switch(crate::i18n::t(LIMITS_LABEL), "", &mut l.on, true);
        let on = l.on;
        if let Some(boxes) = r.sentence(
            crate::i18n::t(crate::quota::LIMITS_SENTENCE),
            &[("mb", 84.0), ("hours", 64.0)],
            None,
            on,
            "",
        ) {
            number(
                r.ui,
                &p,
                boxes[0],
                &mut self.limits_mb,
                1,
                999_999,
                on,
                Id::unique("calm-sched-mb"),
            );
            number(
                r.ui,
                &p,
                boxes[1],
                &mut self.limits_hours,
                1,
                999,
                on,
                Id::unique("calm-sched-hours"),
            );
        }
        r.switch(
            crate::i18n::t("Show warning before stopping downloads"),
            "",
            &mut self.limits.warn,
            on,
        );
        self.limits_mb.retain(|c| c.is_ascii_digit());
        self.limits_mb.truncate(6);
        self.limits_hours.retain(|c| c.is_ascii_digit());
        self.limits_hours.truncate(3);
    }

    /// Files in the queue: how many at once, then the files in their order, with Move up, Move
    /// down and Remove from the queue.
    fn calm_files(&mut self, ui: &mut Ui, p: &Pal, body: Rect, items: &[Item]) {
        let k = self.selected;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
        child.set_clip_rect(body);
        let left = body.left() + 28.0;
        let width = (body.width() - 56.0).min(640.0);
        let key = format!("sched-files-{k}");
        let mut r = Rows::new(&mut child, *p, left, width, body.top() + 4.0, &key);
        let template = crate::i18n::t("Download {files} files at the same time");
        if let Some(boxes) = r.sentence(template, &[("files", 64.0)], None, true, "") {
            let f = &mut self.forms[k];
            number(
                r.ui,
                p,
                boxes[0],
                &mut f.files_at_once,
                1,
                99,
                true,
                Id::unique(("calm-sched-at-once", k)),
            );
        }
        r.end_page();
        let list = Rect::from_min_max(
            pos2(left, r.y + 16.0),
            pos2(left + width, body.bottom() - 56.0),
        );
        let ui = &mut child;

        let by_id: std::collections::HashMap<u64, &Item> =
            items.iter().map(|i| (i.id, i)).collect();
        let rows: Vec<&Item> = self.queues[k]
            .items
            .iter()
            .filter_map(|id| by_id.get(id).copied())
            .collect();
        self.files_marked
            .retain(|id| rows.iter().any(|i| i.id == *id));
        // The table: File name, Size, Status, Time left.
        let painter = ui.painter().clone();
        let (fill, edge) = card_look(p);
        painter.rect(
            list,
            CornerRadius::same(12),
            fill,
            Stroke::new(1.0, edge),
            StrokeKind::Inside,
        );
        let head = Rect::from_min_size(list.min, vec2(list.width(), 30.0));
        let cols = [
            (crate::i18n::t("File Name"), 0.52),
            (crate::i18n::t("Size"), 0.15),
            (crate::i18n::t("Status"), 0.18),
            (crate::i18n::t("Time left"), 0.15),
        ];
        let inner = list.width() - 28.0;
        let mut xs = Vec::new();
        let mut acc = list.left() + 14.0;
        for (_, share) in cols {
            xs.push(acc);
            acc += inner * share;
        }
        let col_w = |i: usize| xs.get(i + 1).copied().unwrap_or(list.right() - 14.0) - xs[i] - 10.0;
        for (i, (t, _)) in cols.iter().enumerate() {
            let g = line_galley(&painter, &[(t, 11.5, p.ink3)], col_w(i));
            painter.galley(pos2(xs[i], head.center().y - g.size().y / 2.0), g, p.ink3);
        }
        painter.hline(
            list.left() + 1.0..=list.right() - 1.0,
            head.bottom(),
            Stroke::new(1.0, p.line),
        );
        let area = Rect::from_min_max(
            pos2(list.left() + 1.0, head.bottom() + 1.0),
            pos2(list.right() - 1.0, list.bottom() - 4.0),
        );
        if rows.is_empty() {
            empty(
                ui,
                p,
                area.shrink(14.0),
                crate::i18n::t("No files in this queue"),
                crate::i18n::t("Downloads added to this queue show here."),
            );
        }
        let mods = crate::list::click_modifiers(ui);
        let mut clicked = None;
        {
            let mut lc = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(area)
                    .layout(egui::Layout::top_down(Align::Min)),
            );
            lc.set_clip_rect(area);
            lc.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
            egui::ScrollArea::vertical()
                .id_salt(("calm-sched-files", k))
                .auto_shrink([false, false])
                .show(&mut lc, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    for (i, item) in rows.iter().enumerate() {
                        let (rc, resp) =
                            ui.allocate_exact_size(vec2(area.width(), 32.0), Sense::click());
                        let lp = ui.painter();
                        let marked = self.files_marked.contains(&item.id);
                        if marked {
                            lp.rect_filled(
                                rc.shrink2(vec2(5.0, 1.0)),
                                CornerRadius::same(7),
                                p.soft2,
                            );
                        } else if resp.hovered() {
                            lp.rect_filled(
                                rc.shrink2(vec2(5.0, 1.0)),
                                CornerRadius::same(7),
                                p.line,
                            );
                        }
                        let cy = rc.center().y;
                        paint_file_icon(
                            ui,
                            lp,
                            Rect::from_min_size(pos2(xs[0] - 1.0, cy - 9.0), vec2(15.0, 18.0)),
                            &item.file_name,
                        );
                        let name = crate::i18n::isolate(&item.file_name);
                        let cells = [
                            name,
                            item.size.map(model::size_list).unwrap_or_default(),
                            item.status_text(),
                            item.time_left(),
                        ];
                        for (c, cell) in cells.iter().enumerate() {
                            let (x, w) = if c == 0 {
                                (xs[0] + 22.0, col_w(0) - 22.0)
                            } else {
                                (xs[c], col_w(c))
                            };
                            let ink = if c == 0 { p.ink } else { p.ink2 };
                            let g = line_galley(lp, &[(cell, 12.5, ink)], w);
                            lp.galley(pos2(x, cy - g.size().y / 2.0), g, ink);
                        }
                        if resp.clicked() {
                            clicked = Some(i);
                        }
                    }
                });
        }
        if let Some(i) = clicked {
            let id = rows[i].id;
            if mods.shift {
                let a = self.files_anchor.unwrap_or(i).min(rows.len() - 1);
                self.files_marked = rows[a.min(i)..=a.max(i)].iter().map(|r| r.id).collect();
            } else if mods.command {
                if !self.files_marked.remove(&id) {
                    self.files_marked.insert(id);
                }
                self.files_anchor = Some(i);
            } else {
                self.files_marked = [id].into();
                self.files_anchor = Some(i);
            }
            self.files_rows.selected = Some(i);
        }
        let typing = ui.ctx().memory(|m| m.focused().is_some());
        if !typing
            && !rows.is_empty()
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::A))
        {
            self.files_marked = rows.iter().map(|r| r.id).collect();
        }
        let delete_key = !typing
            && !self.files_marked.is_empty()
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete));

        // Move up, Move down, Remove from the queue.
        let marks: Vec<bool> = rows
            .iter()
            .map(|r| self.files_marked.contains(&r.id))
            .collect();
        let n = rows.len();
        let can_up = (1..n).any(|j| marks[j] && !marks[j - 1]);
        let can_down = (0..n.saturating_sub(1)).any(|j| marks[j] && !marks[j + 1]);
        let labels = [
            (crate::i18n::t("Move up"), can_up, "up"),
            (crate::i18n::t("Move down"), can_down, "down"),
            (
                crate::i18n::t("Remove from the queue"),
                marks.contains(&true),
                "remove",
            ),
        ];
        let mut x = list.left();
        let y = list.bottom() + 14.0;
        let mut act = None;
        for (label, on, what) in labels {
            let w = button_w(ui, label);
            let rc = Rect::from_min_size(pos2(x, y), vec2(w, 28.0));
            if button(ui, p, rc, label, on, false, ("calm-sched-files-btn", what)).clicked() && on {
                act = Some(what);
            }
            x += w + 6.0;
        }
        if delete_key {
            act = Some("remove");
        }
        let Some(what) = act else {
            return;
        };
        let q = &mut self.queues[k];
        let pos: Vec<usize> = rows
            .iter()
            .filter_map(|r| q.items.iter().position(|x| *x == r.id))
            .collect();
        if pos.len() != n {
            return;
        }
        match what {
            "up" | "down" => {
                let moved = move_marked(&marks, what == "up");
                for (p, j) in pos.iter().zip(&moved) {
                    q.items[*p] = rows[*j].id;
                }
                let at = |r: Option<usize>| r.and_then(|r| moved.iter().position(|j| *j == r));
                self.files_rows.selected = at(self.files_rows.selected);
                self.files_anchor = at(self.files_anchor);
            }
            _ => {
                q.items.retain(|x| !self.files_marked.contains(x));
                self.files_marked.clear();
                self.files_rows.selected = None;
                self.files_anchor = None;
            }
        }
    }
}

/// A queue (or Download limits) in the navigation: its icon tile, its name, a dot while it runs.
#[allow(clippy::too_many_arguments)]
fn nav_item(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    k: usize,
    name: &str,
    (glyph_name, glyph, color): (&str, &str, Color32),
    current: bool,
    live: bool,
) -> bool {
    let resp = ui.interact(rc, Id::unique(("calm-sched-nav", k)), Sense::click());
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
    painter.rect_filled(tile, CornerRadius::same(6), color);
    paint_icon(
        ui,
        painter,
        glyph_name,
        glyph,
        Color32::WHITE,
        Rect::from_center_size(tile.center(), vec2(12.0, 12.0)),
        2.2,
    );
    let room = rc.right() - tile.right() - 9.0 - if live { 20.0 } else { 6.0 };
    let g = line_galley(painter, &[(name, 12.5, p.ink)], room);
    let cut = g.size().x >= room - 1.0;
    painter.galley(
        pos2(tile.right() + 9.0, rc.center().y - g.size().y / 2.0),
        g,
        p.ink,
    );
    if live {
        painter.circle_filled(pos2(rc.right() - 12.0, rc.center().y), 3.5, p.ok);
    }
    if cut {
        resp.clone().on_hover_text(name);
    }
    resp.clicked()
}

/// The big clock's time (`value`, h m s) with its left edge at `x` and its top at `top`: a
/// click picks a field, then the wheel, Up and Down, the chevrons or digits change it, Left and
/// Right move along. Its width.
#[allow(clippy::too_many_arguments)]
fn clock_time(
    ui: &mut Ui,
    p: &Pal,
    view: &mut View,
    x: f32,
    top: f32,
    value: &mut (u8, u8, u8),
    on: bool,
    which: u8,
    hit: &mut bool,
) -> f32 {
    let painter = ui.painter().clone();
    let clock24 = crate::regional::current().clock24;
    let (h, m, s) = *value;
    let hour = if clock24 {
        format!("{h:02}")
    } else {
        let h12 = if h % 12 == 0 { 12 } else { h % 12 };
        format!("{h12}")
    };
    let ampm = if h < 12 {
        crate::i18n::t("AM")
    } else {
        crate::i18n::t("PM")
    };
    let minute = format!("{m:02}");
    let second = format!(":{s:02}");
    // (field, text, size); the colon between hours and minutes is no field.
    let mut parts: Vec<(Option<u8>, String, f32)> = vec![
        (Some(0), hour, 44.0),
        (None, ":".into(), 44.0),
        (Some(1), minute, 44.0),
        (Some(2), second, 20.0),
    ];
    if !clock24 {
        parts.push((Some(3), format!(" {ampm}"), 20.0));
    }
    let last = if clock24 { 2 } else { 3 };
    let cy = top + CLOCK_H / 2.0;
    let ink = if on { p.ink } else { p.ink3 };
    let mut px = x;
    let selected = view.at.filter(|(w, _)| *w == which).map(|(_, f)| f);
    for (field, text, size) in &parts {
        let w = measure(&painter, text, *size);
        let (ty, fh) = if *size > 30.0 {
            (cy, 52.0)
        } else {
            (cy + 9.0, 30.0)
        };
        let rc = Rect::from_center_size(pos2(px + w / 2.0, ty), vec2(w + 6.0, fh));
        if let Some(f) = *field {
            let id = Id::unique(("calm-sched-clock", which, f));
            let resp = ui.interact(rc, id, if on { Sense::click() } else { Sense::hover() });
            let picked = selected == Some(f) && on;
            if on && (resp.hovered() || picked) {
                painter.rect_filled(
                    rc,
                    CornerRadius::same(8),
                    if picked { p.soft2 } else { p.line },
                );
            }
            if on && resp.clicked() {
                view.at = Some((which, f));
                view.typed.clear();
                *hit = true;
            }
            if resp.hovered() || resp.clicked() {
                *hit |= resp.clicked();
            }
            // The wheel over a field changes it (the page doesn't scroll then).
            if on && resp.hovered() {
                let step = ui.input_mut(|i| {
                    let mut step = 0;
                    for e in &i.events {
                        if let egui::Event::MouseWheel { delta, .. } = e
                            && delta.y != 0.0
                        {
                            step += delta.y.signum() as i32;
                        }
                    }
                    i.smooth_scroll_delta = egui::Vec2::ZERO;
                    step
                });
                if step != 0 {
                    step_field(value, f, step);
                }
            }
            if picked {
                // The chevrons over and under it.
                for (dy, glyph, by, salt) in [
                    (-(fh / 2.0) - 8.0, IC_UP, 1, "up"),
                    (fh / 2.0 + 8.0, CHEVRON, -1, "down"),
                ] {
                    let c = Rect::from_center_size(pos2(rc.center().x, ty + dy), vec2(24.0, 15.0));
                    let cr = ui.interact(c, id.with(salt), Sense::click());
                    if cr.hovered() {
                        painter.rect_filled(c, CornerRadius::same(5), p.line);
                    }
                    paint_icon(
                        ui,
                        &painter,
                        salt,
                        glyph,
                        if cr.hovered() { p.ink } else { p.ink3 },
                        Rect::from_center_size(c.center(), vec2(13.0, 13.0)),
                        2.2,
                    );
                    if cr.clicked() {
                        step_field(value, f, by);
                        view.typed.clear();
                        *hit = true;
                    }
                }
            }
        }
        let tint = if *size > 30.0 {
            ink
        } else if on {
            p.ink2
        } else {
            p.ink3
        };
        crate::app::calm::tracked(
            &painter,
            px,
            ty,
            text,
            font(*size),
            tint,
            if *size > 30.0 { -0.04 } else { 0.0 },
        );
        px += w;
    }
    // The keys, while one of this clock's fields is picked.
    if let Some(f) = selected.filter(|_| on) {
        let (step, mv, typed) = ui.input(|i| {
            let mut step = 0;
            if i.key_pressed(egui::Key::ArrowUp) {
                step += 1;
            }
            if i.key_pressed(egui::Key::ArrowDown) {
                step -= 1;
            }
            let mut mv = 0;
            if i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::Tab) {
                mv += 1;
            }
            if i.key_pressed(egui::Key::ArrowLeft) {
                mv -= 1;
            }
            let typed = i.events.iter().find_map(|e| match e {
                egui::Event::Text(t) => t.chars().find(|c| c.is_ascii_alphanumeric()),
                _ => None,
            });
            (step, mv, typed)
        });
        if step != 0 {
            step_field(value, f, step);
            view.typed.clear();
        }
        if mv != 0 {
            let to = (f as i32 + mv).clamp(0, last as i32) as u8;
            view.at = Some((which, to));
            view.typed.clear();
        }
        if let Some(c) = typed
            && type_into(value, f, &mut view.typed, c, clock24)
            && f < last
        {
            view.at = Some((which, f + 1));
        }
    }
    px - x
}

/// A part of the clock's width, letters spaced as it is drawn.
fn measure(painter: &egui::Painter, text: &str, size: f32) -> f32 {
    let mut job = egui::text::LayoutJob::default();
    let mut fmt = egui::TextFormat::simple(font(size), Color32::WHITE);
    fmt.extra_letter_spacing = if size > 30.0 { -0.04 * size } else { 0.0 };
    job.append(text, 0.0, fmt);
    painter.layout_job(job).size().x
}

/// A clock field moved by `by`: hours, minutes and seconds round; AM/PM swaps the half of the day.
fn step_field(v: &mut (u8, u8, u8), field: u8, by: i32) {
    match field {
        0 => v.0 = (v.0 as i32 + by).rem_euclid(24) as u8,
        1 => v.1 = (v.1 as i32 + by).rem_euclid(60) as u8,
        2 => v.2 = (v.2 as i32 + by).rem_euclid(60) as u8,
        _ => v.0 = (v.0 + 12) % 24,
    }
}

/// A key typed into a clock field: digits fill it (two, or one that can't start two), A and P
/// pick the half of the day. True when the field is full (the next one takes the keys).
fn type_into(v: &mut (u8, u8, u8), field: u8, typed: &mut String, c: char, clock24: bool) -> bool {
    if field == 3 {
        match c.to_ascii_lowercase() {
            'a' if v.0 >= 12 => v.0 -= 12,
            'p' if v.0 < 12 => v.0 += 12,
            _ => {}
        }
        return false;
    }
    let Some(d) = c.to_digit(10) else {
        return false;
    };
    typed.push(c);
    let max = match field {
        0 if clock24 => 23,
        0 => 12,
        _ => 59,
    };
    let mut n: u32 = typed.parse().unwrap_or(d);
    if n > max {
        typed.clear();
        typed.push(c);
        n = d;
    }
    match field {
        0 if clock24 => v.0 = n as u8,
        0 => v.0 = (n % 12) as u8 + if v.0 >= 12 { 12 } else { 0 },
        1 => v.1 = n as u8,
        _ => v.2 = n as u8,
    }
    let full = typed.len() >= 2 || n * 10 > max;
    if full {
        typed.clear();
    }
    full
}

/// The week's seven buttons, Monday first.
fn week(ui: &mut Ui, p: &Pal, rc: Rect, days: &mut [bool; 7], enabled: bool, k: usize) {
    let painter = ui.painter().clone();
    let gap = 6.0;
    let w = (rc.width() - gap * 6.0) / 7.0;
    for (slot, &day) in WEEK.iter().enumerate() {
        let b = Rect::from_min_size(
            pos2(rc.left() + slot as f32 * (w + gap), rc.top()),
            vec2(w, rc.height()),
        );
        let resp = ui.interact(
            b,
            Id::unique(("calm-sched-day", k, day)),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        if enabled && resp.clicked() {
            days[day] = !days[day];
        }
        let on = days[day];
        let a = if enabled { 1.0 } else { 0.5 };
        let (fill, edge, ink) = if on {
            (p.soft2, Color32::TRANSPARENT, p.accent_text)
        } else {
            (
                if enabled && resp.hovered() {
                    p.line
                } else {
                    Color32::TRANSPARENT
                },
                p.line2,
                p.ink2,
            )
        };
        painter.rect(
            b,
            CornerRadius::same(10),
            fill.gamma_multiply(a),
            Stroke::new(1.0, edge.gamma_multiply(a)),
            StrokeKind::Inside,
        );
        let name = crate::i18n::t(SHORT_WEEK[day]);
        let g = line_galley(&painter, &[(name, 12.5, ink.gamma_multiply(a))], w - 6.0);
        painter.galley(b.center() - g.size() / 2.0, g, ink);
        // The whole name on hover.
        resp.on_hover_text(crate::i18n::t(WEEKDAYS[day]));
    }
}

/// The week's buttons' names, Sunday first.
const SHORT_WEEK: [&str; 7] = [
    // i18n: Calm Scheduler: Sunday on its button in the week (three letters in English)
    crate::i18n::mark("Sun"),
    // i18n: Calm Scheduler: Monday on its button in the week (three letters in English)
    crate::i18n::mark("Mon"),
    // i18n: Calm Scheduler: Tuesday on its button in the week (three letters in English)
    crate::i18n::mark("Tue"),
    // i18n: Calm Scheduler: Wednesday on its button in the week (three letters in English)
    crate::i18n::mark("Wed"),
    // i18n: Calm Scheduler: Thursday on its button in the week (three letters in English)
    crate::i18n::mark("Thu"),
    // i18n: Calm Scheduler: Friday on its button in the week (three letters in English)
    crate::i18n::mark("Fri"),
    // i18n: Calm Scheduler: Saturday on its button in the week (three letters in English)
    crate::i18n::mark("Sat"),
];

/// The once-only date: a box with the date and a calendar under it on a click.
fn date_button(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    date: &mut NaiveDate,
    enabled: bool,
    view: &mut View,
) {
    let id = Id::unique("calm-sched-date");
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
    let open = view.cal.is_some() && enabled;
    painter.rect(
        rc,
        CornerRadius::same(7),
        p.bg.gamma_multiply(if enabled { 1.0 } else { 0.55 }),
        Stroke::new(1.0, if open { p.accent } else { p.line2 }),
        StrokeKind::Inside,
    );
    let text = format!(
        "{}, {}",
        crate::i18n::t(WEEKDAYS[date.weekday().num_days_from_sunday() as usize]),
        crate::regional::short_date(*date)
    );
    let ink = if enabled { p.ink } else { p.ink3 };
    let g = line_galley(&painter, &[(&text, 12.5, ink)], rc.width() - 34.0);
    painter.galley(
        pos2(rc.left() + 9.0, rc.center().y - g.size().y / 2.0),
        g,
        ink,
    );
    paint_icon(
        ui,
        &painter,
        "calendar-chevron",
        CHEVRON,
        p.ink3,
        Rect::from_center_size(pos2(rc.right() - 13.0, rc.center().y), vec2(13.0, 13.0)),
        2.0,
    );
    if enabled && resp.clicked() {
        view.cal = if open {
            None
        } else {
            Some(date.with_day(1).unwrap_or(*date))
        };
        return;
    }
    let Some(month) = view.cal.filter(|_| enabled) else {
        return;
    };
    // The month's calendar, under the box (over it near the window's bottom).
    let (cw, ch) = (34.0, 28.0);
    let size = vec2(cw * 7.0 + 20.0, 40.0 + 22.0 + ch * 6.0 + 12.0);
    let screen = ui.ctx().content_rect();
    let mut at = pos2(rc.right() - size.x, rc.bottom() + 6.0);
    if at.y + size.y > screen.bottom() - 8.0 {
        at.y = (rc.top() - 6.0 - size.y).max(screen.top() + 8.0);
    }
    let mut picked = None;
    let mut shown = month;
    let area = egui::Area::new(id.with("pop"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ui.ctx(), |ui| {
            let frame = Rect::from_min_size(at, size);
            let pp = ui.painter().clone();
            pp.rect_filled(
                frame.translate(vec2(0.0, 6.0)).expand(2.0),
                CornerRadius::same(14),
                alpha(Color32::BLACK, if p.dark { 0.35 } else { 0.10 }),
            );
            pp.rect(
                frame,
                CornerRadius::same(12),
                if p.dark {
                    lerp_color(p.bg, Color32::WHITE, 0.06)
                } else {
                    Color32::WHITE
                },
                Stroke::new(1.0, p.line2),
                StrokeKind::Inside,
            );
            ui.allocate_rect(frame, Sense::click());
            // The month and its arrows.
            let title = format!(
                "{} {}",
                crate::i18n::t(MONTHS[month.month0() as usize]),
                month.year()
            );
            pp.text(
                pos2(frame.left() + 16.0, frame.top() + 22.0),
                Align2::LEFT_CENTER,
                title,
                bold(13.0),
                p.ink,
            );
            for (dx, glyph, by, salt) in
                [(-58.0, IC_LEFT, -1, "prev"), (-30.0, IC_RIGHT, 1, "next")]
            {
                let b = Rect::from_center_size(
                    pos2(frame.right() + dx + 12.0, frame.top() + 22.0),
                    vec2(24.0, 24.0),
                );
                let r = ui.interact(b, id.with(salt), Sense::click());
                if r.hovered() {
                    pp.rect_filled(b, CornerRadius::same(6), p.line);
                }
                paint_icon(
                    ui,
                    &pp,
                    salt,
                    glyph,
                    p.ink2,
                    Rect::from_center_size(b.center(), vec2(14.0, 14.0)),
                    2.2,
                );
                if r.clicked() {
                    shown = add_months(month, by);
                }
            }
            // The days' heads, Sunday first, then the weeks.
            let gx = frame.left() + 10.0;
            let gy = frame.top() + 40.0;
            for (i, d) in SHORT_DAYS.iter().enumerate() {
                pp.text(
                    pos2(gx + cw * (i as f32 + 0.5), gy + 9.0),
                    Align2::CENTER_CENTER,
                    crate::i18n::t(d),
                    font(11.0),
                    p.ink3,
                );
            }
            let today = crate::clock::now().date_naive();
            let lead = month.weekday().num_days_from_sunday() as i64;
            let first = month - chrono::Duration::days(lead);
            for cell in 0..42 {
                let day = first + chrono::Duration::days(cell);
                let (col, row) = ((cell % 7) as f32, (cell / 7) as f32);
                let c =
                    Rect::from_min_size(pos2(gx + col * cw, gy + 22.0 + row * ch), vec2(cw, ch));
                let r = ui.interact(c, id.with(("day", cell)), Sense::click());
                let this_month = day.month() == month.month();
                let is = day == *date;
                let dot = Rect::from_center_size(c.center(), vec2(26.0, 24.0));
                if is {
                    pp.rect_filled(dot, CornerRadius::same(8), p.accent);
                } else if r.hovered() {
                    pp.rect_filled(dot, CornerRadius::same(8), p.line);
                }
                let ink = if is {
                    Color32::WHITE
                } else if day == today {
                    p.accent_text
                } else if this_month {
                    p.ink
                } else {
                    p.ink3
                };
                pp.text(
                    c.center(),
                    Align2::CENTER_CENTER,
                    day.day().to_string(),
                    if day == today { bold(12.5) } else { font(12.5) },
                    ink,
                );
                if r.clicked() {
                    picked = Some(day);
                }
            }
        });
    let outside = ui.input(|i| i.pointer.any_click())
        && !area
            .response
            .rect
            .contains(ui.input(|i| i.pointer.interact_pos().unwrap_or_default()))
        && !resp.clicked();
    if let Some(d) = picked {
        *date = d;
        view.cal = None;
    } else if outside {
        view.cal = None;
    } else {
        view.cal = Some(shown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_steps_round_and_takes_typed_digits() {
        let mut v = (23, 59, 0);
        step_field(&mut v, 0, 1);
        step_field(&mut v, 1, 1);
        step_field(&mut v, 2, -1);
        assert_eq!(v, (0, 0, 59));
        step_field(&mut v, 3, 1);
        assert_eq!(v.0, 12, "AM/PM swaps the half of the day");
        // 24-hour: "0", "7" is 07 and full; a "9" first can't start two digits.
        let mut typed = String::new();
        let mut v = (23, 0, 0);
        assert!(!type_into(&mut v, 0, &mut typed, '0', true));
        assert!(type_into(&mut v, 0, &mut typed, '7', true));
        assert_eq!(v.0, 7);
        assert!(type_into(&mut v, 0, &mut typed, '9', true));
        assert_eq!(v.0, 9);
        // Minutes: "4" "5"; a 7 after a 6 would be 67: it starts again.
        assert!(!type_into(&mut v, 1, &mut typed, '4', true));
        assert!(type_into(&mut v, 1, &mut typed, '5', true));
        assert_eq!(v.1, 45);
        // 12-hour: the hour keeps its half of the day; P and A pick it.
        let mut v = (13, 0, 0);
        assert!(!type_into(&mut v, 0, &mut typed, '1', false));
        assert!(type_into(&mut v, 0, &mut typed, '1', false));
        assert_eq!(v.0, 23);
        type_into(&mut v, 3, &mut typed, 'a', false);
        assert_eq!(v.0, 11);
        type_into(&mut v, 3, &mut typed, 'p', false);
        assert_eq!(v.0, 23);
    }
}
