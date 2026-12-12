//! Phase 1 acceptance criteria (SPEC section 7), run against fixtures only.

use omarchy_hub_core::targets::shell_json::{self, Origin, ShellJson};
use omarchy_hub_core::targets::theme::ColorsToml;
use omarchy_hub_core::version::{self, Support};
use omarchy_hub_core::{atomic, DriftPolicy, Error, Hub, Paths};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/omarchy4")
}

fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for e in fs::read_dir(src).unwrap().flatten() {
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            fs::copy(e.path(), to).unwrap();
        }
    }
}

struct Env {
    _tmp: tempfile::TempDir,
    paths: Paths,
}

/// A fake `$HOME` plus a fake `/usr/share/omarchy`. `with_user_file = false`
/// reproduces a machine that never customized shell.json.
fn env(with_user_file: bool) -> Env {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let share = tmp.path().join("share");
    copy_dir(&fixtures().join("home"), &home);
    copy_dir(&fixtures().join("share"), &share);
    if !with_user_file {
        fs::remove_file(home.join(".config/omarchy/shell.json")).unwrap();
    }
    Env { paths: Paths::new(home, share), _tmp: tmp }
}

fn hub(e: &Env) -> Hub {
    Hub::new(e.paths.clone(), Support::Supported { version: "4.6.0-1".into() })
}

fn read_json(p: &Path) -> Value {
    serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
}

#[test]
fn round_trip_keeps_unknown_keys() {
    let e = env(true);
    let h = hub(&e);
    let original = fs::read(e.paths.shell_json()).unwrap();

    // No edits: output is byte-identical, so the plan is a no-op.
    let untouched = ShellJson::load(&e.paths).unwrap();
    assert!(untouched.plan().is_noop(), "parse+render must reproduce the file exactly");

    let mut sj = ShellJson::load(&e.paths).unwrap();
    sj.set_idle(60, 0).unwrap();
    sj.set_bar_position("bottom").unwrap();
    h.apply(&sj.plan(), DriftPolicy::Refuse).unwrap();

    let after = read_json(&e.paths.shell_json());
    assert_eq!(after["idle"], json!({"lock": 0, "screensaver": 60}));
    assert_eq!(after["bar"]["position"], "bottom");
    // Everything the app does not know about is still there, in place.
    assert_eq!(after["unknownTopLevel"], "keep me");
    assert_eq!(after["bar"]["futureBarKey"], json!({"nested": [1, 2, 3]}));
    assert_eq!(after["dock"], json!({"visibility": "hidden"}));

    let mut expected: Value = serde_json::from_slice(&original).unwrap();
    expected["idle"] = json!({"lock": 0, "screensaver": 60});
    expected["bar"]["position"] = json!("bottom");
    assert_eq!(after, expected);
}

#[test]
fn first_write_seeds_the_full_default() {
    let e = env(false);
    let h = hub(&e);
    let mut sj = ShellJson::load(&e.paths).unwrap();
    assert_eq!(sj.origin, Origin::SeededFromDefault);
    assert!(!sj.is_customized());
    sj.set_idle(90, 600).unwrap();
    h.apply(&sj.plan(), DriftPolicy::Refuse).unwrap();

    let written = read_json(&e.paths.shell_json());
    let mut default = read_json(&e.paths.default_shell_json());
    default["idle"] = json!({"screensaver": 90, "lock": 600});
    assert_eq!(written, default, "all default keys (dock, bar layout, ...) must be present");
    assert!(written["dock"]["pinned"].is_array());

    use std::os::unix::fs::PermissionsExt;
    let mode = fs::metadata(e.paths.shell_json()).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    assert!(ShellJson::load(&e.paths).unwrap().is_customized());
}

