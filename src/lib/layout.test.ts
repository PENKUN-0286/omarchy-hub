import { describe, expect, it } from 'vitest';
import { addWidget, moveWidget, parseOptionValue, removeWidget, replaceWidget, sameLayout, stepWidget, type Layout } from './layout';

const base = (): Layout => ({ left: ['a', 'b', 'c'], right: ['x'], tray: [] });

describe('moveWidget', () => {
  it('moves forward inside a section (slot is before removal)', () => {
    expect(moveWidget(base(), { section: 'left', index: 0 }, { section: 'left', index: 3 }).left).toEqual(['b', 'c', 'a']);
  });
  it('moves backward inside a section', () => {
    expect(moveWidget(base(), { section: 'left', index: 2 }, { section: 'left', index: 0 }).left).toEqual(['c', 'a', 'b']);
  });
  it('dropping in the same place changes nothing', () => {
    expect(sameLayout(moveWidget(base(), { section: 'left', index: 1 }, { section: 'left', index: 1 }), base())).toBe(true);
    expect(sameLayout(moveWidget(base(), { section: 'left', index: 1 }, { section: 'left', index: 2 }), base())).toBe(true);
  });
  it('moves across sections', () => {
    const r = moveWidget(base(), { section: 'left', index: 1 }, { section: 'tray', index: 0 });
    expect(r.left).toEqual(['a', 'c']);
    expect(r.tray).toEqual(['b']);
  });
  it('does not mutate its input and ignores bad slots', () => {
    const l = base();
    moveWidget(l, { section: 'left', index: 0 }, { section: 'right', index: 0 });
    expect(l).toEqual(base());
    expect(moveWidget(l, { section: 'left', index: 9 }, { section: 'right', index: 0 })).toBe(l);
    expect(moveWidget(l, { section: 'left', index: 0 }, { section: 'nope', index: 0 })).toBe(l);
  });
});

describe('add / remove / step', () => {
  it('adds and removes', () => {
    expect(addWidget(base(), 'tray', 'z').tray).toEqual(['z']);
    expect(removeWidget(base(), { section: 'left', index: 1 }).left).toEqual(['a', 'c']);
  });
  it('steps with the keyboard', () => {
    const order = ['left', 'right', 'tray'];
    expect(stepWidget(base(), order, { section: 'left', index: 0 }, 'right')?.layout.left).toEqual(['b', 'a', 'c']);
    expect(stepWidget(base(), order, { section: 'left', index: 0 }, 'left')).toBeNull();
    const down = stepWidget(base(), order, { section: 'left', index: 2 }, 'down')!;
    expect(down.layout.right).toEqual(['x', 'c']);
    expect(down.to).toEqual({ section: 'right', index: 1 });
    expect(stepWidget(base(), order, { section: 'tray', index: 0 }, 'down')).toBeNull();
  });
});

describe('widget objects and option values', () => {
  it('moves and replaces object widgets without touching the input', () => {
    const l = { a: [{ id: 'x', format: 'HH' }], b: [] as { id: string; format?: string }[] };
    const m = moveWidget(l, { section: 'a', index: 0 }, { section: 'b', index: 0 });
    expect(m.b[0]).toEqual({ id: 'x', format: 'HH' });
    expect(l.a).toHaveLength(1);
    expect(replaceWidget(l, { section: 'a', index: 0 }, { id: 'x', format: 'mm' }).a[0].format).toBe('mm');
    expect(replaceWidget(l, { section: 'a', index: 5 }, { id: 'y' }).a[0].id).toBe('x');
  });
  it('parses typed option values', () => {
    expect(parseOptionValue('true')).toBe(true);
    expect(parseOptionValue('false')).toBe(false);
    expect(parseOptionValue('12')).toBe(12);
    expect(parseOptionValue('-1.5')).toBe(-1.5);
    expect(parseOptionValue('HH:mm')).toBe('HH:mm');
    expect(parseOptionValue('')).toBe('');
    expect(parseOptionValue('1e3')).toBe('1e3');
  });
});
