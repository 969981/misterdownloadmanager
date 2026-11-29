//! Download complete in the Calm design (View → Interface → Calm): a small card in the island's
//! colours near the main window's bottom-right corner, a green check, the file's name and size,
//! Open and the folder; its menu has Open with…, Snooze and "Don't show this dialog again". The
//! same download, the same actions as the classic window (`Complete`).

use egui::{
    Align2, Color32, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind, Ui, ViewportId, pos2, vec2,
};

use super::*;
use crate::app::calm::{Pal, alpha, bold, bytes, font, hex, ic, line_galley, paint_icon, pal};

/// The card's width, and its height with one line under the name or two.
const W: f32 = 440.0;
const H: f32 = 54.0;
const H_NOTE: f32 = 74.0;
/// How far the card sits from the main window's right and bottom edges (the prototype's toast).
const MARGIN: (f32, f32) = (20.0, 54.0);

const IC_MORE: &str = r#"<circle cx="6" cy="12" r="1.3" fill="currentColor"/><circle cx="12" cy="12" r="1.3" fill="currentColor"/><circle cx="18" cy="12" r="1.3" fill="currentColor"/>"#;

/// The menu's commands.
#[derive(Clone, Copy, PartialEq, Debug)]
enum More {
    OpenWith,
    DontShow,
    Snooze(usize),
}

impl Complete {
    /// The Calm card: its own window (the classic one's id), not taking the focus when it
    /// opens, above the other programs' windows until it is clicked, as the classic one.
    pub(super) fn show_calm(&mut self, ctx: &egui::Context) -> Outcome<()> {
        let id = format!("complete-{}", self.id);
        self.seen |= notice_seen(ctx, &id);
        let vid = ViewportId::from_hash_of(id.as_str());
        let key = Id::unique(("calm-complete-pos", self.id));
        let note = self.note();
        let size = [W, if note.is_some() { H_NOTE } else { H }];
        let title = crate::i18n::t("Download complete");
        let mut builder = crate::quiet(crate::window_builder())
            .with_visible(false)
            .with_title(crate::i18n::os_text(title))
            .with_inner_size(size)
            .with_resizable(false)
            .with_icon(crate::app_icon())
            .with_minimize_button(false)
            .with_maximize_button(false)
            // Shown without taking the focus; above everything until seen (the level always
            // given, so that dropping it turns topmost off).
            .with_active(false)
            .with_window_level(if self.seen {
                egui::WindowLevel::Normal
            } else {
                egui::WindowLevel::AlwaysOnTop
            });
        // The card is the whole window: macOS keeps its frame (the rounded corners and shadow)
        // without a title bar, elsewhere the window has no frame of the system's.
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
        let up = stack_offset(ctx, self.id, size[1]);
        if let Some(at) = toast_place(ctx, key, size, up) {
            builder = builder.with_position(at);
        }
        crate::crash::window(&id);
        let out = ctx.show_viewport_immediate(vid, builder, |ui, _| {
            keyboard_to_click(ui.ctx());
            crate::winui::name_window(ui, title);
            let close = close_requested(ui);
            let p = pal();
            let out = egui::CentralPanel::no_frame()
                .frame(egui::Frame::new().fill(p.island))
                .show(ui, |ui| self.card(ui, &p, note.as_ref()))
                .inner;
            crate::chrome::tell_screen_readers(ui.ctx());
            if close { Outcome::Closed } else { out }
        });
        follow_scale(ctx, vid, key, size);
        let open = matches!(out, Outcome::Open);
        keep_theme(ctx, vid, key, title, pal().dark, open, false);
        if !open {
            forget_place(ctx, key);
            leave_stack(ctx, self.id);
        }
        out
    }

    /// The line under the size, when there is one: the checksum's warning, else what didn't
    /// come with the file (a video's subtitles), and whether it is a warning.
    fn note(&self) -> Option<(String, bool)> {
        if let Some(w) = &self.warning {
            Some((w.clone(), true))
        } else if !self.notices.is_empty() {
            Some((self.notices.join(" "), false))
        } else {
            None
        }
    }