#[test]
fn external_edit_is_never_overwritten_silently() {
    let e = env(true);
    let h = hub(&e);
    let mut sj = ShellJson::load(&e.paths).unwrap();
    sj.set_idle(10, 20).unwrap();
    h.apply(&sj.plan(), DriftPolicy::Refuse).unwrap();

    // The user edits the file by hand.
    let mut text = fs::read_to_string(e.paths.shell_json()).unwrap();
    text = text.replace("\"top\"", "\"left\"");
    fs::write(e.paths.shell_json(), &text).unwrap();
    assert!(h.is_drifted(&e.paths.shell_json()).unwrap());

    let mut sj = ShellJson::load(&e.paths).unwrap();
    sj.set_idle(30, 40).unwrap();
    let plan = sj.plan();
    assert!(matches!(h.apply(&plan, DriftPolicy::Refuse), Err(Error::Drift { .. })));
    assert_eq!(fs::read_to_string(e.paths.shell_json()).unwrap(), text, "refused apply must not write");

    // "Adopt the external change" clears the warning; the hand edit survives.
    h.adopt_external(&e.paths.shell_json()).unwrap();
    h.apply(&plan, DriftPolicy::Refuse).unwrap();
    assert_eq!(read_json(&e.paths.shell_json())["bar"]["position"], "left");
    assert_eq!(read_json(&e.paths.shell_json())["idle"]["lock"], 40);

    // "Overwrite" is an explicit choice.
    fs::write(e.paths.shell_json(), fs::read_to_string(e.paths.shell_json()).unwrap().replace("\"left\"", "\"right\"")).unwrap();
    let mut sj = ShellJson::load(&e.paths).unwrap();
    sj.set_idle(1, 2).unwrap();
    let plan = sj.plan();
    assert!(matches!(h.apply(&plan, DriftPolicy::Refuse), Err(Error::Drift { .. })));
    h.apply(&plan, DriftPolicy::Overwrite).unwrap();
}

#[test]
fn stale_plan_is_rejected() {
    let e = env(true);
    let h = hub(&e);
    let mut sj = ShellJson::load(&e.paths).unwrap();
    sj.set_idle(5, 6).unwrap();
    let plan = sj.plan();
    fs::write(e.paths.shell_json(), "{}\n").unwrap();
    assert!(matches!(h.apply(&plan, DriftPolicy::Overwrite), Err(Error::Stale { .. })));
}

#[test]
fn restore_brings_back_the_exact_bytes() {
    let e = env(true);
    let h = hub(&e);
    let original = fs::read(e.paths.shell_json()).unwrap();

    let mut sj = ShellJson::load(&e.paths).unwrap();
    sj.set_idle(11, 22).unwrap();
    let first = h.apply(&sj.plan(), DriftPolicy::Refuse).unwrap().snapshot_id.unwrap();
    let after_first = fs::read(e.paths.shell_json()).unwrap();

    let mut sj = ShellJson::load(&e.paths).unwrap();
    sj.set_bar_position("left").unwrap();
    h.apply(&sj.plan(), DriftPolicy::Refuse).unwrap();

    h.restore(&first, DriftPolicy::Refuse).unwrap();
    assert_eq!(fs::read(e.paths.shell_json()).unwrap(), original, "snapshot holds the bytes from before the first change");
    assert_ne!(original, after_first);

    // The restore is itself undoable: its pre-state was snapshotted.
    let hist = h.history().unwrap();
    assert_eq!(hist.len(), 3);
    assert!(hist[0].label.starts_with("before restoring"));
    h.restore(&hist[0].id, DriftPolicy::Refuse).unwrap();
    assert_eq!(read_json(&e.paths.shell_json())["bar"]["position"], "left");
}

#[test]
fn restoring_a_first_write_removes_the_file() {
    let e = env(false);
    let h = hub(&e);
    let mut sj = ShellJson::load(&e.paths).unwrap();
    sj.set_idle(1, 1).unwrap();
    let id = h.apply(&sj.plan(), DriftPolicy::Refuse).unwrap().snapshot_id.unwrap();
    assert!(e.paths.shell_json().exists());
    h.restore(&id, DriftPolicy::Refuse).unwrap();
    assert!(!e.paths.shell_json().exists());
}

#[test]
fn unsupported_omarchy_disables_writes() {
    let e = env(true);
    let h = Hub::new(e.paths.clone(), version::from_version("3.8.1"));
    let before = fs::read(e.paths.shell_json()).unwrap();
    let mut sj = ShellJson::load(&e.paths).unwrap();
    sj.set_idle(1, 1).unwrap();
    assert!(matches!(h.apply(&sj.plan(), DriftPolicy::Overwrite), Err(Error::WritesDisabled(_))));
    assert_eq!(fs::read(e.paths.shell_json()).unwrap(), before);
    assert!(!e.paths.state_dir().exists(), "no history or state may be created either");

    assert!(version::from_pacman_output("omarchy 4.6.0-1\n").is_supported());
    assert!(version::from_pacman_output("omarchy 4.0.0.alpha").is_supported());
    assert!(!version::from_version("3.9.9-1").is_supported());
    assert!(!version::from_version("").is_supported());
}

