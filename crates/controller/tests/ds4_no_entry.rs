//! Order 137: a friend's real DualShock 4 - "IT DOESNT RECOGNISE PS4 CONTROLLER FOR SQUARE DEADZONE". A fake Steam shaped
//! like the owner's real one for PS4 (read-only, Dec 9): `configset_controller_ps5.vdf`, `_xboxone`, per-pad
//! `configset_DS4*.vdf` - and NO `configset_controller_ps4.vdf`. Its app cache lists Rocket League's official layouts the
//! way his does (`controller_ps4` 1700935741 on the default branch, `controller_generic` 1587909035).

mod common;

use bu_controller::appinfo::build::{v41, V};
use bu_controller::fake::FakeSteam;
use bu_controller::settings::{Change, StickSetting};
use bu_controller::steam::LayoutSource;
use bu_controller::{ControllerService, Error, PadKind, Side, SteamOs};
use common::*;
use std::path::PathBuf;

const DS4: PadKind = PadKind::DualShock4;
const RL_PS4_ID: &str = "1700935741";

fn ps4_index() -> PathBuf {
    config().join("configset_controller_ps4.vdf")
}
fn rl_ps4_own() -> PathBuf {
    config().join(r"252950\controller_ps4.vdf")
}
fn rl_ps4_official() -> PathBuf {
    PathBuf::from(STEAM).join(r"steamapps\workshop\content\241100\1700935741\932716421548274678_legacy.bin")
}
/// Rocket League's official DualShock 4 layout (the fixture's layout as Steam's workshop file: no `url`, no `progenitor`).
fn official_ps4_text() -> String {
    RL_OFFICIAL.replace("\"controller_ps5_edge\"", "\"controller_ps4\"").replace("\"#SettingsController_AutosaveDescription\"", "\"Default Rocket League Controller Bindings.\"")
}

fn official(id: &'static str, t: &'static str, branches: &'static str) -> (&'static str, V) {
    (id, V::B(vec![("controller_type", V::S(t)), ("enabled_branches", V::S(branches))]))
}

fn appinfo() -> Vec<u8> {
    let rl = V::B(vec![
        ("common", V::B(vec![("name", V::S("Rocket League")), ("type", V::S("Game"))])),
        (
            "config",
            V::B(vec![
                ("steamcontrollertemplateindex", V::I(1)),
                (
                    "steamcontrollerconfigdetails",
                    V::B(vec![
                        official("1587909035", "controller_generic", "default"),
                        official("1587916813", "controller_ps4", ""),
                        official(RL_PS4_ID, "controller_ps4", "default,devqa,preview"),
                        official("1700934224", "controller_xboxone", "default,devqa,preview"),
                    ]),
                ),
            ]),
        ),
    ]);
    let yakuza = V::B(vec![("common", V::B(vec![("type", V::S("Game"))])), ("config", V::B(vec![("steamcontrollertemplateindex", V::I(1))]))]);
    let redist = V::B(vec![("common", V::B(vec![("type", V::S("Config"))]))]);
    let tool = V::B(vec![("common", V::B(vec![("type", V::S("Tool"))]))]);
    v41(vec![(228980, redist), (252950, rl), (638970, yakuza), (1070560, tool)])
}

/// His Steam for a DualShock 4: no ps4 index; the app cache; RL's official ps4 layout downloaded; a redistributable and a
/// tool installed too.
pub fn no_ps4_fake() -> FakeSteam {
    let f = fake();
    let s = PathBuf::from(STEAM);
    f.put(config().join("configset_DS4cb99bff5474.vdf"), "\"controller_config\"\n{\n}\n");
    f.put(config().join("configset_controller_xboxone.vdf"), "\"controller_config\"\n{\n\t\"252950\"\n\t{\n\t\t\"autosave\"\t\t\"1\"\n\t}\n}\n");
    f.put(s.join(r"appcache\appinfo.vdf"), appinfo());
    f.put(rl_ps4_official(), official_ps4_text());
    f.put(s.join(r"steamapps\appmanifest_228980.acf"), "\"AppState\"\n{\n\t\"appid\"\t\t\"228980\"\n\t\"name\"\t\t\"Steamworks Common Redistributables\"\n}\n");
    f.put(s.join(r"steamapps\appmanifest_1070560.acf"), "\"AppState\"\n{\n\t\"appid\"\t\t\"1070560\"\n\t\"name\"\t\t\"Steam Linux Runtime\"\n}\n");
    f
}

