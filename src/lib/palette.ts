import { t } from './i18n.svelte';
// Turns the dominant colors of an image into a full Omarchy colors.toml palette.
// Deterministic: the same pixels always give the same theme.

export type RGB = [number, number, number];
export type Palette = Record<string, string>;

export function rgbToHsl([r, g, b]: RGB): [number, number, number] {
  r /= 255; g /= 255; b /= 255;
  const max = Math.max(r, g, b), min = Math.min(r, g, b);
  const l = (max + min) / 2;
  const d = max - min;
  if (d === 0) return [0, 0, l];
  const s = d / (1 - Math.abs(2 * l - 1));
  let h = max === r ? ((g - b) / d) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  h *= 60;
  return [h < 0 ? h + 360 : h, s, l];
}

export function hslToHex(h: number, s: number, l: number): string {
  h = ((h % 360) + 360) % 360;
  s = Math.min(1, Math.max(0, s));
  l = Math.min(1, Math.max(0, l));
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = l - c / 2;
  const [r, g, b] = h < 60 ? [c, x, 0] : h < 120 ? [x, c, 0] : h < 180 ? [0, c, x] : h < 240 ? [0, x, c] : h < 300 ? [x, 0, c] : [c, 0, x];
  const to = (v: number) => Math.round((v + m) * 255).toString(16).padStart(2, '0');
  return `#${to(r)}${to(g)}${to(b)}`;
}

/** k-means over RGB pixels (RGBA bytes in, transparent pixels ignored). Returns centers by size. */
export function dominantColors(data: ArrayLike<number>, k = 8, maxSamples = 4000): { color: RGB; weight: number }[] {
  const px: RGB[] = [];
  const total = Math.floor(data.length / 4);
  const stride = Math.max(1, Math.floor(total / maxSamples));
  for (let i = 0; i < total; i += stride) {
    if (data[i * 4 + 3] >= 128) px.push([data[i * 4], data[i * 4 + 1], data[i * 4 + 2]]);
  }
  if (!px.length) return [];
  const dist = (a: RGB, b: RGB) => (a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2;
  // Farthest-point start keeps rare accent colors alive and needs no randomness.
  const centers: RGB[] = [px[0]];
  while (centers.length < Math.min(k, px.length)) {
    let best = px[0], bd = -1;
    for (const p of px) {
      const d = Math.min(...centers.map((c) => dist(c, p)));
      if (d > bd) { bd = d; best = p; }
    }
    if (bd <= 0) break;
    centers.push(best);
  }
  const count = new Array(centers.length).fill(0);
  for (let iter = 0; iter < 12; iter++) {
    const sum = centers.map(() => [0, 0, 0]);
    count.fill(0);
    for (const p of px) {
      let bi = 0, bd = Infinity;
      centers.forEach((c, i) => { const d = dist(c, p); if (d < bd) { bd = d; bi = i; } });
      sum[bi][0] += p[0]; sum[bi][1] += p[1]; sum[bi][2] += p[2]; count[bi]++;
    }
    centers.forEach((c, i) => { if (count[i]) centers[i] = [sum[i][0] / count[i], sum[i][1] / count[i], sum[i][2] / count[i]]; });
  }
  return centers.map((color, i) => ({ color, weight: count[i] / px.length })).filter((c) => c.weight > 0).sort((a, b) => b.weight - a.weight);
}

// Hue and strength of each terminal color. The image only decides how vivid they are.
const HUES: Record<string, number> = { red: 355, orange: 25, yellow: 48, green: 125, cyan: 190, blue: 218, magenta: 290, brown: 32 };

export function buildPalette(colors: { color: RGB; weight: number }[], mode: 'dark' | 'light'): Palette {
  const hsl = colors.map((c) => ({ ...c, hsl: rgbToHsl(c.color) }));
  if (!hsl.length) throw new Error(t('画像から色を取り出せませんでした'));
  // Accent: the most colorful cluster that is not near black or white, weighted by how much of the image it fills.
  const vivid = hsl
    .filter((c) => c.hsl[2] > 0.2 && c.hsl[2] < 0.85)
    .sort((a, b) => b.hsl[1] * (0.5 + Math.sqrt(b.weight)) - a.hsl[1] * (0.5 + Math.sqrt(a.weight)))[0] ?? hsl[0];
  const [ah, as] = vivid.hsl;
  const accentS = Math.min(0.85, Math.max(0.45, as));
  const dark = mode === 'dark';
  const sorted = [...hsl].sort((a, b) => a.hsl[2] - b.hsl[2]);
  const tint = (dark ? sorted[0] : sorted[sorted.length - 1]).hsl;
  const th = tint[1] > 0.05 ? tint[0] : ah;
  const ts = Math.min(0.3, tint[1]);
  const lum = (l: number) => (dark ? l : 1 - l);
  const bg = (l: number) => hslToHex(th, ts, lum(l));
  const fg = (l: number) => hslToHex(th, Math.min(0.12, ts), lum(l));
  const p: Palette = {
    accent: hslToHex(ah, accentS, dark ? 0.6 : 0.45),
    selection: hslToHex(ah, accentS * 0.7, dark ? 0.22 : 0.82),
    muted: hslToHex(th, ts * 0.5, dark ? 0.3 : 0.7),
    background: bg(0.08),
    dark_background: bg(0.05),
    darker_background: bg(0.02),
    lighter_background: bg(0.13),
    foreground: fg(0.82),
    dark_foreground: fg(0.5),
    light_foreground: fg(0.88),
    bright_foreground: fg(0.94)
  };
  const base = dark ? 0.6 : 0.42;
  const sat = Math.min(0.7, accentS);
  for (const [name, hue] of Object.entries(HUES)) {
    const brown = name === 'brown';
    p[name] = hslToHex(hue, brown ? sat * 0.45 : sat, brown ? base - 0.15 : base);
    if (!brown) p[`bright_${name}`] = hslToHex(hue, Math.min(0.9, sat + 0.1), Math.min(0.85, base + 0.12));
  }
  delete p.bright_orange;
  p.blue = hslToHex(HUES.blue, sat, base);
  return p;
}

export function paletteFromPixels(data: ArrayLike<number>, mode: 'dark' | 'light'): Palette {
  return buildPalette(dominantColors(data), mode);
}