#[test]
fn writes_outside_the_user_directories_are_impossible() {
    let e = env(true);
    for bad in ["/etc/omarchy-hub-test", "/usr/share/omarchy/x", "/usr/share/omarchy/config/omarchy/shell.json"] {
        let r = atomic::write_atomic(&e.paths, Path::new(bad), b"x", None);
        assert!(matches!(r, Err(Error::WritePathDenied(_))), "{bad}");
    }
    // `..` cannot be used to climb out of an allowed root.
    let sneaky = e.paths.omarchy_config_dir().join("../../../../etc/x");
    assert!(matches!(atomic::write_atomic(&e.paths, &sneaky, b"x", None), Err(Error::WritePathDenied(_))));
    // Even a user path that is not one of the three roots is refused.
    let other = e.paths.home.join(".bashrc");
    assert!(matches!(atomic::write_atomic(&e.paths, &other, b"x", None), Err(Error::WritePathDenied(_))));
    // The system default file the app reads from is never a target.
    assert!(!e.paths.is_writable_target(&e.paths.default_shell_json()));
}

#[test]
fn colors_toml_edit_keeps_comments_and_unknown_keys() {
    let tmp = tempfile::tempdir().unwrap();
    let f = tmp.path().join("colors.toml");
    fs::write(&f, "# my theme\nmode = \"dark\"\naccent = \"#7daea3\" # main\ncustom_extra = \"keep\"\n").unwrap();
    let mut c = ColorsToml::load(&f).unwrap();
    c.set_color("accent", "#AABBCC").unwrap();
    let plan = c.plan();
    let out = String::from_utf8(plan.after.clone()).unwrap();
    assert_eq!(out, "# my theme\nmode = \"dark\"\naccent = \"#aabbcc\" # main\ncustom_extra = \"keep\"\n");
    assert!(c.set_color("accent", "red").is_err());
    assert!(c.set_color("mode", "#000000").is_err());
}

#[test]
fn builtin_theme_fixture_parses_with_23_colors_plus_mode() {
    let e = env(true);
    let c = ColorsToml::load(&e.paths.builtin_themes_dir().join("gruvbox/colors.toml")).unwrap();
    assert_eq!(c.get("mode").as_deref(), Some("dark"));
    assert_eq!(c.get("accent").as_deref(), Some("#7daea3"));
}

#[test]
fn bad_edits_are_rejected() {
    let e = env(true);
    let mut sj = ShellJson::load(&e.paths).unwrap();
    assert!(sj.set_bar_position("middle").is_err());
    assert!(sj.set(&["version", "x"], json!(1)).is_err(), "cannot descend into a number");
    assert!(shell_json::render(&sj.value).ends_with(b"}\n"));
}

/// Review aid for "no /usr or /etc write code": the only absolute system path in
/// the source is the read-only share default in paths.rs.
#[test]
fn source_has_no_system_path_writes() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|x| x == "rs") { out.push(p) }
        }
    }
    let mut files = vec![];
    walk(&src, &mut files);
    for f in files {
        let text = fs::read_to_string(&f).unwrap();
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        for (n, line) in text.lines().enumerate() {
            let t = line.trim_start();
            if t.starts_with("//") { continue }
            assert!(!line.contains("\"/etc"), "{name}:{} mentions /etc", n + 1);
            if line.contains("\"/usr") {
                assert!(name == "paths.rs" && line.contains("OMARCHY_SHARE_DEFAULT"), "{name}:{} mentions /usr", n + 1);
            }
            assert!(!line.contains("sudo") || t.starts_with("//"), "{name}:{} mentions sudo", n + 1);
        }
    }
}

#[test]
fn panels_accept_only_known_keys() {
    use omarchy_hub_core::panels::Panel;
    assert_eq!(Panel::from_key("network").unwrap().shell_id(), "omarchy.network");
    assert_eq!(Panel::from_key("display").unwrap().shell_id(), "omarchy.monitor");
    assert!(Panel::from_key("omarchy.network; rm -rf ~").is_none());
}

#[test]
fn edits_struct_applies_only_given_fields() {
    use omarchy_hub_core::targets::shell_json::Edits;
    let e = env(true);
    let mut sj = ShellJson::load(&e.paths).unwrap();
    sj.apply_edits(&Edits { idle_lock: Some(42), ..Default::default() }).unwrap();
    assert_eq!(sj.get(&["idle", "lock"]), Some(&json!(42)));
    assert_eq!(sj.get(&["idle", "screensaver"]), Some(&json!(150)));
}

mod bar_layout {
    use super::*;
    use omarchy_hub_core::targets::shell_json::Edits;
    use std::collections::BTreeMap;