fn svc(f: FakeSteam) -> ControllerService<FakeSteam> {
    let mut f = f;
    f.active = Some(ACCOUNT.parse().unwrap());
    ControllerService::new(f, BACKUPS).expect("fake Steam found")
}

fn no_ps4() -> ControllerService<FakeSteam> {
    svc(no_ps4_fake())
}

/// Every file of the fake Steam (not the app's backups).
fn steam_files(s: &ControllerService<FakeSteam>) -> Vec<(String, Vec<u8>)> {
    s.os().files.lock().unwrap().iter().filter(|(k, _)| !k.starts_with(r"c:\bu\")).map(|(k, (_, b))| (k.clone(), b.clone())).collect()
}

fn square() -> Change {
    Change::StickSetting { side: Side::Left, setting: StickSetting::DeadZoneShape, value: Some(2) }
}

fn shape(s: &ControllerService<FakeSteam>, key: &str) -> Option<i64> {
    let v = s.view(key, DS4, 0).unwrap();
    v.sticks.iter().find(|st| st.side == Side::Left).and_then(|st| st.settings.iter().find(|(k, _)| *k == StickSetting::DeadZoneShape)).and_then(|(_, v)| *v)
}

#[test]
fn a_dualshock_4_is_a_known_pad() {
    // SDL usb_ids.h: USB_PRODUCT_SONY_DS4 0x05c4, _DS4_SLIM 0x09cc, _DS4_DONGLE 0x0ba0 (USB and Bluetooth report the same ids)
    for pid in [0x05C4, 0x09CC, 0x0BA0] {
        assert_eq!(PadKind::from_ids(0x054C, pid), Some(PadKind::DualShock4), "{pid:04x}");
    }
    assert_eq!(PadKind::DualShock4.layout_type(), "ps4");
}

#[test]
fn ps4_lists_the_installed_games_without_a_ps4_index() {
    let s = no_ps4();
    assert!(!s.os().exists(&ps4_index()));
    let games = s.games(DS4).unwrap();
    let keys: Vec<&str> = games.iter().map(|g| g.key.as_str()).collect();
    assert!(keys.contains(&"252950"), "Rocket League (installed) is listed for a DualShock 4: {keys:?}");
    assert!(keys.contains(&"638970"), "Yakuza 0 (installed, other library) is listed: {keys:?}");
    assert!(keys.iter().any(|k| k.eq_ignore_ascii_case("epic games launcher")), "the shortcut is listed: {keys:?}");
    assert!(!keys.contains(&"228980") && !keys.contains(&"1070560"), "no redistributable / tool: {keys:?}");
    assert_eq!(keys.len(), 3, "{keys:?}");
    let g = |k: &str| games.iter().find(|g| g.key.eq_ignore_ascii_case(k)).unwrap().clone();
    assert_eq!(g("252950").source, LayoutSource::NoEntry(Some(RL_PS4_ID.into())), "RL: Steam's official DualShock 4 layout");
    assert_eq!(g("252950").name, "Rocket League");
    assert_eq!(g("638970").source, LayoutSource::NoEntry(None), "Yakuza: no official layout - not sure");
    assert_eq!(g("epic games launcher").source, LayoutSource::NoEntry(None), "a shortcut: Steam's default not read");
    assert!(g("epic games launcher").shortcut && g("252950").installed);
    // nothing was written by listing
    assert!(s.os().writes().is_empty());
}

#[test]
fn square_dead_zone_on_a_game_without_an_entry_makes_steams_first_save() {
    let mut s = no_ps4();
    let before = steam_files(&s);
    // the page shows Steam's official layout before the change
    assert_eq!(s.open("252950", DS4).unwrap().path, rl_ps4_official());
    assert_ne!(shape(&s, "252950"), Some(2));

    s.apply("252950", DS4, 0, &square()).unwrap();

    assert_eq!(shape(&s, "252950"), Some(2), "Square is set");
    assert_eq!(s.games(DS4).unwrap().iter().find(|g| g.key == "252950").unwrap().source, LayoutSource::Autosave);
    // the index Steam writes on its first save: the game pointed at its own copy
    assert_eq!(s.os().text(ps4_index()).unwrap(), "\"controller_config\"\n{\n\t\"252950\"\n\t{\n\t\t\"autosave\"\t\t\"1\"\n\t}\n}\n");
    // the own copy = Steam's official layout + its `progenitor` + `url` + the one change
    let own = s.os().text(rl_ps4_own()).unwrap();
    let (rem, add) = line_diff(&official_ps4_text(), &own);
    let url = format!("autosave://{}", rl_ps4_own().display()).replace('\\', "\\\\");
    let wanted_new = [format!("\t\"progenitor\"\t\t\"workshop://{RL_PS4_ID}\"\n"), format!("\t\"url\"\t\t\"{url}\"\n")];
    for w in &wanted_new {
        assert!(add.contains(w), "{w:?} not in {add:?}");
    }
    let rest: Vec<&String> = add.iter().filter(|l| !wanted_new.contains(l)).collect();
    assert!(rest.iter().all(|l| l.contains("deadzone_shape")) && !rest.is_empty(), "only the shape besides the header: {rest:?} / removed {rem:?}");
    assert!(rem.iter().all(|l| l.contains("deadzone_shape")), "{rem:?}");
    // every other byte of Steam's files kept
    let after = steam_files(&s);
    let changed: Vec<&String> = after.iter().filter(|(k, b)| before.iter().find(|(k2, _)| k2 == k).map(|(_, b2)| b2 != b).unwrap_or(true)).map(|(k, _)| k).collect();
    assert_eq!(changed.len(), 2, "only the own copy + the index: {changed:?}");
    assert!(before.iter().all(|(k, _)| after.iter().any(|(k2, _)| k2 == k)), "nothing removed");
    // "Steam's layout" goes back to the official one; the file stays the user's own (Steam's choice for the game kept)
    assert!(!s.is_steam_layout("252950", DS4).unwrap());
    s.layout_to_steam("252950", DS4).unwrap();
    assert!(s.is_steam_layout("252950", DS4).unwrap());
    assert_ne!(shape(&s, "252950"), Some(2));
}

#[test]
fn back_to_how_the_pc_was_removes_the_entry_and_the_files() {
    let mut s = no_ps4();
    let before = steam_files(&s);
    s.apply("252950", DS4, 0, &square()).unwrap();
    assert!(s.has_original("252950", DS4));
    assert!(!s.is_original("252950", DS4).unwrap());
    s.back_to_original("252950", DS4).unwrap();
    assert!(!s.os().exists(&rl_ps4_own()), "the own copy is gone");
    assert!(!s.os().exists(&ps4_index()), "the index the app made is gone (there was none)");
    assert_eq!(steam_files(&s), before, "Steam's files exactly as before");
    assert!(s.is_original("252950", DS4).unwrap());
    assert_eq!(s.games(DS4).unwrap().iter().find(|g| g.key == "252950").unwrap().source, LayoutSource::NoEntry(Some(RL_PS4_ID.into())));
    // and the reset itself is one undo step (back to the changed layout)
    s.undo().unwrap();
    assert_eq!(shape(&s, "252950"), Some(2));
}

#[test]
fn undo_of_the_first_change_removes_both_files() {
    let mut s = no_ps4();
    let before = steam_files(&s);
    s.apply("252950", DS4, 0, &square()).unwrap();
    s.undo().unwrap();
    assert_eq!(steam_files(&s), before);
}

#[test]
fn an_existing_ps4_index_keeps_every_other_byte() {
    let f = no_ps4_fake();
    let idx = "\"controller_config\"\n{\n\t\"638970\"\n\t{\n\t\t\"workshop\"\t\t\"1430259572\"\n\t}\n}\n";
    f.put(ps4_index(), idx);
    let mut s = svc(f);
    s.apply("252950", DS4, 0, &square()).unwrap();
    assert_eq!(
        s.os().text(ps4_index()).unwrap(),
        "\"controller_config\"\n{\n\t\"638970\"\n\t{\n\t\t\"workshop\"\t\t\"1430259572\"\n\t}\n\t\"252950\"\n\t{\n\t\t\"autosave\"\t\t\"1\"\n\t}\n}\n"
    );
    s.back_to_original("252950", DS4).unwrap();
    assert_eq!(s.os().text(ps4_index()).unwrap(), idx, "only RL's entry went; the index stays (it was there)");
    assert!(!s.os().exists(&rl_ps4_own()));
}

#[test]
fn where_steams_layout_is_not_sure_the_tab_says_so_and_writes_nothing() {
    let check = |s: &mut ControllerService<FakeSteam>, key: &str| {
        let e = s.apply(key, DS4, 0, &square()).unwrap_err();
        assert!(matches!(e, Error::NoLayoutFile(_)), "{key}: {e:?}");
        assert!(e.to_string().contains("change it once in Steam"), "{e}");
        assert!(s.view(key, DS4, 0).is_err());
        assert!(s.os().writes().is_empty(), "{key}: nothing written: {:?}", s.os().writes());
    };
    let mut s = no_ps4();
    check(&mut s, "638970"); // no official layout listed
    check(&mut s, "epic games launcher"); // a shortcut
    // the official layout not downloaded
    let f = no_ps4_fake();
    f.files.lock().unwrap().retain(|k, _| !k.contains("1700935741"));
    check(&mut svc(f), "252950");
    // the downloaded file is for another pad type
    let f = no_ps4_fake();
    f.put(rl_ps4_official(), RL_OFFICIAL);
    check(&mut svc(f), "252950");
    // the game is on a beta branch (official layouts are per branch)
    let f = no_ps4_fake();
    f.put(PathBuf::from(STEAM).join(r"steamapps\appmanifest_252950.acf"), "\"AppState\"\n{\n\t\"appid\"\t\t\"252950\"\n\t\"name\"\t\t\"Rocket League\"\n\t\"UserConfig\"\n\t{\n\t\t\"BetaKey\"\t\t\"preview\"\n\t}\n}\n");
    let mut s = svc(f);
    assert_eq!(s.games(DS4).unwrap().iter().find(|g| g.key == "252950").unwrap().source, LayoutSource::NoEntry(None));
    check(&mut s, "252950");
    // no app cache at all: the games are listed, nothing is sure
    let f = no_ps4_fake();
    f.files.lock().unwrap().retain(|k, _| !k.ends_with("appinfo.vdf"));
    let mut s = svc(f);
    assert_eq!(s.games(DS4).unwrap().len(), 4, "the redistributable is left out by its id; the tool can't be told apart");
    check(&mut s, "252950");
    // the Edge: Steam's official choice for it is not sure (his Edge got RL's controller_generic layout)
    let s = no_ps4();
    assert!(s.games(PadKind::DualSenseEdge).unwrap().iter().all(|g| !matches!(g.source, LayoutSource::NoEntry(Some(_)))));
}

#[test]
fn games_with_an_entry_come_first_unchanged() {
    let s = no_ps4();
    let ps5 = s.games(PadKind::DualSenseEdge).unwrap();
    // the ps5 index's games first, in its order, as before (the Desktop is left out)
    let keys: Vec<&str> = ps5.iter().map(|g| g.key.as_str()).collect();
    assert_eq!(&keys[..3], ["252950", "638970", "epic games launcher"]);
    assert_eq!(ps5[0].source, LayoutSource::Autosave);
    assert_eq!(keys.len(), 3, "every installed game already has an entry: nothing added twice: {keys:?}");
}

#[test]
fn an_empty_index_steam_made_itself_is_never_taken_for_the_apps() {
    // review: the app made the index, "Back" removed it, then Steam wrote its own empty one
    let mut s = no_ps4();
    s.apply("252950", DS4, 0, &square()).unwrap();
    s.back_to_original("252950", DS4).unwrap();
    s.os().put(ps4_index(), "\"controller_config\"\n{\n}\n");
    assert!(s.is_original("252950", DS4).unwrap(), "an empty index = no index to Steam");
    let _ = s.back_to_original("252950", DS4);
    assert_eq!(s.os().text(ps4_index()).as_deref(), Some("\"controller_config\"\n{\n}\n"), "Steam's own file stays");
}

#[test]
fn back_never_makes_an_index_steam_removed() {
    // review: the index was there before the app's first change, then Steam (its Cloud) removed it
    let f = no_ps4_fake();
    f.put(ps4_index(), "\"controller_config\"\n{\n}\n");
    let mut s = svc(f);
    s.apply("252950", DS4, 0, &square()).unwrap();
    s.os().files.lock().unwrap().retain(|k, _| !k.ends_with("configset_controller_ps4.vdf"));
    s.back_to_original("252950", DS4).unwrap();
    assert!(!s.os().exists(&ps4_index()), "no new empty index");
    assert!(!s.os().exists(&rl_ps4_own()));
}

#[test]
fn a_shortcut_with_a_non_ascii_title_is_listed_once() {
    let f = no_ps4_fake();
    f.put(PathBuf::from(STEAM).join("userdata").join(ACCOUNT).join(r"config\shortcuts.vdf"), shortcuts_bin("CafÉ Racer"));
    // Steam's entry key: lower-case ASCII only (unclear which - both spellings must match the shortcut)
    f.put(ps4_index(), "\"controller_config\"\n{\n\t\"cafÉ racer\"\n\t{\n\t\t\"workshop\"\t\t\"1\"\n\t}\n}\n");
    let s = svc(f);
    let names: Vec<String> = s.games(DS4).unwrap().into_iter().filter(|g| g.shortcut).map(|g| g.name).collect();
    assert_eq!(names, ["CafÉ Racer"]);
}
