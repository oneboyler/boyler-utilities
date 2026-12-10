//! Order 139: the friend's second report on 1.2.4 - Rocket League + a real DualShock 4: "the layout Steam uses for this game
//! is missing on disk: c:\program files (x86)\..." and an empty "Left stick" window. Steam's PS4 index HAS an entry for the
//! game (its own copy `"autosave" "1"` or a `"template"`) and the file it names is not there. A fake Steam shaped like the
//! Order 137 one (app cache with Rocket League's official DualShock 4 layout downloaded) plus that entry.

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
const AUTOSAVE_ENTRY: &str = "\"controller_config\"\n{\n\t\"252950\"\n\t{\n\t\t\"autosave\"\t\t\"1\"\n\t}\n}\n";
const TEMPLATE_ENTRY: &str = "\"controller_config\"\n{\n\t\"252950\"\n\t{\n\t\t\"template\"\t\t\"controller_ps4_gamepad_fps.vdf\"\n\t}\n}\n";

fn ps4_index() -> PathBuf {
    config().join("configset_controller_ps4.vdf")
}
fn rl_ps4_own() -> PathBuf {
    config().join(r"252950\controller_ps4.vdf")
}
fn rl_ps4_official() -> PathBuf {
    PathBuf::from(STEAM).join(r"steamapps\workshop\content\241100\1700935741\932716421548274678_legacy.bin")
}
fn official_ps4_text() -> String {
    RL_OFFICIAL.replace("\"controller_ps5_edge\"", "\"controller_ps4\"").replace("\"#SettingsController_AutosaveDescription\"", "\"Default Rocket League Controller Bindings.\"")
}

fn official(id: &'static str, t: &'static str, branches: &'static str) -> (&'static str, V) {
    (id, V::B(vec![("controller_type", V::S(t)), ("enabled_branches", V::S(branches))]))
}

/// Rocket League's official layouts as his app cache lists them (Order 137).
fn appinfo() -> Vec<u8> {
    let rl = V::B(vec![
        ("common", V::B(vec![("name", V::S("Rocket League")), ("type", V::S("Game"))])),
        (
            "config",
            V::B(vec![(
                "steamcontrollerconfigdetails",
                V::B(vec![official("1587909035", "controller_generic", "default"), official(RL_PS4_ID, "controller_ps4", "default,devqa,preview")]),
            )]),
        ),
    ]);
    v41(vec![(252950, rl)])
}

/// A DualShock 4 Steam: the PS4 index with Rocket League's entry `index`, the file it names NOT on disk, the official
/// DualShock 4 layout downloaded.
fn fake_with(index: &str) -> FakeSteam {
    let f = fake();
    f.put(ps4_index(), index);
    f.put(PathBuf::from(STEAM).join(r"appcache\appinfo.vdf"), appinfo());
    f.put(rl_ps4_official(), official_ps4_text());
    f
}

fn svc(f: FakeSteam) -> ControllerService<FakeSteam> {
    let mut f = f;
    f.active = Some(ACCOUNT.parse().unwrap());
    ControllerService::new(f, BACKUPS).expect("fake Steam found")
}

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

/// (A)/(B): the official layout is shown, Square is set, the files are what Steam would have.
fn missing_file_is_handled_like_no_entry(index: &str) {
    let mut s = svc(fake_with(index));
    assert!(!s.os().exists(&rl_ps4_own()));
    let before = steam_files(&s);
    let o = s.open("252950", DS4).unwrap_or_else(|e| panic!("the official layout is shown, not: {e}"));
    assert_eq!(o.path, rl_ps4_official());
    assert_ne!(shape(&s, "252950"), Some(2));

    s.apply("252950", DS4, 0, &square()).unwrap();

    assert_eq!(shape(&s, "252950"), Some(2), "Square is set");
    assert_eq!(s.os().text(ps4_index()).unwrap(), AUTOSAVE_ENTRY, "the entry points at the own copy");
    let own = s.os().text(rl_ps4_own()).unwrap();
    assert!(own.contains(&format!("\"progenitor\"\t\t\"workshop://{RL_PS4_ID}\"")), "own copy made from the official layout");
    assert!(own.contains("\"controller_type\"\t\t\"controller_ps4\""));
    assert_eq!(s.games(DS4).unwrap().iter().find(|g| g.key == "252950").unwrap().source, LayoutSource::Autosave);
    let after = steam_files(&s);
    let changed: Vec<&String> = after.iter().filter(|(k, b)| before.iter().find(|(k2, _)| k2 == k).map(|(_, b2)| b2 != b).unwrap_or(true)).map(|(k, _)| k).collect();
    let want = if index == AUTOSAVE_ENTRY { 1 } else { 2 };
    assert_eq!(changed.len(), want, "only the own copy (+ the index when it named a template): {changed:?}");
    // "Back to how your PC was" = Steam's files exactly as before; undo too
    s.back_to_original("252950", DS4).unwrap();
    assert_eq!(steam_files(&s), before);
    s.undo().unwrap();
    assert_eq!(shape(&s, "252950"), Some(2));
    s.undo().unwrap();
    assert_eq!(steam_files(&s), before);
}