    fn card(&mut self, ui: &mut Ui, p: &Pal, note: Option<&(String, bool)>) -> Outcome<()> {
        let full = ui.ctx().content_rect();
        let painter = ui.painter().clone();
        // The island's colours are the other mode's: its own green, amber and red.
        let (ok, warn, bad) = if p.dark {
            (hex(0x119c58), hex(0xb26a00), hex(0xd93036))
        } else {
            (hex(0x43d68a), hex(0xf4b648), hex(0xff7272))
        };
        painter.rect_stroke(
            full,
            CornerRadius::same(if cfg!(target_os = "macos") { 10 } else { 0 }),
            Stroke::new(1.0, alpha(p.island_ink, 0.10)),
            StrokeKind::Inside,
        );
        // The card moves the window when dragged by its empty parts.
        let drag = ui.interact(
            full,
            Id::unique(("calm-complete-drag", self.id)),
            Sense::drag(),
        );
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let cy = full.top() + H / 2.0;
        // The green check.
        let check = Rect::from_center_size(pos2(full.left() + 12.0 + 15.0, cy), vec2(30.0, 30.0));
        painter.circle_filled(check.center(), 15.0, ok);
        paint_icon(
            ui,
            &painter,
            "complete-check",
            ic::CHECK,
            Color32::WHITE,
            Rect::from_center_size(check.center(), vec2(17.0, 17.0)),
            2.6,
        );
        // Windows: the check is the handle that drags the file out to a folder, a mail or a
        // chat (#869), as the classic window's handle.
        #[cfg(windows)]
        {
            let grip = ui
                .interact(
                    check,
                    egui::Id::unique(("drag-out", self.id)),
                    crate::winui::pointer_drag(),
                )
                .on_hover_text(crate::i18n::t("Drag the file into a folder or an app"));
            if grip.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            if grip.drag_started() {
                drag_downloads_out(
                    ui.ctx(),
                    crate::i18n::t("Download complete"),
                    vec![(self.id, self.path.clone())],
                    DraggedFrom::Complete,
                );
            }
        }

        // The buttons from the right: ⋯, the folder, Open.
        let bh = 28.0;
        let more_rc = Rect::from_min_size(
            pos2(full.right() - 10.0 - 30.0, cy - bh / 2.0),
            vec2(30.0, bh),
        );
        let folder_rc = more_rc.translate(vec2(-36.0, 0.0));
        // i18n: verb: opens the downloaded file
        let open_t = crate::i18n::t("Open");
        let open_w = (crate::app::calm::text_width(&painter, open_t, 13.0) + 22.0).ceil();
        let open_rc = Rect::from_min_size(
            pos2(folder_rc.left() - 6.0 - open_w, cy - bh / 2.0),
            vec2(open_w, bh),
        );
        let opening = self.opening.is_some();
        let open = toast_button(
            ui,
            p,
            open_rc,
            Some(open_t),
            None,
            !opening,
            ("open", self.id),
        );
        let folder_t = crate::i18n::t("Open folder");
        let folder = toast_button(
            ui,
            p,
            folder_rc,
            None,
            Some(("complete-folder", ic::FOLDER)),
            true,
            ("folder", self.id),
        )
        .on_hover_text(folder_t);
        // i18n: Calm Download complete: tooltip of the button that opens the menu of more commands (Open with..., Snooze, Don't show this dialog again)
        let more_t = crate::i18n::t("More");
        let more = toast_button(
            ui,
            p,
            more_rc,
            None,
            Some(("complete-more", IC_MORE)),
            true,
            ("more", self.id),
        )
        .on_hover_text(more_t);

        // The name, and "Downloaded · 86 MB" under it.
        let tx = check.right() + 12.0;
        let room = open_rc.left() - 12.0 - tx;
        let name = self
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let name = crate::i18n::isolate(&name);
        let g = {
            let mut job = egui::text::LayoutJob::single_section(
                name.clone(),
                egui::TextFormat::simple(bold(13.0), p.island_ink),
            );
            job.wrap = egui::text::TextWrapping {
                max_width: room.max(4.0),
                max_rows: 1,
                break_anywhere: true,
                overflow_character: Some('…'),
            };
            painter.layout_job(job)
        };
        let name_rc = Rect::from_min_size(pos2(tx, cy - 17.0), g.size());
        painter.galley(name_rc.min, g, p.island_ink);
        // The whole name, where it was saved and where from, on hover.
        ui.interact(
            name_rc,
            Id::unique(("calm-complete-name", self.id)),
            Sense::hover(),
        )
        .on_hover_text(format!(
            "{name}\n{}\n{}",
            display_path(&self.path),
            self.url
        ));
        let (n, u) = bytes(self.size);
        let line = crate::i18n::fmt(
            // i18n: Calm Download complete: under the file's name; {size} = e.g. "86.0 MB"
            crate::i18n::t("Downloaded · {size}"),
            &[("size", &format!("{n} {u}"))],
        );
        let g = line_galley(&painter, &[(&line, 12.0, p.island_ink2)], room);
        painter.galley(pos2(tx, cy + 2.0), g, p.island_ink2);
        if let Some((text, warning)) = note {
            let ink = if *warning { warn } else { bad };
            let y = full.top() + H + 1.0;
            let mut x = tx;
            if *warning {
                painter.text(pos2(x, y + 7.0), Align2::LEFT_CENTER, "⚠", font(12.0), ink);
                x += 16.0;
            }
            let g = line_galley(&painter, &[(text, 12.0, ink)], full.right() - 12.0 - x);
            let cut = g.size().x >= full.right() - 12.0 - x - 1.0;
            let rc = Rect::from_min_size(pos2(x, y), g.size());
            painter.galley(rc.min, g, ink);
            if cut {
                ui.interact(
                    rc,
                    Id::unique(("calm-complete-note", self.id)),
                    Sense::hover(),
                )
                .on_hover_text(text);
            }
        }

        // ⋯: Open with..., Snooze, Don't show this dialog again (a menu window of its own: the
        // card is too small to hold it).
        let menu_key = Id::unique(("calm-complete-menu", self.id));
        let mut menu_open = ui.data(|d| d.get_temp::<bool>(menu_key).unwrap_or(false));
        if more.clicked() {
            menu_open = !menu_open;
        }
        let mut chose = None;
        if menu_open {
            use crate::chrome::{MenuEntry, PopupResult, label};
            let tr = |s: &str| label(&crate::i18n::t(s).replace('&', "&&"));
            let snooze = crate::finish::SnoozeFor::LABELS
                .iter()
                .enumerate()
                .map(|(i, s)| MenuEntry::Item(tr(s), More::Snooze(i), true, false))
                .collect();
            let entries = vec![
                MenuEntry::Item(tr("Open with..."), More::OpenWith, true, false),
                MenuEntry::Sep,
                MenuEntry::Sub(tr("Snooze"), true, snooze),
                MenuEntry::Item(
                    tr("Don't show this dialog again"),
                    More::DontShow,
                    true,
                    self.dont_show,
                ),
            ];
            match crate::chrome::popup(
                ui.ctx(),
                crate::chrome::MenuKind::Context,
                &format!("calm-complete-menu-{}", self.id),
                more_rc.left_bottom() + vec2(0.0, 4.0),
                &entries,
                &|_| None,
            ) {
                PopupResult::Chosen(c) => {
                    menu_open = false;
                    chose = Some(c);
                }
                PopupResult::Dismissed => menu_open = false,
                PopupResult::Open | PopupResult::Neighbor(_) => {}
            }
            crate::winui::take_key(ui, egui::Key::Enter);
        }
        ui.data_mut(|d| d.insert_temp(menu_key, menu_open));

        // Open: the file looked for and handed to its program off the window's thread (#743);
        // the card closes once it opened, and stays (for the folder) when it didn't.
        let opened = self.opening.as_ref().and_then(|a| a.answer(&self.path));
        if opened.is_some() {
            self.opening = None;
        }
        if (open.clicked() || (!menu_open && crate::winui::enter_pressed(ui)))
            && self.opening.is_none()
        {
            let opening = crate::launch::Asked::default();
            let moved_away = self.moved_away;
            let _ = opening.get(
                &self.path,
                std::time::Duration::MAX,
                std::time::Duration::ZERO,
                Some(ui.ctx()),
                move |p| open_download_now(p, moved_away),
            );
            self.opening = Some(opening);
        }
        match chose {
            Some(More::Snooze(i)) => self.snooze = Some(crate::finish::SnoozeFor::ALL[i]),
            Some(More::DontShow) => {
                self.dont_show = true;
                return Outcome::Done(());
            }
            Some(More::OpenWith) => {
                open_download_with(&self.path, self.moved_away);
                return Outcome::Done(());
            }
            None => {}
        }
        if opened == Some(true) || self.snooze.is_some() {
            Outcome::Done(())
        } else if folder.clicked() {
            show_download_in_folder(&self.path, self.moved_away);
            Outcome::Done(())
        } else if !menu_open && crate::winui::escape_pressed(ui) {
            Outcome::Done(())
        } else {
            Outcome::Open
        }
    }
}