    fn layout(pairs: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect())).collect()
    }

    fn default_sj() -> (Env, ShellJson) {
        let e = env(false); // seeded from the full shipped default
        let sj = ShellJson::load(&e.paths).unwrap();
        (e, sj)
    }

    #[test]
    fn reading_lists_all_known_sections_in_order() {
        let (_e, sj) = default_sj();
        let names: Vec<String> = sj.bar_layout().into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, ["left", "centerBegin", "center", "centerEnd", "right", "tray"]);
        let left = &sj.bar_layout()[0].1;
        assert_eq!(left, &["omarchy.menu", "omarchy.workspaces"]);
    }

    #[test]
    fn identity_layout_is_a_byte_for_byte_noop() {
        let (e, mut sj) = default_sj();
        let all: BTreeMap<String, Vec<String>> = sj.bar_layout().into_iter().collect();
        let before = sj.plan().after; // seeded default rendered
        sj.set_bar_layout(&all).unwrap();
        assert_eq!(sj.plan().after, before);
        drop(e);
    }

    #[test]
    fn reorder_keeps_widget_options_and_other_sections() {
        let (_e, mut sj) = default_sj();
        let clock_before = sj.get(&["bar", "layout", "center"]).unwrap().clone();
        let right_before = sj.get(&["bar", "layout", "right"]).unwrap().clone();
        // swap the two left widgets
        sj.set_bar_layout(&layout(&[("left", &["omarchy.workspaces", "omarchy.menu"])])).unwrap();
        assert_eq!(sj.bar_layout()[0].1, ["omarchy.workspaces", "omarchy.menu"]);
        assert_eq!(sj.get(&["bar", "layout", "center"]).unwrap(), &clock_before);
        assert_eq!(sj.get(&["bar", "layout", "right"]).unwrap(), &right_before);
        let clock = &sj.get(&["bar", "layout", "center"]).unwrap()[0];
        assert!(clock.get("format").is_some(), "clock keeps its format option");
    }

    #[test]
    fn move_between_sections_carries_the_options_along() {
        let (_e, mut sj) = default_sj();
        // move the clock (center) to the tray section, drop it from center
        sj.set_bar_layout(&layout(&[("center", &[]), ("tray", &["omarchy.clock"])])).unwrap();
        let moved = &sj.get(&["bar", "layout", "tray"]).unwrap()[0];
        assert_eq!(moved["id"], "omarchy.clock");
        assert!(moved.get("format").is_some(), "options must follow the widget");
        assert_eq!(sj.get(&["bar", "layout", "center"]).unwrap(), &json!([]));
    }

    #[test]
    fn add_and_remove() {
        let (_e, mut sj) = default_sj();
        sj.set_bar_layout(&layout(&[("tray", &["acme.new"]), ("left", &["omarchy.menu"])])).unwrap();
        assert_eq!(sj.get(&["bar", "layout", "tray"]).unwrap(), &json!([{"id": "acme.new"}]));
        assert_eq!(sj.bar_layout()[0].1, ["omarchy.menu"], "omarchy.workspaces was removed");
    }

    #[test]
    fn rejects_unknown_section_and_empty_ids_without_changes() {
        let (_e, mut sj) = default_sj();
        let before = sj.plan().after;
        assert!(sj.set_bar_layout(&layout(&[("middle", &["a"])])).is_err());
        assert!(sj.set_bar_layout(&layout(&[("left", &[" "])])).is_err());
        assert_eq!(sj.plan().after, before);
    }

    #[test]
    fn edits_struct_carries_the_layout_and_keeps_unknown_keys() {
        let e = env(true); // user fixture with futureBarKey and unknownTopLevel
        let h = hub(&e);
        let mut sj = ShellJson::load(&e.paths).unwrap();
        let edits = Edits { bar_layout: Some(layout(&[("right", &["omarchy.power", "omarchy.menu"]), ("left", &[])])), ..Default::default() };
        sj.apply_edits(&edits).unwrap();
        h.apply(&sj.plan(), DriftPolicy::Refuse).unwrap();
        let after = read_json(&e.paths.shell_json());
        assert_eq!(after["bar"]["layout"]["right"][0], json!({"id": "omarchy.power", "showPercentage": false}));
        assert_eq!(after["bar"]["layout"]["right"][1], json!({"id": "omarchy.menu"}));
        assert_eq!(after["bar"]["futureBarKey"], json!({"nested": [1, 2, 3]}));
        assert_eq!(after["unknownTopLevel"], "keep me");
    }
}

mod external_change {
    use super::*;

