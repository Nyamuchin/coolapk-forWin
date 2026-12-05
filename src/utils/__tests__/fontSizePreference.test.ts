import { describe, expect, it } from 'vitest';
import {
  DEFAULT_FONT_SIZE,
  LEGACY_DEFAULT_FONT_SIZE,
  resolveFontSize,
} from '../fontSizePreference';

describe('fontSizePreference', () => {
  it('migrates the legacy 15px default only once', () => {
    expect(resolveFontSize(LEGACY_DEFAULT_FONT_SIZE, undefined)).toBe(DEFAULT_FONT_SIZE);
    expect(resolveFontSize(LEGACY_DEFAULT_FONT_SIZE, false)).toBe(DEFAULT_FONT_SIZE);
  });

  it('keeps a deliberate 15px choice made after the migration', () => {
    expect(resolveFontSize(LEGACY_DEFAULT_FONT_SIZE, true)).toBe(LEGACY_DEFAULT_FONT_SIZE);
  });

  it('leaves other sizes untouched', () => {
    expect(resolveFontSize(17, undefined)).toBe(17);
    expect(resolveFontSize(12, false)).toBe(12);
    expect(resolveFontSize(20, true)).toBe(20);
  });

  it('falls back to the Fluent body size for missing or non-numeric input', () => {
    expect(resolveFontSize(undefined, true)).toBe(DEFAULT_FONT_SIZE);
    expect(resolveFontSize('15', true)).toBe(DEFAULT_FONT_SIZE);
    expect(resolveFontSize(Number.NaN, true)).toBe(DEFAULT_FONT_SIZE);
  });
});