#[test]
fn a_autosave_entry_whose_file_is_missing_shows_the_official_layout() {
    missing_file_is_handled_like_no_entry(AUTOSAVE_ENTRY);
}

#[test]
fn b_template_entry_whose_file_is_missing_shows_the_official_layout() {
    missing_file_is_handled_like_no_entry(TEMPLATE_ENTRY);
}

#[test]
fn c_missing_file_and_no_sure_official_layout_says_change_it_once_in_steam() {
    for index in [AUTOSAVE_ENTRY, TEMPLATE_ENTRY] {
        let f = fake_with(index);
        f.files.lock().unwrap().retain(|k, _| !k.contains("1700935741"));
        let mut s = svc(f);
        let e = s.apply("252950", DS4, 0, &square()).unwrap_err();
        assert!(matches!(e, Error::NoLayoutFile(_)), "{e:?}");
        assert!(e.to_string().contains("change it once in Steam"), "{e}");
        assert!(s.os().writes().is_empty(), "nothing written: {:?}", s.os().writes());
    }
}

#[test]
fn d_own_copy_removed_after_the_apps_write_is_noticed() {
    let mut s = svc(fake_with(AUTOSAVE_ENTRY));
    s.apply("252950", DS4, 0, &square()).unwrap();
    assert!(s.changes_in_place("252950", DS4, 0, &[square()]).unwrap());
    // Steam (its Cloud?) removes the own copy again
    s.os().files.lock().unwrap().retain(|k, _| !k.ends_with(r"252950\controller_ps4.vdf"));
    assert!(!s.changes_in_place("252950", DS4, 0, &[square()]).unwrap(), "the change is not in place any more");
    let gone = s.own_copy_gone("252950", DS4).unwrap();
    assert!(gone.is_some(), "the file the app wrote is gone");
    // the index no longer points at it (Steam put the template back)
    let mut s = svc(fake_with(AUTOSAVE_ENTRY));
    s.apply("252950", DS4, 0, &square()).unwrap();
    s.os().put(ps4_index(), TEMPLATE_ENTRY);
    assert!(s.own_copy_gone("252950", DS4).unwrap().is_some(), "the index no longer points at the own copy");
    // nothing gone: None
    let mut s = svc(fake_with(AUTOSAVE_ENTRY));
    s.apply("252950", DS4, 0, &square()).unwrap();
    assert_eq!(s.own_copy_gone("252950", DS4).unwrap(), None);
}

#[test]
fn d_a_game_steam_dropped_from_its_index_is_still_noticed() {
    // review: an entry of a game that is not installed ("Steam app N"): once Steam drops the entry it is in no list
    let idx = "\"controller_config\"\n{\n\t\"999999\"\n\t{\n\t\t\"autosave\"\t\t\"1\"\n\t}\n}\n";
    let f = fake_with(idx);
    f.put(config().join(r"999999\controller_ps4.vdf"), official_ps4_text());
    let mut s = svc(f);
    s.apply("999999", DS4, 0, &square()).unwrap();
    assert_eq!(s.own_copy_gone("999999", DS4).unwrap(), None);
    s.os().put(ps4_index(), "\"controller_config\"\n{\n}\n");
    assert!(s.game("999999", DS4).is_err(), "in no list any more");
    assert_eq!(s.own_copy_gone("999999", DS4).unwrap(), Some(bu_controller::OwnCopyGone::Index));
    assert!(!s.changes_in_place("999999", DS4, 0, &[square()]).unwrap());
}