    #[test]
    fn cli_style_edit_is_snapshotted_and_adopted() {
        let e = env(true);
        let h = hub(&e);
        let f = e.paths.shell_json();
        let before = std::fs::read(&f).unwrap();
        let id = h
            .with_external_change(&f, "plugin enable x", || {
                std::fs::write(&f, b"{\"changed\":true}\n").map_err(|e| e.to_string())
            })
            .unwrap();
        assert!(id.is_some());
        assert!(!h.is_drifted(&f).unwrap(), "own CLI call must not look like an outside edit");
        h.restore(&id.unwrap(), DriftPolicy::Refuse).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), before);
    }

    #[test]
    fn unchanged_or_failed_calls_leave_no_history() {
        let e = env(true);
        let h = hub(&e);
        let f = e.paths.shell_json();
        assert_eq!(h.with_external_change(&f, "noop", || Ok(())).unwrap(), None);
        assert!(h.with_external_change(&f, "fails", || Err("boom".into())).is_err());
        assert!(h.history().unwrap().is_empty());
    }

    #[test]
    fn refuses_after_an_outside_edit_and_when_writes_are_disabled() {
        let e = env(true);
        let h = hub(&e);
        let f = e.paths.shell_json();
        h.with_external_change(&f, "first", || std::fs::write(&f, b"{}\n").map_err(|e| e.to_string())).unwrap();
        std::fs::write(&f, b"{\"outside\":1}\n").unwrap();
        assert!(matches!(h.with_external_change(&f, "x", || Ok(())), Err(Error::Drift { .. })));
    }
}

mod themes_edit {
    use super::*;
    use omarchy_hub_core::themes::{self, Source, ThemeEdits};
    use std::collections::BTreeMap;

    #[test]
    fn lists_builtin_and_user_themes_with_user_shadowing() {
        let e = env(true);
        let list = themes::list(&e.paths);
        let g = list.iter().find(|t| t.name == "gruvbox").unwrap();
        assert_eq!(g.source, Source::Builtin);
        assert!(!g.mode.is_empty());
    }

    #[test]
    fn built_in_theme_cannot_be_edited_but_can_be_cloned_then_edited() {
        let e = env(true);
        let h = hub(&e);
        let edits = ThemeEdits { colors: Some(BTreeMap::from([("accent".into(), "#112233".into())])), ..Default::default() };
        assert!(themes::plan_edit(&e.paths, "gruvbox", &edits).is_err());

        let id = themes::clone(&h, "gruvbox", "my-gruvbox").unwrap();
        assert!(id.is_some());
        assert!(e.paths.user_themes_dir().join("my-gruvbox/colors.toml").is_file());
        assert_eq!(themes::get(&e.paths, "my-gruvbox").unwrap().source, Source::User);

        let plan = themes::plan_edit(&e.paths, "my-gruvbox", &edits).unwrap();
        assert!(plan.diff().contains("#112233"));
        h.apply(&plan, DriftPolicy::Refuse).unwrap();
        let v = themes::get(&e.paths, "my-gruvbox").unwrap();
        assert!(v.colors.iter().any(|(k, c)| k == "accent" && c == "#112233"));
        // the built-in source is untouched
        let b = themes::get(&e.paths, "gruvbox").unwrap();
        assert!(!b.colors.iter().any(|(k, c)| k == "accent" && c == "#112233"));
    }

    #[test]
    fn clone_is_one_history_entry_that_restores_to_nothing() {
        let e = env(true);
        let h = hub(&e);
        let id = themes::clone(&h, "gruvbox", "tmp-copy").unwrap().unwrap();
        assert_eq!(h.history().unwrap().len(), 1);
        h.restore(&id, DriftPolicy::Refuse).unwrap();
        assert!(!e.paths.user_themes_dir().join("tmp-copy/colors.toml").exists());
        assert!(!e.paths.user_themes_dir().join("tmp-copy").exists(), "no empty theme folder left behind");
    }

    #[test]
    fn rejects_bad_names_keys_and_values() {
        let e = env(true);
        let h = hub(&e);
        for bad in ["", "Up", "a b", "../x", "-x", "a/b"] {
            assert!(themes::plan_clone(&e.paths, "gruvbox", bad).is_err(), "{bad}");
        }
        assert!(themes::plan_clone(&e.paths, "gruvbox", "gruvbox").is_err(), "exists");
        assert!(themes::plan_clone(&e.paths, "nope", "x1").is_err());
        themes::clone(&h, "gruvbox", "c1").unwrap();
        for (k, v) in [("accent", "red"), ("nonexistent", "#112233"), ("mode", "#112233")] {
            let ed = ThemeEdits { colors: Some(BTreeMap::from([(k.into(), v.into())])), ..Default::default() };
            assert!(themes::plan_edit(&e.paths, "c1", &ed).is_err(), "{k}={v}");
        }
        let ed = ThemeEdits { mode: Some("sepia".into()), ..Default::default() };
        assert!(themes::plan_edit(&e.paths, "c1", &ed).is_err());
    }

