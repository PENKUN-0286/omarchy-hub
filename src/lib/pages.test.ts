import { describe, expect, it } from 'vitest';
import { searchPages } from './pages';

describe('searchPages', () => {
  it('puts a title match before a keyword match', () => {
    expect(searchPages('プロファイル')[0].id).toBe('profiles');
  });
  it('returns everything for an empty query', () => {
    expect(searchPages('  ').length).toBeGreaterThan(10);
  });
});
