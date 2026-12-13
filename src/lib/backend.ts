// Typed wrapper around the Tauri commands. Outside Tauri (plain browser, tests)
// a small in-memory mock answers instead, so the UI can be exercised without Omarchy.
import { invoke } from '@tauri-apps/api/core';

export interface AppStatus { supported: boolean; detail: string }
export interface ShellState {
  idleScreensaver: number; idleLock: number; barPosition: string; customized: boolean; notice: string;
  barLayout: { name: string; widgets: WidgetObj[] }[];
  barBackground: string;
  barPlugin: string;
}
export type WidgetObj = { id: string } & Record<string, unknown>;
export interface Edits {
  barWidgets?: Record<string, WidgetObj[]>;
  idleScreensaver?: number; idleLock?: number; barPosition?: string;
  barLayout?: Record<string, string[]>;
}
export interface ThemeInfo { name: string; source: 'builtin' | 'user'; mode: string; shadowsBuiltin: boolean }
export interface ThemeList { themes: ThemeInfo[]; current: string | null }
export interface ThemeView { name: string; source: 'builtin' | 'user'; mode: string; colors: [string, string][] }
export interface ThemeEdits { mode?: string; colors?: Record<string, string> }
export interface AppearanceField { id: string; label: string; kind: 'number' | 'bool'; min: number; max: number; step: number; value: string; overridden: boolean }
export type AppearanceEdits = Record<string, string | null>;

export interface KeyBind { keys: string; description: string; command: string }
export interface KeybindsManaged { binds: KeyBind[]; unbinds: string[] }
export interface KeybindsView { managed: KeybindsManaged; managed_error: string | null; listing: { keys: string; description: string }[] }
export interface KeybindsPlan extends PlanView { conflicts: string[] }

export interface UpdateStatus { channel: string; pending: string[]; upToDate: boolean }
export interface MenuEntry { id: string; icon: string; label: string; action: string; description: string }
export interface MenuView { managed: MenuEntry[]; hand: { id: string; label: string; action: string }[]; exists: boolean }

export interface DefaultApp { kind: string; current: string; choices: string[] }

export interface PluginInfo {
  id: string; name: string; kinds: string[]; enabled: boolean; firstParty: boolean;
  canDisable: boolean; active: boolean; clonedFrom: string;
}
export interface PlanView { diff: string; noop: boolean }
export interface HistoryEntry { id: string; created_unix_ms: number; label: string; paths: string[] }
export interface SummaryLine { key: string; value: string }
export interface CmdError { code: 'drift' | 'stale' | 'writes_disabled' | 'invalid' | 'error'; message: string }

const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

// Palettes for `?theme=dark|light` in the browser-only dev mock (used for screenshots).
const MOCK_THEMES: Record<string, Record<string, string>> = {
  dark: {"mode": "dark", "background": "#1a1b26", "darker_background": "#0e0e14", "lighter_background": "#24283b", "foreground": "#a9b1d6", "muted": "#414868", "accent": "#7aa2f7", "red": "#f7768e", "green": "#9ece6a", "yellow": "#e0af68", "cyan": "#449dab", "magenta": "#ad8ee6"},
  light: {"mode": "light", "background": "#eff1f5", "darker_background": "#d7d8dc", "lighter_background": "#dce0e8", "foreground": "#4c4f69", "muted": "#acb0be", "accent": "#1e66f5", "red": "#d20f39", "green": "#40a02b", "yellow": "#df8e1d", "cyan": "#179299", "magenta": "#ea76cb"}
};

