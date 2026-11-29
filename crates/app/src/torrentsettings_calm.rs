//! Torrent settings in the Calm design (View → Interface → Calm): sharing and its limits, the
//! links MDM opens, the network, the upload limit, the blocklist and the public tracker list,
//! as Calm check rows and soft fields with their notes under them, Cancel and OK at the bottom
//! right. The state and what OK gives are the classic window's (`TorrentSettings`).

use egui::{Id, Rect, Stroke, Ui, pos2, vec2};

use super::{Seeding, TorrentChoice, TorrentSettings, ratio_hundredths};
use crate::app::calm::{Pal, ic, pal};
use crate::calm_sheet::{self as sheet, Btn};
use crate::calm_win;
use crate::dialogs::{Outcome, window};
use crate::winui;

const SIZE: [f32; 2] = [540.0, 790.0];
/// A row of a check box alone, and one with a box after it.
const CHECK: f32 = 28.0;
const BOXED: f32 = 36.0;
/// A note's line under its check box.
const NOTE: f32 = 20.0;

/// Where the rows go, from the top down.
struct Rows<'a> {
    p: &'a Pal,
    x0: f32,
    x1: f32,
    y: f32,
}

impl Rows<'_> {
    /// A check box and its caption, `indent` in from the left; its response.
    fn check(
        &mut self,
        ui: &mut Ui,
        on: &mut bool,
        label: &str,
        enabled: bool,
        indent: f32,
        k: &str,
    ) -> egui::Response {
        let r = sheet::check_row(
            ui,
            self.p,
            pos2(self.x0 + indent, self.y + 5.0),
            on,
            label,
            enabled,
            self.x1,
            Id::unique(("torrent-settings-calm", k)),
        );
        self.y += CHECK;
        r
    }

    /// A check box with a box after it at the right (and a unit after the box).
    #[allow(clippy::too_many_arguments)]
    fn check_boxed(
        &mut self,
        ui: &mut Ui,
        on: &mut bool,
        label: &str,
        enabled: bool,
        value: &mut String,
        unit: &str,
        k: &str,
    ) -> egui::Response {
        let bx = self.x1 - 170.0;
        let r = sheet::check_row(
            ui,
            self.p,
            pos2(self.x0 + 25.0, self.y + 7.0),
            on,
            label,
            enabled,
            bx - 8.0,
            Id::unique(("torrent-settings-calm", k)),
        );
        let active = enabled && *on;
        sheet::input(
            ui,
            self.p,
            Rect::from_min_size(pos2(bx, self.y), vec2(80.0, 30.0)),
            value,
            active,
            false,
            false,
            None,
            Id::unique(("torrent-settings-calm-box", k)),
            label,
        );
        if !unit.is_empty() {
            sheet::line(
                ui,
                self.p,
                bx + 88.0,
                self.y + 15.0,
                unit,
                13.0,
                if active { self.p.ink2 } else { self.p.ink3 },
                self.x1 - bx - 88.0,
            );
        }
        self.y += BOXED;
        r
    }

    /// A note under a check box (`indent` in).
    fn note(&mut self, ui: &Ui, text: &str, indent: f32) {
        sheet::line(
            ui,
            self.p,
            self.x0 + indent,
            self.y + NOTE / 2.0 - 4.0,
            text,
            12.0,
            self.p.ink3,
            self.x1 - self.x0 - indent,
        );
        self.y += NOTE;
    }

    fn rule(&mut self, ui: &Ui) {
        self.y += 6.0;
        ui.painter()
            .hline(self.x0..=self.x1, self.y, Stroke::new(1.0, self.p.line));
        self.y += 12.0;
    }

    /// A soft field across the row, `indent` in.
    fn field(
        &mut self,
        ui: &mut Ui,
        value: &mut String,
        enabled: bool,
        indent: f32,
        label: &str,
        k: &str,
    ) {
        sheet::input(
            ui,
            self.p,
            Rect::from_min_max(pos2(self.x0 + indent, self.y), pos2(self.x1, self.y + 30.0)),
            value,
            enabled,
            false,
            false,
            None,
            Id::unique(("torrent-settings-calm-field", k)),
            label,
        );
        self.y += BOXED;
    }
}

impl TorrentSettings {
    pub(super) fn calm_show(&mut self, ctx: &egui::Context) -> Outcome<TorrentChoice> {
        let p = pal();
        window(
            ctx,
            "torrent-settings",
            "Torrent settings",
            SIZE,
            false,
            p.bg,
            |ui, o| self.calm_body(ui, o, &p),
        )
    }

    pub(super) fn leave_calm(&mut self) {
        calm_win::leave(crate::i18n::t("Torrent settings"), &mut self.merged);
    }

