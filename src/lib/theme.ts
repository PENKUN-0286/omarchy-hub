// Map the active theme's colors.toml keys to this app's CSS variables.
const MAP: Record<string, string> = {
  background: '--bg', darker_background: '--bg-dark', lighter_background: '--bg-light',
  foreground: '--fg', muted: '--muted', accent: '--accent',
  red: '--red', green: '--green', yellow: '--yellow', cyan: '--cyan', magenta: '--magenta'
};

export function applyTheme(colors: Record<string, string>, root: HTMLElement = document.documentElement) {
  for (const [key, cssVar] of Object.entries(MAP)) {
    if (colors[key]) root.style.setProperty(cssVar, colors[key]);
  }
  // Native controls (select popups, number spinners) follow the theme's light/dark mode.
  root.dataset.mode = colors.mode === 'light' ? 'light' : 'dark';
  root.style.colorScheme = colors.mode === 'light' ? 'light' : 'dark';
}