/// A button of the card (`.toast button`): a label or an icon on a grey wash.
fn toast_button(
    ui: &mut Ui,
    p: &Pal,
    rc: Rect,
    label: Option<&str>,
    icon: Option<(&str, &str)>,
    enabled: bool,
    salt: impl std::hash::Hash + std::fmt::Debug,
) -> egui::Response {
    let resp = ui.interact(
        rc,
        Id::unique(("calm-complete-button", salt)),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let painter = ui.painter();
    let wash = if enabled && resp.is_pointer_button_down_on() {
        0.30
    } else if enabled && resp.hovered() {
        0.26
    } else {
        0.18
    };
    painter.rect_filled(
        rc,
        CornerRadius::same(9),
        alpha(Color32::from_gray(127), wash),
    );
    let ink = if enabled { p.island_ink } else { p.island_ink2 };
    if let Some(l) = label {
        painter.text(rc.center(), Align2::CENTER_CENTER, l, bold(13.0), ink);
    }
    if let Some((name, body)) = icon {
        paint_icon(
            ui,
            painter,
            name,
            body,
            ink,
            Rect::from_center_size(rc.center(), vec2(16.0, 16.0)),
            1.9,
        );
    }
    if resp.has_focus() {
        painter.rect_stroke(
            rc.expand(2.0),
            CornerRadius::same(11),
            Stroke::new(2.0, p.accent),
            StrokeKind::Outside,
        );
    }
    resp
}

/// The cards on screen, from the lowest up: (download, the pass it was last drawn in, its
/// height). A card not drawn for a couple of passes (closed, or waiting for a full-screen app
/// to end) leaves its place to the next.
type Slots = Vec<(u64, u64, f32)>;

fn slots_key() -> Id {
    Id::unique("calm-complete-slots")
}

/// How far up from the lowest place card `id` sits: the heights of the cards under it, and a
/// gap after each.
fn stack_offset(ctx: &egui::Context, id: u64, h: f32) -> f32 {
    let pass = ctx.cumulative_pass_nr();
    let mut slots: Slots = ctx.data(|d| d.get_temp(slots_key())).unwrap_or_default();
    slots.retain(|s| s.1 + 2 >= pass || s.0 == id);
    let at = match slots.iter().position(|s| s.0 == id) {
        Some(i) => {
            slots[i].1 = pass;
            slots[i].2 = h;
            i
        }
        None => {
            slots.push((id, pass, h));
            slots.len() - 1
        }
    };
    let below = slots[..at].iter().map(|s| s.2 + 10.0).sum();
    ctx.data_mut(|d| d.insert_temp(slots_key(), slots));
    below
}

/// Card `id` closed: its place is free.
fn leave_stack(ctx: &egui::Context, id: u64) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Slots>(slots_key())
            .retain(|s| s.0 != id)
    });
}

/// Where a card opens: inside the main window's bottom-right corner, as the prototype's toast,
/// over the cards already there; kept until `forget_place` (so it can be moved).
fn toast_place(ctx: &egui::Context, key: Id, size: [f32; 2], up: f32) -> Option<egui::Pos2> {
    let zoom = ctx.zoom_factor();
    if let Some((at, z)) = ctx.data(|d| d.get_temp::<(egui::Pos2, f32)>(key))
        && z == zoom
    {
        return Some(at);
    }
    let main = main_rect(ctx)?;
    let mut at = pos2(
        main.right() - MARGIN.0 - size[0],
        main.bottom() - MARGIN.1 - size[1] - up,
    )
    .round();
    if let Some(area) = crate::scale::work_area(ctx, main.center()) {
        at = crate::scale::keep_inside(at, vec2(size[0], size[1]), area).round();
    }
    ctx.data_mut(|d| d.insert_temp(key, (at, zoom)));
    Some(at)
}
