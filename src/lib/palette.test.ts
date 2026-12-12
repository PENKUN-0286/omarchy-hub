import { describe, expect, it } from 'vitest';
import { dominantColors, hslToHex, paletteFromPixels, rgbToHsl } from './palette';

const KEYS = ['accent','selection','muted','background','dark_background','darker_background','lighter_background','foreground','dark_foreground','light_foreground','bright_foreground','red','yellow','orange','green','cyan','blue','magenta','brown','bright_red','bright_yellow','bright_green','bright_cyan','bright_blue','bright_magenta'];

function image(parts: [number[], number][]): Uint8ClampedArray {
  const out: number[] = [];
  for (const [c, n] of parts) for (let i = 0; i < n; i++) out.push(c[0], c[1], c[2], 255);
  return Uint8ClampedArray.from(out);
}

describe('palette', () => {
  it('round trips hsl', () => {
    expect(hslToHex(...rgbToHsl([255, 0, 0]))).toBe('#ff0000');
    expect(hslToHex(...rgbToHsl([30, 60, 90]))).toBe('#1e3c5a');
  });

  it('finds the big and the small cluster', () => {
    const d = dominantColors(image([[[10, 10, 10], 900], [[250, 80, 20], 100]]), 4);
    expect(d[0].color.map(Math.round)).toEqual([10, 10, 10]);
    expect(d.some((c) => Math.abs(c.color[0] - 250) < 2)).toBe(true);
  });

  it('ignores transparent pixels and handles an empty image', () => {
    expect(dominantColors(Uint8ClampedArray.from([1, 2, 3, 0]))).toEqual([]);
    expect(() => paletteFromPixels(new Uint8ClampedArray(0), 'dark')).toThrow();
  });

  it('builds all 25 colors, dark is darker than light, accent follows the image', () => {
    const img = image([[[20, 24, 40], 800], [[230, 90, 40], 200]]);
    const dark = paletteFromPixels(img, 'dark');
    const light = paletteFromPixels(img, 'light');
    expect(Object.keys(dark).sort()).toEqual([...KEYS].sort());
    for (const v of Object.values(dark)) expect(v).toMatch(/^#[0-9a-f]{6}$/);
    expect(rgbToHsl(hexToRgb(dark.background))[2]).toBeLessThan(0.15);
    expect(rgbToHsl(hexToRgb(light.background))[2]).toBeGreaterThan(0.85);
    expect(Math.abs(rgbToHsl(hexToRgb(dark.accent))[0] - 15)).toBeLessThan(20);
  });

  it('keeps text readable against the background in both modes', () => {
    const img = image([[[20, 24, 40], 800], [[230, 90, 40], 200]]);
    for (const mode of ['dark', 'light'] as const) {
      const p = paletteFromPixels(img, mode);
      const gap = Math.abs(rgbToHsl(hexToRgb(p.foreground))[2] - rgbToHsl(hexToRgb(p.background))[2]);
      expect(gap).toBeGreaterThan(0.6);
    }
  });

  it('gives a grey image a usable palette', () => {
    const p = paletteFromPixels(image([[[128, 128, 128], 100]]), 'dark');
    expect(p.accent).toMatch(/^#/);
    expect(Object.keys(p).length).toBe(25);
  });
});

function hexToRgb(h: string): [number, number, number] {
  return [parseInt(h.slice(1, 3), 16), parseInt(h.slice(3, 5), 16), parseInt(h.slice(5, 7), 16)];
}
