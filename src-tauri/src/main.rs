//! Thin command layer. No business logic here: everything lives in omarchy-hub-core.

use omarchy_hub_core::hub::{HistoryEntry, Hub};
use omarchy_hub_core::{bar, source};
use omarchy_hub_core::panels::{self, Panel};
use omarchy_hub_core::targets::shell_toml::{self, Edits as AppearanceEdits, FieldView};
use omarchy_hub_core::targets::keybinds::{self, Listed, Managed};
use omarchy_hub_core::profiles::{self, ProfileInfo};
use omarchy_hub_core::targets::menu_ext::{self, Entry as MenuEntry, MenuView};
use omarchy_hub_core::update::{self, UpdateStatus};
use omarchy_hub_core::defaults::{self, DefaultApp};
use omarchy_hub_core::plugins::{self, PluginInfo};
use omarchy_hub_core::targets::shell_json::{self, Edits, ShellJson};
use omarchy_hub_core::targets::theme;
use omarchy_hub_core::themes::{self, ThemeEdits, ThemeInfo, ThemeView};
use omarchy_hub_core::version::{self, Support};
use omarchy_hub_core::{DriftPolicy, Error, Paths};
use serde::Serialize;
use std::collections::BTreeMap;

/// Errors cross the IPC boundary as `{ code, message }` so the UI can offer
/// "adopt external change / overwrite / cancel" on `drift`.
/// Default browser/editor/terminal and the choices the installed Omarchy offers.
#[tauri::command]
fn defaults_list() -> CmdResult<Vec<DefaultApp>> {
    defaults::list().map_err(|message| CmdError { code: "error", message })
}

#[tauri::command]
fn default_set(hub: tauri::State<Hub>, kind: String, value: String) -> CmdResult<()> {
    hub.require_writable()?;
    defaults::set(&kind, &value).map_err(|message| CmdError { code: "error", message })
}

#[tauri::command]
fn appearance_get(hub: tauri::State<Hub>) -> CmdResult<Vec<FieldView>> {
    Ok(shell_toml::view(hub.paths())?)
}

#[tauri::command]
fn appearance_plan(hub: tauri::State<Hub>, edits: AppearanceEdits) -> CmdResult<PlanView> {
    let plan = shell_toml::plan_edit(hub.paths(), &edits)?;
    Ok(PlanView { diff: plan.diff(), noop: plan.is_noop() })
}

#[tauri::command]
fn appearance_apply(hub: tauri::State<Hub>, edits: AppearanceEdits, overwrite: bool) -> CmdResult<Option<String>> {
    let plan = shell_toml::plan_edit(hub.paths(), &edits)?;
    Ok(hub.apply(&plan, policy(overwrite))?.snapshot_id)
}

#[tauri::command]
fn appearance_adopt(hub: tauri::State<Hub>) -> CmdResult<()> {
    Ok(hub.adopt_external(&hub.paths().shell_toml())?)
}

#[tauri::command]
fn hypr_file_read(hub: tauri::State<Hub>, name: String) -> CmdResult<String> {
    Ok(omarchy_hub_core::source::read_hypr(hub.paths(), &name)?)
}

fn omarchy_version(hub: &Hub) -> String {
    match hub.support() {
        Support::Supported { version } => version.clone(),
        Support::Unsupported { .. } => "unknown".into(),
    }
}

#[tauri::command]
fn profiles_list(hub: tauri::State<Hub>) -> Vec<ProfileInfo> {
    profiles::list(hub.paths())
}

/// Settings as profile text (to copy), without saving anything.
#[tauri::command]
fn profile_export(hub: tauri::State<Hub>, name: String) -> CmdResult<String> {
    Ok(profiles::export(hub.paths(), &name, &omarchy_version(&hub))?)
}

#[tauri::command]
fn profile_save(hub: tauri::State<Hub>, name: String) -> CmdResult<()> {
    Ok(profiles::save(hub.paths(), &name, &omarchy_version(&hub))?)
}

#[tauri::command]
fn profile_read(hub: tauri::State<Hub>, name: String) -> CmdResult<String> {
    Ok(profiles::read(hub.paths(), &name)?)
}

#[tauri::command]
fn profile_delete(hub: tauri::State<Hub>, name: String) -> CmdResult<()> {
    Ok(profiles::delete(hub.paths(), &name)?)
}

#[tauri::command]
fn profile_plan(hub: tauri::State<Hub>, text: String) -> CmdResult<PlanView> {
    let plans = profiles::plan_import(hub.paths(), &text)?;
    Ok(PlanView { diff: plans.iter().map(|p| p.diff()).collect::<Vec<_>>().join("\n"), noop: plans.iter().all(|p| p.is_noop()) })
}

