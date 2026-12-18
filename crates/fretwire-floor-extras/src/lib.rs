//! Global Settings that **custom Helix Floor firmware** adds, kept out of fretwire's stock tables.
//!
//! The build these describe is HX Unbound **CE1**, a custom build of stock 3.80.0. It adds
//! `Key Listen Output` on id 120, `DSP Meter Blocks` and `DSP Meter Paths` on 74 and 122, and
//! Headphones Monitor values 4-11. Stock 3.80 keeps all three ids as unused, unlabelled settings, and
//! nothing on the wire says which firmware a unit runs, so the owner of such a unit says so: with
//! `FRETWIRE_FLOOR_EXTRAS=1` set, an app built with this crate calls [`install`] at startup and
//! every Floor gets [`table`] in place of the stock one, through
//! `fretwire_protocol::settings::register`.

use fretwire_protocol::PID_HELIX_FLOOR;
use fretwire_protocol::settings::{
    FLOOR, FLOOR_GROUPS, FLOOR_MENU_ORDER, FLOOR_SETTINGS, Kind, Setting, Table, floor_default_of,
    floor_range_of, register,
};

/// The variable that turns the add-on on: `1`, `true` or `yes`.
pub const ENV: &str = "FRETWIRE_FLOOR_EXTRAS";

/// Key Listen Output.
pub const KEY_LISTEN: i64 = 120;
/// DSP Meter Blocks.
pub const DSP_METER_BLOCKS: i64 = 74;
/// DSP Meter Paths.
pub const DSP_METER_PATHS: i64 = 122;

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

