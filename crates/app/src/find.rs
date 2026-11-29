//! Downloads → Find (Ctrl-F) / Find Next (F3): IDM's "Find file" dialog
//! (notes/ui-spec/scheduler-and-misc.md §4).

use egui::vec2;

use crate::dialogs::{Outcome, window};
use crate::model::Item;
use crate::winui::{self, ButtonKind, LIGHT_BG, LIGHT_TEXT, r, text};

/// What to look for, kept for Find Next.
#[derive(Clone, Debug)]
pub struct Query {
    pub text: String,
    pub name: bool,
    pub description: bool,
    pub site: bool,
    pub case: bool,
    pub whole: bool,
}

impl Default for Query {
    fn default() -> Self {
        Query {
            text: String::new(),
            name: true,
            description: false,
            site: false,
            case: false,
            whole: false,
        }
    }
}

impl Query {
    /// Whether the download matches in one of the chosen fields.
    pub fn matches(&self, item: &Item) -> bool {
        let wanted = self.text.trim();
        if wanted.is_empty() {
            return false;
        }
        let hit = |field: &str| {
            let (field, wanted) = if self.case {
                (field.to_owned(), wanted.to_owned())
            } else {
                (field.to_lowercase(), wanted.to_lowercase())
            };
            if self.whole {
                field == wanted
            } else {
                field.contains(&wanted)
            }
        };
        let site = || {
            let ctx = &item.context;
            [
                Some(item.url.as_str()),
                item.url.host_str(),
                // The page the download was started from, as the checkbox says ("Parent web
                // page"): the item's own page, and the referrers it was sent with.
                item.web_page(),
                item.page.as_deref(),
                ctx.referer.as_deref(),
            ]
            .into_iter()
            .flatten()
            .any(hit)
        };
        (self.name && hit(&item.file_name))
            || (self.description && hit(&item.description))
            || (self.site && site())
    }

    /// The next match after `after` in `ids` (wrapping round), else None.
    pub fn next(&self, ids: &[u64], items: &[Item], after: Option<u64>) -> Option<u64> {
        let start = after
            .and_then(|a| ids.iter().position(|id| *id == a))
            .map_or(0, |p| p + 1);
        (0..ids.len())
            .map(|k| ids[(start + k) % ids.len()])
            .find(|id| items.iter().any(|i| i.id == *id && self.matches(i)))
    }
}

pub struct Find {
    pub query: Query,
    focused: bool,
    /// The Calm layout merged the window's title bar into its page (macOS).
    merged: bool,
}

impl Find {
    pub fn new(last: Option<&Query>) -> Self {
        Find {
            query: last.cloned().unwrap_or_default(),
            focused: false,
            merged: false,
        }
    }

    /// `Done` on Find.
    pub fn show(&mut self, ctx: &egui::Context) -> Outcome<()> {
        if crate::dialogs::calm() {
            return self.calm_show(ctx);
        }
        crate::calm_win::leave(crate::i18n::t("Find file"), &mut self.merged);
        window(
            ctx,
            "find",
            "Find file",
            [345.0, 241.0],
            false,
            LIGHT_BG(),
            |ui, o| {
                let p = ui.painter().clone();
                let q = &mut self.query;
                text(
                    &p,
                    o.x + 11.0,
                    o.y + 21.0,
                    crate::i18n::t("Find:"),
                    LIGHT_TEXT(),
                );
                let edit =
                    winui::edit_light(ui, r(o, 11.0, 31.0, 324.0, 23.0), &mut q.text, true, false);
                if !self.focused {
                    edit.request_focus();
                    self.focused = true;
                }
                winui::checkbox_light(
                    ui,
                    o + vec2(11.0, 60.0),
                    &mut q.name,
                    "File name or part of the name",
                    true,
                );
                winui::checkbox_light(
                    ui,
                    o + vec2(11.0, 82.0),
                    &mut q.description,
                    "Description or part of the description",
                    true,
                );
                winui::checkbox_light(
                    ui,
                    o + vec2(11.0, 104.0),
                    &mut q.site,
                    "Site name/Download link/Parent web page/Referer",
                    true,
                );
                winui::etched_h(&p, o.x + 11.0, o.y + 143.0, 324.0);
                winui::checkbox_light(ui, o + vec2(23.0, 159.0), &mut q.case, "Match case", true);
                winui::checkbox_light(
                    ui,
                    o + vec2(23.0, 180.0),
                    &mut q.whole,
                    "Match whole string only",
                    true,
                );
                let can = !q.text.trim().is_empty() && (q.name || q.description || q.site);
                // As wide as its label in this language (#192), short of Cancel.
                let (find_x, find_w) =
                    winui::button_around(&ui.painter().clone(), "Find", 73.0, 73.0, 11.0, 190.0);
                let find = winui::button_light(
                    ui,
                    r(o, find_x, 207.0, find_w, 21.0),
                    // i18n: verb: button that starts the search
                    "Find",
                    if can {
                        ButtonKind::Default
                    } else {
                        ButtonKind::Disabled
                    },
                    false,
                );
                let find = winui::why_disabled(
                    find,
                    !can,
                    // i18n: tooltip of the greyed Find button
                    "Type what to find, and tick at least one place to look",
                )
                .clicked();
                let cancel = winui::button_light(
                    ui,
                    r(o, 198.0, 207.0, 73.0, 21.0),
                    "Cancel",
                    ButtonKind::Normal,
                    false,
                )
                .clicked();
                if cancel || winui::escape_pressed(ui) {
                    Outcome::Closed
                } else if can && (find || winui::enter_pressed(ui)) {
                    Outcome::Done(())
                } else {
                    Outcome::Open
                }
            },
        )
    }
}