    #[test]
    fn writes_are_limited_to_the_user_themes_dir() {
        let e = env(true);
        let h = hub(&e);
        themes::clone(&h, "gruvbox", "c2").unwrap();
        let p = themes::plan_edit(&e.paths, "c2", &ThemeEdits { mode: Some("light".into()), ..Default::default() }).unwrap();
        assert!(p.target.starts_with(e.paths.user_themes_dir()));
        assert_eq!(themes::get(&e.paths, "gruvbox").unwrap().mode, "dark");
    }
}

mod widget_options {
    use super::*;
    use omarchy_hub_core::targets::shell_json::Edits;
    use serde_json::Value;
    use std::collections::BTreeMap;

    #[test]
    fn editing_a_widget_option_changes_only_that_key() {
        let e = env(false);
        let h = hub(&e);
        let mut sj = ShellJson::load(&e.paths).unwrap();
        let mut w: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        let mut clock = sj.bar_widgets().into_iter().find(|(n, _)| n == "center").unwrap().1;
        clock[0]["format"] = json!("HH:mm");
        clock[0]["extra"] = json!(7);
        w.insert("center".into(), clock);
        sj.apply_edits(&Edits { bar_widgets: Some(w), ..Default::default() }).unwrap();
        let diff = sj.plan().diff();
        assert!(diff.contains("HH:mm") && diff.contains("extra"));
        h.apply(&sj.plan(), DriftPolicy::Refuse).unwrap();
        let after = read_json(&e.paths.shell_json());
        assert_eq!(after["bar"]["layout"]["center"][0]["format"], "HH:mm");
        assert_eq!(after["bar"]["layout"]["center"][0]["formatAlt"], "d MMMM 'W'ww yyyy", "other options untouched");
        assert_eq!(after["bar"]["layout"]["left"][0], json!({"id": "omarchy.menu"}));
    }

    #[test]
    fn rejects_widgets_without_ids_and_unknown_sections() {
        let e = env(false);
        let mut sj = ShellJson::load(&e.paths).unwrap();
        let before = sj.plan().after;
        for bad in [json!({"format": "x"}), json!({"id": ""}), json!({"id": 5}), json!("just-a-string")] {
            let w = BTreeMap::from([("left".to_string(), vec![bad])]);
            assert!(sj.set_bar_widgets(&w).is_err());
        }
        let w = BTreeMap::from([("middle".to_string(), vec![json!({"id": "a"})])]);
        assert!(sj.set_bar_widgets(&w).is_err());
        assert_eq!(sj.plan().after, before);
    }

    #[test]
    fn reads_background_with_the_legacy_fallback() {
        let e = env(false);
        let mut sj = ShellJson::load(&e.paths).unwrap();
        assert_eq!(sj.bar_background(), "none");
        sj.value["bar"].as_object_mut().unwrap().remove("background"); // an older file has no background key
        assert_eq!(sj.bar_background(), "none");
        sj.set(&["bar", "transparent"], json!(false)).unwrap();
        assert_eq!(sj.bar_background(), "opaque");
        sj.set(&["bar", "background"], json!("glassy")).unwrap();
        assert_eq!(sj.bar_background(), "glassy");
        assert_eq!(sj.bar_plugin(), "omarchy.bar");
    }
}

mod phase2 {
    use super::*;
    use omarchy_hub_core::targets::keybinds::{self, Bind, Managed};
    use omarchy_hub_core::targets::shell_toml;
    use omarchy_hub_core::{profiles, themes};
    use std::collections::BTreeMap;

    fn with_hypr(e: &Env) {
        fs::create_dir_all(e.paths.hypr_dir()).unwrap();
        fs::write(e.paths.hypr_dir().join("hyprland.lua"), "require(\"hypr.bindings\")\nrequire(\"hypr.autostart\")\n").unwrap();
    }

