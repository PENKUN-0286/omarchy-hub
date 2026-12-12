export type PageId = 'home' | 'network' | 'bluetooth' | 'audio' | 'display' | 'power' | 'bar' | 'plugins' | 'themes' | 'idle' | 'defaults' | 'appearance' | 'keybinds' | 'hyprland' | 'profiles' | 'menuext' | 'update' | 'history';

export interface PageDef {
  id: PageId;
  title: string;
  group: 'hub' | 'editor' | 'app';
  /** Extra words the global search matches (Japanese and English). */
  keywords: string[];
}

/** Sidebar icon: a theme color name and a 24x24 stroke path. */
export interface PageIcon { color: 'accent' | 'green' | 'red' | 'yellow' | 'cyan' | 'magenta' | 'muted'; d: string }
export const ICONS: Record<PageId, PageIcon> = {
  home: { color: 'muted', d: 'M3 11l9-8 9 8M5 10v10h5v-6h4v6h5V10' },
  network: { color: 'accent', d: 'M2 9a15 15 0 0120 0M5 12.5a10 10 0 0114 0M8.5 16a5 5 0 017 0M12 19.5h.01' },
  bluetooth: { color: 'accent', d: 'M7 7l10 10-5 4V3l5 4L7 17' },
  audio: { color: 'red', d: 'M4 9v6h4l5 4V5L8 9zM16.5 8.5a5 5 0 010 7M19 6a8.5 8.5 0 010 12' },
  display: { color: 'cyan', d: 'M3 4h18v12H3zM8 20h8M12 16v4' },
  power: { color: 'green', d: 'M13 2L4 14h7l-1 8 9-12h-7z' },
  bar: { color: 'magenta', d: 'M3 5h18v5H3zM3 14h10M3 18h6' },
  plugins: { color: 'yellow', d: 'M9 3v4M15 3v4M6 7h12v5a6 6 0 01-12 0zM12 18v3' },
  themes: { color: 'magenta', d: 'M12 3a9 9 0 100 18c1.5 0 2-1 1.5-2s0-2 1.5-2h2a4 4 0 004-4c0-5-4.5-10-9-10zM7.5 11h.01M10 7.5h.01M14.5 7.5h.01' },
  idle: { color: 'accent', d: 'M5 11h14v9H5zM8 11V7a4 4 0 018 0v4' },
  keybinds: { color: 'muted', d: 'M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M7 14h10' },
  hyprland: { color: 'cyan', d: 'M12 3l9 5v8l-9 5-9-5V8zM12 12l9-4M12 12v9M12 12L3 8' },
  appearance: { color: 'green', d: 'M5 20L12 4l7 16M8 14h8' },
  defaults: { color: 'yellow', d: 'M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1L3.2 9.5l6.1-.9z' },
  menuext: { color: 'accent', d: 'M4 6h16M4 12h16M4 18h10M18 16v4M16 18h4' },
  update: { color: 'green', d: 'M12 4v11M7 11l5 5 5-5M5 20h14' },
  profiles: { color: 'red', d: 'M12 12a4 4 0 100-8 4 4 0 000 8zM4 21a8 8 0 0116 0' },
  history: { color: 'muted', d: 'M3 12a9 9 0 109-9 9 9 0 00-7 3.5M3 4v5h5M12 8v4l3 2' }
};

export const PAGES: PageDef[] = [
  { id: 'home', title: 'ホーム', group: 'app', keywords: ['home', 'search', '検索'] },
  { id: 'network', title: 'ネットワーク', group: 'hub', keywords: ['network', 'wifi', 'wi-fi', 'ethernet', 'dns'] },
  { id: 'bluetooth', title: 'Bluetooth', group: 'hub', keywords: ['bluetooth', 'ペアリング'] },
  { id: 'audio', title: 'サウンド', group: 'hub', keywords: ['audio', 'sound', '音量', 'マイク'] },
  { id: 'display', title: 'ディスプレイ', group: 'hub', keywords: ['display', 'monitor', '解像度', 'スケール'] },
  { id: 'power', title: '電源', group: 'hub', keywords: ['power', 'battery', 'バッテリー', 'プロファイル'] },
  { id: 'bar', title: 'メニューバー', group: 'editor', keywords: ['bar', 'menu bar', '位置', 'position', 'top', 'bottom'] },
  { id: 'plugins', title: 'プラグイン', group: 'editor', keywords: ['plugin', 'plugins', 'widget', 'ウィジェット', '拡張', '有効', '無効'] },
  { id: 'themes', title: 'テーマ', group: 'editor', keywords: ['theme', 'color', 'colors', '色', 'カラー', '配色', 'palette', 'dark', 'light', 'ライト', 'ダーク'] },
  { id: 'idle', title: 'アイドル/ロック', group: 'editor', keywords: ['idle', 'lock', 'screensaver', 'スクリーンセーバー', 'ロック', '自動'] },
  { id: 'keybinds', title: 'キーバインド', group: 'editor', keywords: ['keybind', 'keybinding', 'shortcut', 'bind', 'キー', 'ショートカット', '割り当て'] },
  { id: 'hyprland', title: '入力・見た目（Hyprland）', group: 'editor', keywords: ['hyprland', 'input', 'looknfeel', 'touchpad', 'gaps', 'border', 'キーボード配列', 'タッチパッド', '入力', 'ゲージ', '枠'] },
  { id: 'appearance', title: '外観', group: 'editor', keywords: ['appearance', 'font', 'size', 'spacing', 'opacity', 'フォント', '文字サイズ', '余白', '不透明', 'バーの高さ'] },
  { id: 'defaults', title: 'デフォルトアプリ', group: 'editor', keywords: ['default', 'browser', 'editor', 'terminal', 'ブラウザ', 'エディタ', 'ターミナル', '既定'] },
  { id: 'menuext', title: 'メニュー拡張', group: 'editor', keywords: ['menu', 'extension', 'omarchy menu', 'メニュー', '拡張', '項目'] },
  { id: 'update', title: 'アップデート', group: 'app', keywords: ['update', 'upgrade', 'channel', 'version', '更新', 'チャンネル', 'バージョン'] },
  { id: 'profiles', title: 'プロファイル', group: 'app', keywords: ['profile', 'export', 'import', 'backup', 'エクスポート', 'インポート', 'バックアップ', '設定一式'] },
  { id: 'history', title: '履歴と復元', group: 'app', keywords: ['history', 'restore', 'rollback', '元に戻す', '復元'] }
];

export function searchPages(query: string): PageDef[] {
  const q = query.trim().toLowerCase();
  if (!q) return PAGES;
  const hit = (p: PageDef) => [p.title, ...p.keywords].some((w) => w.toLowerCase().includes(q));
  // A title match outranks a keyword match.
  const rank = (p: PageDef) => (p.title.toLowerCase().includes(q) ? 0 : 1);
  return PAGES.filter(hit).sort((a, b) => rank(a) - rank(b));
}