#[tauri::command]
fn profile_adopt(hub: tauri::State<Hub>, text: String) -> CmdResult<()> {
    for p in profiles::plan_import(hub.paths(), &text)? {
        hub.adopt_external(&p.target)?;
    }
    Ok(())
}

#[tauri::command]
fn profile_apply(hub: tauri::State<Hub>, text: String, overwrite: bool) -> CmdResult<Option<String>> {
    let plans = profiles::plan_import(hub.paths(), &text)?;
    let id = hub.apply_all("profile import", &plans, policy(overwrite))?;
    if id.is_some() {
        keybinds::reload();
    }
    Ok(id)
}

#[tauri::command]
fn set_lang(code: String) {
    omarchy_hub_core::lang::set(&code);
}

#[tauri::command]
fn update_status() -> UpdateStatus {
    update::status()
}

/// Opens `omarchy update` in Omarchy's floating terminal (it needs sudo and a TTY).
#[tauri::command]
fn update_launch(hub: tauri::State<Hub>) -> CmdResult<()> {
    hub.require_writable()?;
    update::launch_update().map_err(|message| CmdError { code: "error", message })
}

#[tauri::command]
fn update_channel(hub: tauri::State<Hub>, channel: String) -> CmdResult<()> {
    hub.require_writable()?;
    update::launch_channel(&channel).map_err(|message| CmdError { code: "error", message })
}

#[tauri::command]
fn update_log() -> String {
    update::log_tail(200)
}

#[tauri::command]
fn menu_get(hub: tauri::State<Hub>) -> CmdResult<MenuView> {
    Ok(menu_ext::load(hub.paths())?)
}

#[tauri::command]
fn menu_plan(hub: tauri::State<Hub>, entries: Vec<MenuEntry>) -> CmdResult<PlanView> {
    let plan = menu_ext::plan_edit(hub.paths(), &entries)?;
    Ok(PlanView { diff: plan.diff(), noop: plan.is_noop() })
}

#[tauri::command]
fn menu_apply(hub: tauri::State<Hub>, entries: Vec<MenuEntry>, overwrite: bool) -> CmdResult<Option<String>> {
    let plan = menu_ext::plan_edit(hub.paths(), &entries)?;
    Ok(hub.apply(&plan, policy(overwrite))?.snapshot_id)
}

#[tauri::command]
fn menu_adopt(hub: tauri::State<Hub>) -> CmdResult<()> {
    Ok(hub.adopt_external(&hub.paths().menu_extension())?)
}

#[tauri::command]
fn menu_hub_entry() -> MenuEntry {
    menu_ext::hub_entry()
}

#[derive(Serialize)]
struct KeybindsView {
    managed: Managed,
    /// Set when the managed file holds lines the hub did not write.
    managed_error: Option<String>,
    listing: Vec<Listed>,
}

#[tauri::command]
fn keybinds_get(hub: tauri::State<Hub>) -> CmdResult<KeybindsView> {
    let (managed, managed_error) = match keybinds::load(hub.paths()) {
        Ok(m) => (m, None),
        Err(omarchy_hub_core::Error::Invalid(msg)) => (Managed::default(), Some(msg)),
        Err(e) => return Err(e.into()),
    };
    let listing = keybinds::listing().map_err(|message| CmdError { code: "error", message })?;
    Ok(KeybindsView { managed, managed_error, listing })
}

#[derive(Serialize)]
struct KeybindsPlan {
    diff: String,
    noop: bool,
    conflicts: Vec<String>,
}

#[tauri::command]
fn keybinds_plan(hub: tauri::State<Hub>, managed: Managed) -> CmdResult<KeybindsPlan> {
    let plans = keybinds::plan_edit(hub.paths(), &managed)?;
    let saved = keybinds::load(hub.paths()).unwrap_or_default();
    let conflicts = keybinds::listing().map(|l| keybinds::conflicts(&l, &saved, &managed)).unwrap_or_default();
    Ok(KeybindsPlan { diff: plans.iter().map(|p| p.diff()).collect::<Vec<_>>().join("\n"), noop: plans.iter().all(|p| p.is_noop()), conflicts })
}

#[tauri::command]
fn keybinds_apply(hub: tauri::State<Hub>, managed: Managed, overwrite: bool) -> CmdResult<Option<String>> {
    let plans = keybinds::plan_edit(hub.paths(), &managed)?;
    let id = hub.apply_all("keybindings", &plans, policy(overwrite))?;
    if id.is_some() {
        keybinds::reload();
    }
    Ok(id)
}

#[tauri::command]
fn keybinds_adopt(hub: tauri::State<Hub>) -> CmdResult<()> {
    hub.adopt_external(&hub.paths().managed_lua())?;
    Ok(hub.adopt_external(&hub.paths().hypr_dir().join("hyprland.lua"))?)
}

