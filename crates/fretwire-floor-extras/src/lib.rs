//! Global Settings that **custom Helix Floor firmware** adds, kept out of fretwire's stock tables.
//!
//! A Floor running an HX Unbound-style custom 3.80 build with the Key Listen additions has
//! `Key Listen Output` on id 74 and Headphones Monitor values 4-7. Line 6's firmware has neither
//! (stock 3.80 answers id 74 too, unlabelled and unused), and nothing on the wire says which
//! firmware a unit runs, so the owner of such a unit says so: with `FRETWIRE_FLOOR_EXTRAS=1` set,
//! an app built with this crate calls [`install`] at startup and every Floor gets [`table`] in
//! place of the stock one, through `fretwire_protocol::settings::register`.

use fretwire_protocol::PID_HELIX_FLOOR;
use fretwire_protocol::settings::{
    FLOOR, FLOOR_GROUPS, FLOOR_MENU_ORDER, FLOOR_SETTINGS, Kind, Setting, Table, floor_default_of,
    floor_range_of, register,
};

/// The variable that turns the add-on on: `1`, `true` or `yes`.
pub const ENV: &str = "FRETWIRE_FLOOR_EXTRAS";

/// Register [`table`] for the Helix Floor if [`ENV`] asks for it. Returns whether it did.
pub fn install() -> bool {
    let on = matches!(
        std::env::var(ENV).as_deref(),
        Ok("1") | Ok("true") | Ok("yes")
    );
    if on {
        install_now();
        tracing::info!(
            "{ENV} is set: Helix Floor settings use the {} table",
            table().family
        );
    }
    on
}

/// Register [`table`] for the Helix Floor whatever the environment says.
pub fn install_now() {
    register(PID_HELIX_FLOOR, table());
}

/// The Floor table plus the settings a **Key Listen custom-firmware build** (GK31 and later) adds:
/// `Key Listen Output` on id 74 (Ins/Outs page 3, knob 5, where Digital Output was — that and the
/// rest of the page move one knob on), and Headphones Monitor values 4-7, which add FX Return 3/4
/// to the stock three. Read off the firmware build that adds them, not off Line 6's.
/// The id 74 names are GK33's: the key always plays in the phones too, so each name says so.
pub fn table() -> &'static Table {
    static TABLE: std::sync::OnceLock<Table> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut settings: Vec<Setting> = FLOOR_SETTINGS.to_vec();
        for s in settings.iter_mut() {
            if s.id == 158 {
                s.kind = Kind::Choice(&[
                    (1, "Multi"),
                    (2, "1/4\""),
                    (3, "XLR"),
                    (4, "Multi+Ret 3/4"),
                    (5, "1/4\"+Ret 3/4"),
                    (6, "XLR+Ret 3/4"),
                    (7, "Return 3/4"),
                ]);
            }
        }
        let at = settings.partition_point(|s| s.id < 74);
        settings.insert(
            at,
            Setting {
                id: 74,
                name: "Key Listen Output",
                group: "Ins/Outs",
                kind: Kind::Choice(&[
                    (1, "Phones"),
                    (2, "Phones + 1/4\""),
                    (3, "Phones + XLR"),
                    (4, "Phones + Digital"),
                ]),
            },
        );
        // Ins/Outs page 3 becomes Re-amp 7, Re-amp 8, Volume Knob, Headphones, Key Listen Output,
        // Digital Output; page 4 Digital Out Level, Sample Rate.
        let mut order: Vec<i64> = Vec::with_capacity(FLOOR_MENU_ORDER.len() + 1);
        for &id in FLOOR_MENU_ORDER {
            match id {
                6 => order.extend([74, 6]),
                164 => {}
                7 => order.extend([164, 7]),
                _ => order.push(id),
            }
        }
        Table::new(
            "Helix Floor (Key Listen firmware)",
            Box::leak(settings.into_boxed_slice()),
            Box::leak(order.into_boxed_slice()),
            FLOOR_GROUPS,
            // Same BPM and tempo-scope ids as the stock Floor table.
            FLOOR.tempo,
            FLOOR.tempo_scope,
            FLOOR.tempo_global,
            |id| {
                if id == 74 {
                    Some(1.0)
                } else {
                    floor_default_of(id)
                }
            },
            floor_range_of,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fretwire_protocol::settings::{is_writable_anywhere, table_for};

    /// The custom-firmware table: one more id, the GK31 page layout, three more monitor values,
    /// and still every contract the stock table keeps.
    #[test]
    fn the_key_listen_table_extends_the_floors() {
        let t = table();
        assert_eq!(t.settings.len(), FLOOR_SETTINGS.len() + 1);
        let ids: Vec<i64> = t.settings.iter().map(|s| s.id).collect();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        assert_eq!(ids, sorted);
        assert_eq!(t.by_id(74).unwrap().name, "Key Listen Output");
        assert_eq!(t.default_of(74), Some(1.0));
        let Kind::Choice(listen) = t.by_id(74).unwrap().kind else {
            panic!()
        };
        assert_eq!(listen.last(), Some(&(4, "Phones + Digital")));
        let Kind::Choice(vs) = t.by_id(158).unwrap().kind else {
            panic!()
        };
        assert_eq!(vs.last(), Some(&(7, "Return 3/4")));
        let page3 = [160, 161, 156, 158, 74, 6];
        let at = t.menu_order.iter().position(|&i| i == 160).unwrap();
        assert_eq!(&t.menu_order[at..at + 6], &page3);
        assert_eq!(&t.menu_order[at + 6..at + 8], &[164, 7]);
        for s in t.settings {
            assert!(FLOOR_GROUPS.contains(&s.group), "{}", s.name);
            assert_eq!(
                t.menu_order.iter().filter(|&&m| m == s.id).count(),
                1,
                "{}",
                s.name
            );
        }
        assert!(!FLOOR.is_writable(74));
        // The toolbar tempo stays on the Floor's own BPM id.
        assert_eq!(t.tempo, Some(16));
        assert_eq!(t.role_of(16), Some("tempo"));
        assert_eq!(t.role_of(15), Some("tempo_global"));
    }

    /// Installed, the table is the Floor's and id 74 passes the write check that runs before the
    /// pedal is known — the one that refused Key Listen Output when the table lived in the stock
    /// crate behind an environment check.
    #[test]
    fn installing_gives_every_floor_the_table() {
        install_now();
        assert_eq!(table_for(PID_HELIX_FLOOR).family, table().family);
        assert!(table_for(PID_HELIX_FLOOR).is_writable(74));
        assert!(is_writable_anywhere(74));
        assert_eq!(
            table_for(fretwire_protocol::PID_HX_STOMP).family,
            fretwire_protocol::settings::STOMP.family
        );
    }
}