    fn calm_body(&mut self, ui: &mut Ui, o: egui::Pos2, p: &Pal) -> Outcome<TorrentChoice> {
        let title = crate::i18n::t("Torrent settings");
        let full = calm_win::page(
            ui,
            p,
            title,
            o,
            SIZE,
            &mut self.merged,
            sheet::Tile::Icon("magnet", ic::MAGNET),
            title,
            &[(crate::i18n::t("Torrents"), p.ink2)],
            "torrent-settings",
        );
        let (x0, x1) = (full.left() + sheet::PAD, full.right() - sheet::PAD);
        let mut r = Rows {
            p,
            x0,
            x1,
            y: full.top() + sheet::HEAD_H + 6.0,
        };
        r.check(
            ui,
            &mut self.share,
            crate::i18n::t("Keep sharing torrents after they finish"),
            true,
            0.0,
            "share",
        );
        r.note(
            ui,
            crate::i18n::t("Off: a finished torrent stops, like any download."),
            25.0,
        );
        let share = self.share;
        r.check_boxed(
            ui,
            &mut self.stop_ratio_on,
            crate::i18n::t("Stop sharing at a share ratio of"),
            share,
            &mut self.stop_ratio,
            "",
            "ratio",
        );
        self.stop_ratio
            .retain(|c| c.is_ascii_digit() || c == '.' || c == ',');
        self.stop_ratio.truncate(6);
        r.check_boxed(
            ui,
            &mut self.stop_min_on,
            crate::i18n::t("Stop sharing after sharing for"),
            share,
            &mut self.stop_min,
            crate::i18n::t("minutes"),
            "minutes",
        );
        self.stop_min.retain(|c| c.is_ascii_digit());
        self.stop_min.truncate(6);
        r.check(
            ui,
            &mut self.assoc,
            crate::i18n::t("Open magnet links and .torrent files with Mister Download Manager"),
            true,
            0.0,
            "assoc",
        );
        r.note(
            ui,
            if cfg!(windows) {
                crate::i18n::t(
                    "For your Windows account only. Another app chosen in \"Open with\" stays first.",
                )
            } else {
                crate::i18n::t("For your account only. Another app set as the default stays first.")
            },
            25.0,
        );
        r.rule(ui);

        // ---- the network ------------------------------------------------------------------
        let n = &mut self.net;
        let port_l = crate::i18n::t("Port:");
        let port_rc = Rect::from_min_size(pos2(x1 - 80.0, r.y), vec2(80.0, 30.0));
        sheet::check_row(
            ui,
            p,
            pos2(x0, r.y + 7.0),
            &mut n.incoming,
            crate::i18n::t("Accept incoming connections"),
            true,
            port_rc.left() - 70.0,
            Id::unique(("torrent-settings-calm", "incoming")),
        );
        sheet::text_right(
            ui.painter(),
            port_rc.left() - 8.0,
            r.y + 15.0,
            port_l,
            13.0,
            if n.incoming { p.ink2 } else { p.ink3 },
        );
        sheet::input(
            ui,
            p,
            port_rc,
            &mut self.port,
            n.incoming,
            false,
            false,
            None,
            Id::unique("torrent-settings-calm-port"),
            port_l,
        );
        self.port.retain(|c| c.is_ascii_digit());
        self.port.truncate(5);
        r.y += BOXED;
        let incoming = n.incoming;
        r.check(
            ui,
            &mut n.upnp,
            crate::i18n::t("Map the port on the router (UPnP)"),
            incoming,
            25.0,
            "upnp",
        );
        // uTP rides on the listening port (see the classic window's note): greyed, it shows
        // what the engine does then (off), and the choice is kept.
        let can_utp = n.incoming && !n.proxy;
        let proxy_on = n.proxy;
        let mut off = false;
        let utp = r.check(
            ui,
            if can_utp { &mut n.utp } else { &mut off },
            crate::i18n::t("Connect over uTP too (UDP)"),
            can_utp,
            25.0,
            "utp",
        );
        if proxy_on {
            calm_win::why(
                ui,
                p,
                &utp,
                true,
                "Off with the proxy: uTP goes over UDP, which a SOCKS5 proxy doesn't carry",
            );
        } else if !incoming {
            calm_win::why(
                ui,
                p,
                &utp,
                true,
                "uTP uses the port for incoming connections: turn on Accept incoming connections",
            );
        } else {
            calm_win::why(
                ui,
                p,
                &utp,
                true,
                "Many peers take only uTP. Without it, MDM can't reach them.",
            );
        }
        r.check(
            ui,
            &mut n.dht,
            crate::i18n::t("Find peers through the DHT"),
            true,
            0.0,
            "dht",
        );
        r.check(
            ui,
            &mut n.lsd,
            crate::i18n::t("Find peers on the local network"),
            true,
            0.0,
            "lsd",
        );
        r.note(
            ui,
            crate::i18n::t("It tells the computers on your network which torrents you have."),
            25.0,
        );
        let can_proxy = self.socks || n.proxy;
        let proxy = r.check(
            ui,
            &mut n.proxy,
            crate::i18n::t("Use the proxy (Options → Proxy / Socks, SOCKS5)"),
            can_proxy,
            0.0,
            "proxy",
        );
        calm_win::why(
            ui,
            p,
            &proxy,
            !can_proxy,
            "Set a SOCKS5 proxy in Options → Proxy / Socks (Manual, Type SOCKS5) first",
        );
        r.note(
            ui,
            crate::i18n::t("With it, incoming connections, the DHT and local peers are off."),
            25.0,
        );
        r.check(
            ui,
            &mut n.stop_idle,
            crate::i18n::t("Stop the torrent engine when no torrent is running"),
            true,
            0.0,
            "idle",
        );
        r.x0 -= 25.0;
        r.check_boxed(
            ui,
            &mut self.upload_on,
            crate::i18n::t("Limit uploading for all torrents to"),
            true,
            &mut self.upload_kb,
            crate::i18n::t("KBytes/sec"),
            "upload",
        );
        r.x0 += 25.0;
        self.upload_kb.retain(|c| c.is_ascii_digit());
        self.upload_kb.truncate(7);
        r.rule(ui);

        // ---- the blocklist and the public tracker list ------------------------------------
        let block_l = crate::i18n::t("Block the addresses in this list (P2P or eMule format):");
        sheet::line(ui, p, x0, r.y + 9.0, block_l, 13.0, p.ink, x1 - x0);
        r.y += 22.0;
        let n = &mut self.net;
        r.field(ui, &mut n.blocklist, true, 0.0, block_l, "blocklist");
        r.y -= 4.0;
        r.note(
            ui,
            crate::i18n::t("Fetched again every 7 days. Changes apply when no torrent is running."),
            0.0,
        );
        let public_l = crate::i18n::t("Add the trackers of this public list to public torrents:");
        r.check(ui, &mut n.public_trackers, public_l, true, 0.0, "public");
        let public = n.public_trackers;
        r.field(
            ui,
            &mut n.public_list,
            public,
            25.0,
            public_l,
            "public-list",
        );
        r.y -= 4.0;
        r.note(
            ui,
            crate::i18n::t("Fetched once a day. Never added to private torrents."),
            25.0,
        );
        r.note(
            ui,
            crate::i18n::t("Turned off, the trackers already added stay."),
            25.0,
        );

        let top = sheet::footer(ui, p, full);
        let (b, _) = sheet::buttons_right(
            ui,
            p,
            x1,
            top,
            &[
                (crate::i18n::t("OK"), Btn::Primary, true),
                (crate::i18n::t("Cancel"), Btn::Ghost, true),
            ],
            "torrent-settings-calm",
        );
        // The extra trackers for new public torrents (#1959): their own small window.
        // i18n: Torrent settings: button opening the Own trackers window
        let own_l = crate::i18n::t("Own trackers...");
        let own_rc = Rect::from_min_size(
            pos2(x0, top),
            vec2(sheet::button_w(ui, own_l), sheet::BTN_H),
        );
        let modal = self.own_trackers.is_some();
        if sheet::button(
            ui,
            p,
            own_rc,
            own_l,
            Btn::Ghost,
            !modal,
            Id::unique("torrent-own-calm"),
        )
        .clicked()
        {
            self.open_own_trackers();
        }
        if modal {
            Outcome::Open
        } else if b[1].clicked() || winui::escape_pressed(ui) {
            Outcome::Closed
        } else if b[0].clicked() || winui::enter_pressed(ui) {
            let mut net = self.net.clone();
            net.port = self.port.parse().unwrap_or(0);
            Outcome::Done(TorrentChoice {
                share: self.share,
                assoc: self.assoc,
                net,
                upload: (self.upload_on, self.upload_kb.parse().unwrap_or(0).max(1)),
                seeding: Seeding {
                    ratio_on: self.stop_ratio_on,
                    ratio: ratio_hundredths(&self.stop_ratio).unwrap_or(200),
                    minutes_on: self.stop_min_on,
                    minutes: self.stop_min.parse().unwrap_or(0).max(1),
                },
            })
        } else {
            Outcome::Open
        }
    }
}