const mock = {
  themes: [
    { name: 'tokyo-night', source: 'builtin', mode: 'dark', colors: [['accent', '#7aa2f7'], ['background', '#1a1b26'], ['foreground', '#a9b1d6'], ['red', '#f7768e']] },
    { name: 'catppuccin-latte', source: 'builtin', mode: 'light', colors: [['accent', '#1e66f5'], ['background', '#eff1f5'], ['foreground', '#4c4f69'], ['red', '#d20f39']] }
  ] as ThemeView[],
  appearance: [
    { id: 'font.base-size', label: '文字サイズの基準 (px)', kind: 'number', min: 8, max: 32, step: 1, value: '12', overridden: false },
    { id: 'bar.scale-with-font', label: 'バーを文字サイズに連動', kind: 'bool', min: 0, max: 1, step: 1, value: 'true', overridden: false }
  ] as AppearanceField[],
  keybinds: { binds: [], unbinds: [] } as KeybindsManaged,
  profiles: [] as string[],
  menu: [] as MenuEntry[],
  defaults: [
    { kind: 'browser', current: 'chromium', choices: ['chromium', 'firefox'] },
    { kind: 'editor', current: 'nano', choices: ['nano', 'nvim'] },
    { kind: 'terminal', current: 'ghostty', choices: ['ghostty', 'foot'] }
  ] as DefaultApp[],
  plugins: [
      { id: 'omarchy.menu', name: 'Omarchy menu', kinds: ['bar-widget'], enabled: true, firstParty: true, canDisable: true, active: false, clonedFrom: '' },
      { id: 'omarchy.clock', name: 'Clock', kinds: ['bar-widget'], enabled: true, firstParty: true, canDisable: true, active: false, clonedFrom: '' },
      { id: 'omarchy.camera', name: 'Camera', kinds: ['bar-widget'], enabled: false, firstParty: true, canDisable: true, active: false, clonedFrom: '' }
  ] as PluginInfo[],
  state: {
    idleScreensaver: 150, idleLock: 300, barPosition: 'top', customized: false, notice: 'mock',
    barLayout: [
      { name: 'left', widgets: [{ id: 'omarchy.menu' }, { id: 'omarchy.workspaces' }] }, { name: 'centerBegin', widgets: [] },
      { name: 'center', widgets: [{ id: 'omarchy.clock', format: 'HH:mm', showSeconds: false }] }, { name: 'centerEnd', widgets: [{ id: 'omarchy.weather' }] },
      { name: 'right', widgets: [{ id: 'omarchy.tray' }, { id: 'omarchy.power' }] }, { name: 'tray', widgets: [] }
    ],
    barBackground: 'none', barPlugin: 'omarchy.bar'
  } as ShellState,
  history: [] as HistoryEntry[]
};