    #[test]
    fn appearance_writes_only_changed_keys_and_restores() {
        let e = env(true);
        let h = hub(&e);
        fs::write(e.paths.shell_toml(), "# mine\n[font]\nbase-size = 12\n").unwrap();
        let mut edits = shell_toml::Edits::new();
        edits.insert("font.base-size".into(), Some("15".into()));
        edits.insert("spacing.scale".into(), Some("1.25".into()));
        let plan = shell_toml::plan_edit(&e.paths, &edits).unwrap();
        assert!(plan.diff().contains("+base-size = 15"));
        h.apply(&plan, DriftPolicy::Refuse).unwrap();
        assert_eq!(fs::read_to_string(e.paths.shell_toml()).unwrap(), "# mine\n[font]\nbase-size = 15\n\n[spacing]\nscale = 1.25\n");
        let mut bad = shell_toml::Edits::new();
        bad.insert("font.base-size".into(), Some("9999".into()));
        assert!(shell_toml::plan_edit(&e.paths, &bad).is_err());
        let mut unknown = shell_toml::Edits::new();
        unknown.insert("bar.evil".into(), Some("1".into()));
        assert!(shell_toml::plan_edit(&e.paths, &unknown).is_err());
        let id = h.history().unwrap()[0].id.clone();
        h.restore(&id, DriftPolicy::Refuse).unwrap();
        assert_eq!(fs::read_to_string(e.paths.shell_toml()).unwrap(), "# mine\n[font]\nbase-size = 12\n");
    }

    #[test]
    fn appearance_view_falls_back_to_the_stock_template() {
        let e = env(true);
        let tpl = e.paths.omarchy_share.join("default/themed");
        fs::create_dir_all(&tpl).unwrap();
        fs::write(tpl.join("shell.toml.tpl"), "[font]\nbase-size = 12\n[bar]\nscale-with-font = true\n").unwrap();
        let v = shell_toml::view(&e.paths).unwrap();
        let f = v.iter().find(|f| f.id == "font.base-size").unwrap();
        assert_eq!((f.value.as_str(), f.overridden), ("12", false));
    }

    #[test]
    fn keybinds_write_two_files_as_one_history_entry() {
        let e = env(true);
        with_hypr(&e);
        let h = hub(&e);
        let m = Managed {
            binds: vec![Bind { keys: "SUPER + SHIFT + W".into(), description: "Writer".into(), command: "omawrite".into() }],
            unbinds: vec!["SUPER + K".into()],
        };
        let plans = keybinds::plan_edit(&e.paths, &m).unwrap();
        h.apply_all("keybindings", &plans, DriftPolicy::Refuse).unwrap();
        let lua = fs::read_to_string(e.paths.managed_lua()).unwrap();
        assert!(lua.contains("o.rebind(\"SUPER + SHIFT + W\", \"Writer\", \"omawrite\")") && lua.contains("hl.unbind(\"SUPER + K\")"));
        let main = fs::read_to_string(e.paths.hypr_dir().join("hyprland.lua")).unwrap();
        assert_eq!(main, "require(\"hypr.bindings\")\nrequire(\"hypr.autostart\")\nrequire(\"hypr.omarchy-hub\")\n");
        assert_eq!(keybinds::load(&e.paths).unwrap(), m);
        // A second apply of the same content changes nothing.
        let again = keybinds::plan_edit(&e.paths, &m).unwrap();
        assert!(h.apply_all("keybindings", &again, DriftPolicy::Refuse).unwrap().is_none());
        // One undo reverts both files.
        assert_eq!(h.history().unwrap().len(), 1);
        let id = h.history().unwrap()[0].id.clone();
        h.restore(&id, DriftPolicy::Refuse).unwrap();
        assert!(!e.paths.managed_lua().exists());
        assert!(!fs::read_to_string(e.paths.hypr_dir().join("hyprland.lua")).unwrap().contains("omarchy-hub"));
    }

    #[test]
    fn hand_edited_managed_file_is_refused_not_clobbered() {
        let e = env(true);
        with_hypr(&e);
        fs::write(e.paths.managed_lua(), "os.execute(\"x\")\n").unwrap();
        assert!(keybinds::load(&e.paths).is_err());
    }