impl Find {
    /// The window in the Calm layout (View → Interface → Calm): what to find, where to look and
    /// how, Cancel and Find at the bottom right.
    fn calm_show(&mut self, ctx: &egui::Context) -> Outcome<()> {
        use crate::calm_sheet::{self as sheet, Btn};
        use egui::{Id, pos2};
        const SIZE: [f32; 2] = [440.0, 352.0];
        let p = crate::app::calm::pal();
        window(ctx, "find", "Find file", SIZE, false, p.bg, |ui, o| {
            let full = crate::calm_win::page(
                ui,
                &p,
                crate::i18n::t("Find file"),
                o,
                SIZE,
                &mut self.merged,
                sheet::Tile::Icon("search", crate::app::calm::ic::SEARCH),
                crate::i18n::t("Find file"),
                &[(crate::i18n::t("Find a download"), p.ink2)],
                "find",
            );
            let (x0, x1) = (full.left() + sheet::PAD, full.right() - sheet::PAD);
            let q = &mut self.query;
            let mut y = full.top() + sheet::HEAD_H + 8.0;
            let edit = sheet::input(
                ui,
                &p,
                egui::Rect::from_min_max(pos2(x0, y), pos2(x1, y + 30.0)),
                &mut q.text,
                true,
                false,
                false,
                None,
                Id::unique("find-calm-text"),
                crate::i18n::t("Find:"),
            );
            if !self.focused {
                edit.request_focus();
                self.focused = true;
            }
            y += 46.0;
            let rows: [(&mut bool, &str, &str); 3] = [
                (
                    &mut q.name,
                    crate::i18n::t("File name or part of the name"),
                    "name",
                ),
                (
                    &mut q.description,
                    crate::i18n::t("Description or part of the description"),
                    "description",
                ),
                (
                    &mut q.site,
                    crate::i18n::t("Site name/Download link/Parent web page/Referer"),
                    "site",
                ),
            ];
            for (on, label, k) in rows {
                sheet::check_row(
                    ui,
                    &p,
                    pos2(x0, y),
                    on,
                    label,
                    true,
                    x1,
                    Id::unique(("find-calm", k)),
                );
                y += 28.0;
            }
            y += 8.0;
            ui.painter()
                .hline(x0..=x1, y, egui::Stroke::new(1.0, p.line));
            y += 16.0;
            sheet::check_row(
                ui,
                &p,
                pos2(x0, y),
                &mut q.case,
                crate::i18n::t("Match case"),
                true,
                x1,
                Id::unique("find-calm-case"),
            );
            y += 28.0;
            sheet::check_row(
                ui,
                &p,
                pos2(x0, y),
                &mut q.whole,
                crate::i18n::t("Match whole string only"),
                true,
                x1,
                Id::unique("find-calm-whole"),
            );
            let can = !q.text.trim().is_empty() && (q.name || q.description || q.site);
            let top = sheet::footer(ui, &p, full);
            let (b, _) = sheet::buttons_right(
                ui,
                &p,
                x1,
                top,
                &[
                    (crate::i18n::t("Find"), Btn::Primary, can),
                    (crate::i18n::t("Cancel"), Btn::Ghost, true),
                ],
                "find-calm",
            );
            crate::calm_win::why(
                ui,
                &p,
                &b[0],
                !can,
                "Type what to find, and tick at least one place to look",
            );
            if b[1].clicked() || winui::escape_pressed(ui) {
                Outcome::Closed
            } else if can && (b[0].clicked() || winui::enter_pressed(ui)) {
                Outcome::Done(())
            } else {
                Outcome::Open
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u64, name: &str, description: &str) -> Item {
        let mut i = Item::new(
            id,
            url::Url::parse(&format!("https://files.example.com/{name}")).unwrap(),
            std::path::PathBuf::from(name),
            crate::model::Category::General,
        );
        i.description = description.into();
        i
    }

    #[test]
    fn finds_in_the_chosen_fields_and_wraps_round() {
        let items = vec![
            item(1, "setup.exe", ""),
            item(2, "Movie.mkv", "holiday"),
            item(3, "setup2.exe", ""),
        ];
        let ids = [1, 2, 3];
        let q = Query {
            text: "setup".into(),
            ..Query::default()
        };
        assert_eq!(q.next(&ids, &items, None), Some(1));
        assert_eq!(q.next(&ids, &items, Some(1)), Some(3));
        assert_eq!(q.next(&ids, &items, Some(3)), Some(1), "wraps round");
        let q = Query {
            text: "HOLIDAY".into(),
            name: false,
            description: true,
            ..Query::default()
        };
        assert_eq!(q.next(&ids, &items, None), Some(2));
        let q = Query { case: true, ..q };
        assert_eq!(q.next(&ids, &items, None), None, "match case");
        let q = Query {
            text: "files.example.com".into(),
            name: false,
            site: true,
            whole: true,
            ..Query::default()
        };
        assert!(
            q.next(&ids, &items, None).is_some(),
            "the host as a whole string"
        );
        // The parent web page, which only the item has (not its URL or referrer).
        let mut page = item(4, "clip.mp4", "");
        page.page = Some("https://site.example/watch/42".into());
        let items = [page];
        let q = Query {
            text: "watch/42".into(),
            name: false,
            site: true,
            ..Query::default()
        };
        assert_eq!(q.next(&[4], &items, None), Some(4), "the parent web page");
    }
}