async function mockInvoke(cmd: string, args: any): Promise<any> {
  switch (cmd) {
    case 'app_status': return { supported: true, detail: 'mock' };
    case 'shell_get': return { ...mock.state };
    case 'shell_plan': return { diff: `--- a/shell.json\n+++ b/shell.json\n+${JSON.stringify(args.edits)}\n`, noop: false };
    case 'shell_apply': {
      const { barWidgets, ...rest } = args.edits;
      Object.assign(mock.state, rest, { customized: true });
      if (barWidgets) mock.state.barLayout = mock.state.barLayout.map((s) => (s.name in barWidgets ? { name: s.name, widgets: barWidgets[s.name] } : s));
      const id = String(Date.now());
      mock.history.unshift({ id, created_unix_ms: Date.now(), label: 'shell.json', paths: ['shell.json'] });
      return id;
    }
    case 'history_list': return mock.history;
    case 'history_restore': return 1;
    case 'adopt_external': return null;
    case 'panel_open': return null;
    case 'panel_status': return [{ key: 'raw', value: `(mock status for ${args.key})` }];
    case 'plugin_set_enabled': {
      const p = mock.plugins.find((x) => x.id === args.id);
      if (p) p.enabled = args.enabled;
      return null;
    }
    case 'bar_set_background': mock.state.barBackground = args.value as string; return null;
    case 'bar_use': mock.state.barPlugin = args.id as string; return null;
    case 'source_open': return String(args.key);
    case 'plugins_list': return mock.plugins;
    case 'appearance_get': return mock.appearance;
    case 'appearance_plan': return { diff: `--- a/shell.toml\n+++ b/shell.toml\n+${JSON.stringify(args.edits)}\n`, noop: Object.keys(args.edits as object).length === 0 };
    case 'appearance_apply': {
      for (const [id, v] of Object.entries(args.edits as AppearanceEdits)) {
        const f = mock.appearance.find((x) => x.id === id);
        if (f) { f.overridden = v !== null; if (v !== null) f.value = v; }
      }
      return null;
    }
    case 'appearance_adopt': return null;
    case 'keybinds_get': return { managed: mock.keybinds, managed_error: null, listing: [{ keys: 'SUPER + RETURN', description: 'ターミナル' }, { keys: 'SUPER + W / SUPER + Q', description: 'ウィンドウを閉じる' }] };
    case 'keybinds_plan': return { diff: `--- a/omarchy-hub.lua\n+++ b/omarchy-hub.lua\n+${JSON.stringify(args.managed)}\n`, noop: false, conflicts: [] };
    case 'keybinds_apply': mock.keybinds = args.managed as KeybindsManaged; return null;
    case 'keybinds_adopt': return null;
    case 'hypr_file_read': return `-- mock ${args.name}.lua\nhl.config({ input = { sensitivity = 0 } })\n`;
    case 'profiles_list': return mock.profiles.map((name) => ({ name }));
    case 'profile_export': return `[profile]\nname = "${args.name}"\n\n[files]\n`;
    case 'profile_save': mock.profiles.push(args.name as string); return null;
    case 'profile_read': return `[profile]\nname = "${args.name}"\n\n[files]\n"shell.toml" = "[font]\\nbase-size = 14\\n"\n`;
    case 'profile_delete': mock.profiles = mock.profiles.filter((n) => n !== args.name); return null;
    case 'profile_plan': return { diff: `--- a/shell.toml\n+++ b/shell.toml\n+base-size = 14\n`, noop: false };
    case 'profile_apply': return null;
    case 'profile_adopt': return null;
    case 'theme_create': return null;
    case 'set_lang': return null;
    case 'update_status': return { channel: 'stable', pending: ['omarchy 4.6.0-1 -> 4.6.1-1'], upToDate: false };
    case 'update_launch': case 'update_channel': return null;
    case 'update_log': return '(mock log)';
    case 'menu_get': return { managed: mock.menu, hand: [{ id: 'hand.one', label: 'Hand', action: 'true' }], exists: true };
    case 'menu_plan': return { diff: `--- a/omarchy-menu.jsonc\n+++ b/omarchy-menu.jsonc\n+${JSON.stringify(args.entries)}\n`, noop: false };
    case 'menu_apply': mock.menu = args.entries as MenuEntry[]; return null;
    case 'menu_adopt': return null;
    case 'menu_hub_entry': return { id: 'setup.hub', icon: '', label: 'Omarchy Hub', action: 'uwsm-app -- omarchy-hub', description: 'Settings hub' };
    case 'defaults_list': return mock.defaults;
    case 'default_set': { const d = mock.defaults.find((x) => x.kind === args.kind); if (d) d.current = args.value as string; return null; }
    case 'themes_list': return { themes: mock.themes.map(({ name, source, mode }) => ({ name, source, mode, shadowsBuiltin: false })), current: 'tokyo-night' };
    case 'theme_get': {
      const t = mock.themes.find((x) => x.name === args.name);
      if (!t) throw { code: 'invalid', message: `unknown theme ${args.name}` };
      return t;
    }
    case 'theme_clone': {
      const src = mock.themes.find((x) => x.name === args.source)!;
      mock.themes.push({ ...src, name: args.newName as string, source: 'user', colors: src.colors.map(([k, v]) => [k, v] as [string, string]) });
      return 'mock';
    }
    case 'theme_plan': return { diff: `--- a/colors.toml\n+++ b/colors.toml\n@@\n-accent\n+accent`, noop: false };
    case 'theme_apply': case 'theme_adopt': case 'theme_activate': case 'theme_refresh': return null;
    case 'theme_colors': return MOCK_THEMES[new URLSearchParams(location.search).get('theme') ?? ''] ?? {};
    default: throw { code: 'error', message: `unknown command ${cmd}` };
  }
}

function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  return inTauri ? invoke<T>(cmd, args) : mockInvoke(cmd, args);
}

