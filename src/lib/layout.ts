// Pure helpers for the menu bar editor. The UI never mutates a layout in place.
export type Layout<T = string> = Record<string, T[]>;
export interface Slot { section: string; index: number }

export function cloneLayout<T>(l: Layout<T>): Layout<T> {
  return Object.fromEntries(Object.entries(l).map(([k, v]) => [k, [...v]]));
}

/** Move one widget. `to.index` is the insertion slot in the destination as it looks before the move. */
export function moveWidget<T>(layout: Layout<T>, from: Slot, to: Slot): Layout<T> {
  const out = cloneLayout(layout);
  const src = out[from.section];
  if (!src || from.index < 0 || from.index >= src.length || !(to.section in out)) return layout;
  const [item] = src.splice(from.index, 1);
  let idx = to.index;
  if (from.section === to.section && from.index < idx) idx -= 1;
  const dst = out[to.section];
  dst.splice(Math.max(0, Math.min(idx, dst.length)), 0, item);
  return out;
}

export function removeWidget<T>(layout: Layout<T>, at: Slot): Layout<T> {
  const out = cloneLayout(layout);
  out[at.section]?.splice(at.index, 1);
  return out;
}

export function addWidget<T>(layout: Layout<T>, section: string, item: T): Layout<T> {
  const out = cloneLayout(layout);
  (out[section] ??= []).push(item);
  return out;
}

export function replaceWidget<T>(layout: Layout<T>, at: Slot, item: T): Layout<T> {
  const out = cloneLayout(layout);
  if (out[at.section] && at.index >= 0 && at.index < out[at.section].length) out[at.section][at.index] = item;
  return out;
}

export function sameLayout<T>(a: Layout<T>, b: Layout<T>): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** Keyboard step: left/right inside a section, up/down to the neighbouring section (appended). */
export function stepWidget<T>(layout: Layout<T>, order: string[], at: Slot, dir: 'left' | 'right' | 'up' | 'down'): { layout: Layout<T>; to: Slot } | null {
  const len = layout[at.section].length;
  if (dir === 'left') return at.index > 0 ? { layout: moveWidget(layout, at, { section: at.section, index: at.index - 1 }), to: { section: at.section, index: at.index - 1 } } : null;
  if (dir === 'right') return at.index < len - 1 ? { layout: moveWidget(layout, at, { section: at.section, index: at.index + 2 }), to: { section: at.section, index: at.index + 1 } } : null;
  const pos = order.indexOf(at.section) + (dir === 'up' ? -1 : 1);
  if (pos < 0 || pos >= order.length) return null;
  const section = order[pos];
  const index = layout[section].length;
  return { layout: moveWidget(layout, at, { section, index }), to: { section, index } };
}

/** Parse what a user typed for an option: true/false, a number, otherwise text. */
export function parseOptionValue(raw: string): string | number | boolean {
  const t = raw.trim();
  if (t === 'true') return true;
  if (t === 'false') return false;
  if (t !== '' && /^-?\d+(\.\d+)?$/.test(t)) return Number(t);
  return raw;
}