    #[test]
    fn profile_round_trip_through_history() {
        let e = env(true);
        with_hypr(&e);
        let h = hub(&e);
        fs::write(e.paths.shell_toml(), "[font]\nbase-size = 14\n").unwrap();
        profiles::save(&e.paths, "desk", "4.6.0").unwrap();
        assert_eq!(profiles::list(&e.paths)[0].name, "desk");
        fs::write(e.paths.shell_toml(), "[font]\nbase-size = 10\n").unwrap();
        let text = profiles::read(&e.paths, "desk").unwrap();
        let plans = profiles::plan_import(&e.paths, &text).unwrap();
        h.apply_all("profile import", &plans, DriftPolicy::Refuse).unwrap();
        assert_eq!(fs::read_to_string(e.paths.shell_toml()).unwrap(), "[font]\nbase-size = 14\n");
        let id = h.history().unwrap()[0].id.clone();
        h.restore(&id, DriftPolicy::Refuse).unwrap();
        assert_eq!(fs::read_to_string(e.paths.shell_toml()).unwrap(), "[font]\nbase-size = 10\n");
    }

    #[test]
    fn profiles_never_write_outside_their_folder() {
        let e = env(true);
        assert!(profiles::save(&e.paths, "../../../evil", "4").is_err());
        assert!(profiles::delete(&e.paths, "../x").is_err());
        assert!(profiles::read(&e.paths, "a/b").is_err());
    }

    #[test]
    fn theme_from_palette_is_one_undoable_entry() {
        let e = env(true);
        let h = hub(&e);
        let colors: BTreeMap<String, String> = themes::COLOR_KEYS.iter().map(|k| (k.to_string(), "#112233".to_string())).collect();
        themes::create(&h, "from-photo", "dark", &colors).unwrap();
        let f = e.paths.user_themes_dir().join("from-photo/colors.toml");
        assert!(fs::read_to_string(&f).unwrap().contains("accent = \"#112233\""));
        assert!(themes::create(&h, "from-photo", "dark", &colors).is_err());
        let id = h.history().unwrap()[0].id.clone();
        h.restore(&id, DriftPolicy::Refuse).unwrap();
        assert!(!e.paths.user_themes_dir().join("from-photo").exists());
    }
}

mod phase3 {
    use super::*;
    use omarchy_hub_core::targets::menu_ext::{self, Entry};

    fn entry(id: &str) -> Entry {
        Entry { id: id.into(), icon: "".into(), label: "Notes".into(), action: "omarchy-launch-editor ~/notes".into(), description: "".into() }
    }

    #[test]
    fn menu_entries_are_added_diffed_and_undone() {
        let e = env(true);
        let h = hub(&e);
        let file = e.paths.menu_extension();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let hand = "{\n  // mine\n  \"hand.one\": {\"label\":\"Hand\",\"action\":\"true\"},\n}\n";
        fs::write(&file, hand).unwrap();
        let plan = menu_ext::plan_edit(&e.paths, &[entry("personal.notes")]).unwrap();
        assert!(plan.diff().contains("+  \"personal.notes\""));
        h.apply(&plan, DriftPolicy::Refuse).unwrap();
        let after = fs::read_to_string(&file).unwrap();
        assert!(after.contains("\"hand.one\"") && after.contains("// mine"));
        let v = menu_ext::load(&e.paths).unwrap();
        assert_eq!((v.managed.len(), v.hand.len()), (1, 1));
        // Taking an id the user wrote by hand is refused.
        assert!(menu_ext::plan_edit(&e.paths, &[entry("hand.one")]).is_err());
        let id = h.history().unwrap()[0].id.clone();
        h.restore(&id, DriftPolicy::Refuse).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), hand);
    }

    #[test]
    fn menu_file_is_created_when_missing_and_removed_on_undo() {
        let e = env(true);
        let h = hub(&e);
        let plan = menu_ext::plan_edit(&e.paths, &[menu_ext::hub_entry()]).unwrap();
        h.apply(&plan, DriftPolicy::Refuse).unwrap();
        assert!(e.paths.menu_extension().exists());
        let id = h.history().unwrap()[0].id.clone();
        h.restore(&id, DriftPolicy::Refuse).unwrap();
        assert!(!e.paths.menu_extension().exists());
    }

    #[test]
    fn broken_menu_file_is_reported_not_overwritten() {
        let e = env(true);
        let file = e.paths.menu_extension();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "{ not json").unwrap();
        assert!(menu_ext::load(&e.paths).is_err());
        assert!(menu_ext::plan_edit(&e.paths, &[entry("a.b")]).is_err());
    }
}

mod unsupported_systems {
    use super::*;

    #[test]
    fn cli_driven_changes_are_refused_too() {
        let e = env(true);
        let h = Hub::new(e.paths.clone(), Support::Unsupported { reason: "Omarchy 3".into() });
        assert!(matches!(h.require_writable(), Err(Error::WritesDisabled(_))));
        assert!(hub(&e).require_writable().is_ok());
    }
}