#[derive(Serialize)]
struct CmdError {
    code: &'static str,
    message: String,
}

impl From<Error> for CmdError {
    fn from(e: Error) -> Self {
        let code = match &e {
            Error::Drift { .. } => "drift",
            Error::Stale { .. } => "stale",
            Error::WritesDisabled(_) => "writes_disabled",
            Error::Invalid(_) => "invalid",
            _ => "error",
        };
        CmdError { code, message: e.to_string() }
    }
}

type CmdResult<T> = Result<T, CmdError>;

fn policy(overwrite: bool) -> DriftPolicy {
    if overwrite { DriftPolicy::Overwrite } else { DriftPolicy::Refuse }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppStatus {
    supported: bool,
    detail: String,
}

#[tauri::command]
fn app_status(hub: tauri::State<Hub>) -> AppStatus {
    match hub.support() {
        Support::Supported { version } => AppStatus { supported: true, detail: version.clone() },
        Support::Unsupported { reason } => AppStatus { supported: false, detail: reason.clone() },
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShellState {
    idle_screensaver: u64,
    idle_lock: u64,
    bar_position: String,
    customized: bool,
    notice: &'static str,
    bar_layout: Vec<SectionView>,
    bar_background: String,
    bar_plugin: String,
}

#[derive(Serialize)]
struct SectionView {
    name: String,
    widgets: Vec<serde_json::Value>,
}

#[tauri::command]
fn shell_get(hub: tauri::State<Hub>) -> CmdResult<ShellState> {
    let sj = ShellJson::load(hub.paths())?;
    let num = |p: &[&str]| sj.get(p).and_then(|v| v.as_u64()).unwrap_or(0);
    Ok(ShellState {
        idle_screensaver: num(&["idle", "screensaver"]),
        idle_lock: num(&["idle", "lock"]),
        bar_position: sj.get(&["bar", "position"]).and_then(|v| v.as_str()).unwrap_or("top").to_string(),
        customized: sj.is_customized(),
        notice: shell_json::CUSTOMIZED_NOTICE,
        bar_layout: sj.bar_widgets().into_iter().map(|(name, widgets)| SectionView { name, widgets }).collect(),
        bar_background: sj.bar_background(),
        bar_plugin: sj.bar_plugin(),
    })
}

#[derive(Serialize)]
struct PlanView {
    diff: String,
    noop: bool,
}

/// Dry run: nothing is written.
#[tauri::command]
fn shell_plan(hub: tauri::State<Hub>, edits: Edits) -> CmdResult<PlanView> {
    let mut sj = ShellJson::load(hub.paths())?;
    sj.apply_edits(&edits)?;
    let plan = sj.plan();
    Ok(PlanView { diff: plan.diff(), noop: plan.is_noop() })
}

#[tauri::command]
fn shell_apply(hub: tauri::State<Hub>, edits: Edits, overwrite: bool) -> CmdResult<Option<String>> {
    let mut sj = ShellJson::load(hub.paths())?;
    sj.apply_edits(&edits)?;
    Ok(hub.apply(&sj.plan(), policy(overwrite))?.snapshot_id)
}

#[tauri::command]
fn history_list(hub: tauri::State<Hub>) -> CmdResult<Vec<HistoryEntry>> {
    Ok(hub.history()?)
}

#[tauri::command]
fn history_restore(hub: tauri::State<Hub>, id: String, overwrite: bool) -> CmdResult<usize> {
    Ok(hub.restore(&id, policy(overwrite))?.len())
}

#[tauri::command]
fn adopt_external(hub: tauri::State<Hub>) -> CmdResult<()> {
    Ok(hub.adopt_external(&hub.paths().shell_json())?)
}

fn panel_of(key: &str) -> CmdResult<Panel> {
    Panel::from_key(key).ok_or(CmdError { code: "invalid", message: format!("unknown panel {key}") })
}

#[tauri::command]
fn panel_open(key: String) -> CmdResult<()> {
    panels::open(panel_of(&key)?).map_err(|message| CmdError { code: "error", message })
}

#[tauri::command]
fn panel_status(key: String) -> CmdResult<Vec<panels::SummaryLine>> {
    panels::summary(panel_of(&key)?).map_err(|message| CmdError { code: "error", message })
}

/// Installed shell plugins (read-only). The UI uses it for widget names and the "add" list.
#[tauri::command]
fn plugins_list() -> CmdResult<Vec<PluginInfo>> {
    plugins::list().map_err(|message| CmdError { code: "error", message })
}

/// Enable or disable a plugin through the Omarchy CLI; the change is recorded in history.
#[tauri::command]
fn plugin_set_enabled(hub: tauri::State<Hub>, id: String, enabled: bool) -> CmdResult<Option<String>> {
    Ok(plugins::set_enabled(&hub, &id, enabled)?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ThemeList {
    themes: Vec<ThemeInfo>,
    current: Option<String>,
}

#[tauri::command]
fn themes_list(hub: tauri::State<Hub>) -> ThemeList {
    ThemeList { themes: themes::list(hub.paths()), current: themes::current(hub.paths()) }
}

#[tauri::command]
fn theme_get(hub: tauri::State<Hub>, name: String) -> CmdResult<ThemeView> {
    Ok(themes::get(hub.paths(), &name)?)
}

#[tauri::command]
fn theme_plan(hub: tauri::State<Hub>, name: String, edits: ThemeEdits) -> CmdResult<PlanView> {
    let plan = themes::plan_edit(hub.paths(), &name, &edits)?;
    Ok(PlanView { diff: plan.diff(), noop: plan.is_noop() })
}

#[tauri::command]
fn theme_apply(hub: tauri::State<Hub>, name: String, edits: ThemeEdits, overwrite: bool) -> CmdResult<Option<String>> {
    let plan = themes::plan_edit(hub.paths(), &name, &edits)?;
    Ok(hub.apply(&plan, policy(overwrite))?.snapshot_id)
}

/// "Take over" an outside edit of a user theme's colors.toml.
#[tauri::command]
fn theme_adopt(hub: tauri::State<Hub>, name: String) -> CmdResult<()> {
    let plan = themes::plan_edit(hub.paths(), &name, &ThemeEdits::default())?;
    Ok(hub.adopt_external(&plan.target)?)
}

#[tauri::command]
fn theme_create(hub: tauri::State<Hub>, name: String, mode: String, colors: std::collections::BTreeMap<String, String>) -> CmdResult<Option<String>> {
    Ok(themes::create(&hub, &name, &mode, &colors)?)
}

#[tauri::command]
fn theme_clone(hub: tauri::State<Hub>, source: String, new_name: String) -> CmdResult<Option<String>> {
    Ok(themes::clone(&hub, &source, &new_name)?)
}

/// Switch the running desktop to this theme (`omarchy theme set`).
#[tauri::command]
fn theme_activate(hub: tauri::State<Hub>, name: String) -> CmdResult<()> {
    hub.require_writable()?;
    Ok(themes::activate(hub.paths(), &name)?)
}

/// Regenerate the active theme after editing its colors.toml (`omarchy theme refresh`).
#[tauri::command]
fn theme_refresh(hub: tauri::State<Hub>) -> CmdResult<()> {
    hub.require_writable()?;
    Ok(themes::refresh()?)
}

/// `omarchy bar background` (it also syncs the compositor blur, so no direct file edit).
#[tauri::command]
fn bar_set_background(hub: tauri::State<Hub>, value: String) -> CmdResult<Option<String>> {
    Ok(bar::set_background(&hub, &value)?)
}

/// `omarchy bar use <id>`: only one bar plugin is active at a time.
#[tauri::command]
fn bar_use(hub: tauri::State<Hub>, id: String) -> CmdResult<Option<String>> {
    Ok(bar::use_bar(&hub, &id)?)
}

/// Open a managed settings file (`shell` or `theme:<name>`) in the user's editor.
#[tauri::command]
fn source_open(hub: tauri::State<Hub>, key: String) -> CmdResult<String> {
    Ok(source::open(hub.paths(), &key)?.display().to_string())
}

#[tauri::command]
fn theme_colors(hub: tauri::State<Hub>) -> BTreeMap<String, String> {
    theme::current_colors(hub.paths()).unwrap_or_default()
}

fn main() {
    let paths = Paths::from_env().expect("HOME is not set");
    let hub = Hub::new(paths, version::detect());
    tauri::Builder::default()
        .manage(hub)
        .invoke_handler(tauri::generate_handler![
            app_status, shell_get, shell_plan, shell_apply, history_list, history_restore,
            adopt_external, panel_open, panel_status, plugins_list, plugin_set_enabled, defaults_list, default_set, appearance_get, appearance_plan, appearance_apply, appearance_adopt, keybinds_get, keybinds_plan, keybinds_apply, keybinds_adopt, hypr_file_read, set_lang, update_status, update_launch, update_channel, update_log, menu_get, menu_plan, menu_apply, menu_adopt, menu_hub_entry, profiles_list, profile_export, profile_save, profile_read, profile_delete, profile_plan, profile_apply, profile_adopt, bar_set_background, bar_use, source_open, themes_list, theme_get, theme_plan, theme_apply, theme_adopt, theme_clone, theme_create, theme_activate, theme_refresh, theme_colors
        ])
        .run(tauri::generate_context!())
        .expect("error while running omarchy-hub");
}