/// The Floor table plus what CE1 adds, as its build files name them (the CE1 screen grabs of
/// 2026-12-18 place each one but stepped only the stock settings):
///
/// - `Key Listen Output` (120): Ins/Outs page 3, knob 5, where Digital Output was. That and the
///   rest of the page move one knob on, so page 4 starts with Digital Out Level. The key always
///   plays in the phones too, so each name says so.
/// - Headphones Monitor (158) values 4-11: the stock three plus FX Return 3/4, plus Digital In.
/// - `DSP Meter Blocks` (74) and `DSP Meter Paths` (122): Preferences page 2, knobs 3 and 4.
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
                    (8, "Multi+Digital In"),
                    (9, "1/4\"+Digital In"),
                    (10, "XLR+Digital In"),
                    (11, "Digital In"),
                ]);
            }
        }
        for extra in [
            Setting {
                id: DSP_METER_BLOCKS,
                name: "DSP Meter Blocks",
                group: "Preferences",
                kind: Kind::Choice(&[(0, "On"), (1, "Off")]),
            },
            Setting {
                id: KEY_LISTEN,
                name: "Key Listen Output",
                group: "Ins/Outs",
                kind: Kind::Choice(&[
                    (1, "Phones"),
                    (2, "Phones + 1/4\""),
                    (3, "Phones + XLR"),
                    (4, "Phones + Digital"),
                ]),
            },
            Setting {
                id: DSP_METER_PATHS,
                name: "DSP Meter Paths",
                group: "Preferences",
                kind: Kind::Choice(&[(0, "Off"), (1, "Meters"), (2, "Numbers")]),
            },
        ] {
            let at = settings.partition_point(|s| s.id < extra.id);
            settings.insert(at, extra);
        }
        // Ins/Outs page 3 becomes Re-amp 7, Re-amp 8, Volume Knob, Headphones, Key Listen Output,
        // Digital Output; page 4 Digital Out Level, Sample Rate. Preferences page 2 gains the two
        // meter settings after Link Dual Cabs.
        let mut order: Vec<i64> = Vec::with_capacity(FLOOR_MENU_ORDER.len() + 3);
        for &id in FLOOR_MENU_ORDER {
            match id {
                6 => order.extend([KEY_LISTEN, 6]),
                164 => {}
                7 => order.extend([164, 7]),
                136 => order.extend([136, DSP_METER_BLOCKS, DSP_METER_PATHS]),
                _ => order.push(id),
            }
        }
        Table::new(
            "Helix Floor (CE1 firmware)",
            Box::leak(settings.into_boxed_slice()),
            Box::leak(order.into_boxed_slice()),
            FLOOR_GROUPS,
            // Same tempo ids as the stock Floor table.
            FLOOR.tempo,
            FLOOR.tempo_scope,
            FLOOR.tempo_global,
            |id| match id {
                KEY_LISTEN => Some(1.0),
                DSP_METER_BLOCKS => Some(1.0),
                DSP_METER_PATHS => Some(1.0),
                _ => floor_default_of(id),
            },
            floor_range_of,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fretwire_protocol::settings::{is_writable_anywhere, table_for};

    /// The CE1 table: three more ids, CE1's page layout, eight more monitor values, and still
    /// every contract the stock table keeps.
    #[test]
    fn the_ce1_table_extends_the_floors() {
        let t = table();
        assert_eq!(t.settings.len(), FLOOR_SETTINGS.len() + 3);
        let ids: Vec<i64> = t.settings.iter().map(|s| s.id).collect();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        assert_eq!(ids, sorted);
        assert_eq!(t.by_id(KEY_LISTEN).unwrap().name, "Key Listen Output");
        assert_eq!(t.by_id(DSP_METER_BLOCKS).unwrap().name, "DSP Meter Blocks");
        assert_eq!(t.by_id(DSP_METER_PATHS).unwrap().name, "DSP Meter Paths");
        assert_eq!(t.default_of(KEY_LISTEN), Some(1.0));
        let Kind::Choice(listen) = t.by_id(KEY_LISTEN).unwrap().kind else {
            panic!()
        };
        assert_eq!(listen.last(), Some(&(4, "Phones + Digital")));
        let Kind::Choice(vs) = t.by_id(158).unwrap().kind else {
            panic!()
        };
        assert_eq!(vs.len(), 11);
        assert_eq!(vs.last(), Some(&(11, "Digital In")));
        let page3 = [160, 161, 156, 158, KEY_LISTEN, 6];
        let at = t.menu_order.iter().position(|&i| i == 160).unwrap();
        assert_eq!(&t.menu_order[at..at + 6], &page3);
        assert_eq!(&t.menu_order[at + 6..at + 8], &[164, 7]);
        let prefs2 = [127, 136, DSP_METER_BLOCKS, DSP_METER_PATHS];
        let at = t.menu_order.iter().position(|&i| i == 127).unwrap();
        assert_eq!(&t.menu_order[at..at + 4], &prefs2);
        for s in t.settings {
            assert!(FLOOR_GROUPS.contains(&s.group), "{}", s.name);
            assert_eq!(
                t.menu_order.iter().filter(|&&m| m == s.id).count(),
                1,
                "{}",
                s.name
            );
            let d = t.default_of(s.id).unwrap();
            if let Kind::Choice(vs) = s.kind {
                assert!(vs.iter().any(|(v, _)| *v as f64 == d), "{}", s.name);
            }
        }
        for id in [KEY_LISTEN, DSP_METER_BLOCKS, DSP_METER_PATHS] {
            assert!(!FLOOR.is_writable(id));
        }
        // The toolbar tempo stays on the Floor's own ids.
        assert_eq!(t.tempo, Some(16));
        assert_eq!(t.role_of(16), Some("tempo"));
        assert_eq!(t.role_of(15), Some("tempo_global"));
    }

    /// Installed, the table is the Floor's and the CE1 ids pass the write check that runs before
    /// the pedal is known — the one that refused Key Listen Output when the table lived in the
    /// stock crate behind an environment check.
    #[test]
    fn installing_gives_every_floor_the_table() {
        install_now();
        assert_eq!(table_for(PID_HELIX_FLOOR).family, table().family);
        for id in [KEY_LISTEN, DSP_METER_BLOCKS, DSP_METER_PATHS] {
            assert!(table_for(PID_HELIX_FLOOR).is_writable(id));
            assert!(is_writable_anywhere(id));
        }
        assert_eq!(
            table_for(fretwire_protocol::PID_HX_STOMP).family,
            fretwire_protocol::settings::STOMP.family
        );
    }
}