export const backend = {
  appStatus: () => call<AppStatus>('app_status'),
  shellGet: () => call<ShellState>('shell_get'),
  shellPlan: (edits: Edits) => call<PlanView>('shell_plan', { edits }),
  shellApply: (edits: Edits, overwrite: boolean) => call<string | null>('shell_apply', { edits, overwrite }),
  historyList: () => call<HistoryEntry[]>('history_list'),
  historyRestore: (id: string, overwrite: boolean) => call<number>('history_restore', { id, overwrite }),
  adoptExternal: () => call<void>('adopt_external'),
  panelOpen: (key: string) => call<void>('panel_open', { key }),
  pluginSetEnabled: (id: string, enabled: boolean) => call<string | null>('plugin_set_enabled', { id, enabled }),
  themesList: () => call<ThemeList>('themes_list'),
  themeGet: (name: string) => call<ThemeView>('theme_get', { name }),
  themePlan: (name: string, edits: ThemeEdits) => call<PlanView>('theme_plan', { name, edits }),
  themeApply: (name: string, edits: ThemeEdits, overwrite: boolean) => call<string | null>('theme_apply', { name, edits, overwrite }),
  themeAdopt: (name: string) => call<void>('theme_adopt', { name }),
  themeClone: (source: string, newName: string) => call<string | null>('theme_clone', { source, newName }),
  themeActivate: (name: string) => call<void>('theme_activate', { name }),
  themeRefresh: () => call<void>('theme_refresh'),
  barSetBackground: (value: string) => call<string | null>('bar_set_background', { value }),
  barUse: (id: string) => call<string | null>('bar_use', { id }),
  sourceOpen: (key: string) => call<string>('source_open', { key }),
  appearanceGet: () => call<AppearanceField[]>('appearance_get'),
  appearancePlan: (edits: AppearanceEdits) => call<PlanView>('appearance_plan', { edits }),
  appearanceApply: (edits: AppearanceEdits, overwrite: boolean) => call<string | null>('appearance_apply', { edits, overwrite }),
  appearanceAdopt: () => call<void>('appearance_adopt'),
  keybindsGet: () => call<KeybindsView>('keybinds_get'),
  keybindsPlan: (managed: KeybindsManaged) => call<KeybindsPlan>('keybinds_plan', { managed }),
  keybindsApply: (managed: KeybindsManaged, overwrite: boolean) => call<string | null>('keybinds_apply', { managed, overwrite }),
  keybindsAdopt: () => call<void>('keybinds_adopt'),
  hyprFileRead: (name: string) => call<string>('hypr_file_read', { name }),
  profilesList: () => call<{ name: string }[]>('profiles_list'),
  profileExport: (name: string) => call<string>('profile_export', { name }),
  profileSave: (name: string) => call<void>('profile_save', { name }),
  profileRead: (name: string) => call<string>('profile_read', { name }),
  profileDelete: (name: string) => call<void>('profile_delete', { name }),
  profilePlan: (text: string) => call<PlanView>('profile_plan', { text }),
  profileAdopt: (text: string) => call<void>('profile_adopt', { text }),
  profileApply: (text: string, overwrite: boolean) => call<string | null>('profile_apply', { text, overwrite }),
  themeCreate: (name: string, mode: string, colors: Record<string, string>) => call<string | null>('theme_create', { name, mode, colors }),
  setLang: (code: string) => call<void>('set_lang', { code }),
  updateStatus: () => call<UpdateStatus>('update_status'),
  updateLaunch: () => call<void>('update_launch'),
  updateChannel: (channel: string) => call<void>('update_channel', { channel }),
  updateLog: () => call<string>('update_log'),
  menuGet: () => call<MenuView>('menu_get'),
  menuPlan: (entries: MenuEntry[]) => call<PlanView>('menu_plan', { entries }),
  menuApply: (entries: MenuEntry[], overwrite: boolean) => call<string | null>('menu_apply', { entries, overwrite }),
  menuAdopt: () => call<void>('menu_adopt'),
  menuHubEntry: () => call<MenuEntry>('menu_hub_entry'),
  defaultsList: () => call<DefaultApp[]>('defaults_list'),
  defaultSet: (kind: string, value: string) => call<void>('default_set', { kind, value }),
  pluginsList: () => call<PluginInfo[]>('plugins_list'),
  panelStatus: (key: string) => call<SummaryLine[]>('panel_status', { key }),
  themeColors: () => call<Record<string, string>>('theme_colors')
};

export function asCmdError(e: unknown): CmdError {
  if (e && typeof e === 'object' && 'code' in e) return e as CmdError;
  return { code: 'error', message: String(e) };
}
