import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { en } from './locales/en';

const JA = /[぀-ヿ一-鿿]/;

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((n) => {
    const p = join(dir, n);
    if (statSync(p).isDirectory()) return n === 'locales' ? [] : files(p);
    return /\.(svelte|ts)$/.test(n) && !n.endsWith('.test.ts') ? [p] : [];
  });
}

// Files whose Japanese text is data, not UI: search keywords, browser-only mock data.
// Field labels are built in Rust and translated by the UI.
const RUST = readFileSync('crates/core/src/targets/shell_toml.rs', 'utf8');

const SKIP = new Set(['backend.ts']);

describe('translations', () => {
  const src = files('src').filter((f) => !SKIP.has(f.split('/').pop()!));

  it('has an English entry for every Japanese string in t()', () => {
    const missing: string[] = [];
    for (const f of src) {
      const text = readFileSync(f, 'utf8');
      for (const m of text.matchAll(/t\(\s*([^)]*?)\s*(?:,\s*\{[^}]*\})?\)/g)) {
        for (const q of m[1].matchAll(/'((?:[^'\\]|\\.)*)'/g)) if (JA.test(q[1]) && !(q[1] in en)) missing.push(`${f}: ${q[1]}`);
      }
    }
    expect(missing).toEqual([]);
  });

  it('leaves no Japanese outside t()', () => {
    const left: string[] = [];
    for (const f of src) {
      let text = readFileSync(f, 'utf8');
      text = text.replace(/<style[\s\S]*?<\/style>/g, '').replace(/<!--[\s\S]*?-->/g, '').replace(/\/\*[\s\S]*?\*\//g, '');
      text = text.replace(/t\(\s*(?:'(?:[^'\\]|\\.)*'|[^)]*?'(?:[^'\\]|\\.)*'[^)]*?)\s*(?:,\s*\{[^}]*\})?\)/g, 't()');
      for (const line of text.split('\n')) {
        const l = line.replace(/\/\/.*$/, '');
        if (JA.test(l) && !/keywords:/.test(l) && !/>日本語</.test(l) && !/title: '/.test(l) && !/label: '/.test(l)) left.push(`${f}: ${l.trim()}`);
      }
    }
    expect(left).toEqual([]);
  });

  it('translates every label the Rust core sends', () => {
    const labels = [...RUST.matchAll(/label: "([^"]+)"/g)].map((m) => m[1]);
    expect(labels.length).toBeGreaterThan(5);
    expect(labels.filter((l) => JA.test(l) && !(l in en))).toEqual([]);
  });

  it('has no unused English entries', () => {
    const all = src.map((f) => readFileSync(f, 'utf8')).join('\n') + readFileSync('src/lib/backend.ts', 'utf8') + RUST;
    const unused = Object.keys(en).filter((k) => !all.includes(k));
    expect(unused).toEqual([]);
  });
});
