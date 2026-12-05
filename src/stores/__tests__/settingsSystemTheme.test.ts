import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { nextTick } from 'vue';
import { flushPromises } from '@vue/test-utils';
import { invoke } from '@tauri-apps/api/core';
import { useSettingsStore } from '../settings';

vi.mock('@tauri-apps/plugin-store', () => ({
  Store: { load: vi.fn().mockRejectedValue(new Error('use local defaults')) },
}));

// Windows 版只跟随系统深浅色与用户手动选择，不再有 Linux 桌面环境的 portal 监听，
// 因此这里的用例只覆盖剩下的三条路径：手动指定、跟随系统、按时间段切换。
describe('system theme', () => {
  let store: ReturnType<typeof useSettingsStore> | undefined;
  const settle = async () => { await flushPromises(); await nextTick(); };
  beforeEach(() => {
    vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    (window as any).__TAURI_INTERNALS__ = {};
    document.documentElement.removeAttribute('data-theme');
    vi.mocked(invoke).mockResolvedValue(undefined);
  });
  afterEach(() => {
    store?.$dispose();
    store = undefined;
    delete (window as any).__TAURI_INTERNALS__;
    vi.restoreAllMocks();
    vi.mocked(invoke).mockResolvedValue(undefined);
  });

  it('applies the system preference and tells the native window', async () => {
    vi.spyOn(window, 'matchMedia').mockReturnValue({ matches: true, addEventListener: vi.fn(), removeEventListener: vi.fn() } as any);
    store = useSettingsStore();
    await settle();
    expect(store.settings.theme).toBe('system');
    expect(store.resolvedTheme).toBe('dark');
    expect(document.documentElement.getAttribute('data-theme')).toBe('dark');
    // 跟随系统时传 null，由 Rust 侧按系统深浅色决定材质与底色。
    expect(invoke).toHaveBeenCalledWith('set_window_theme', { theme: null });
  });

  it('keeps a manual choice away from the system preference', async () => {
    vi.spyOn(window, 'matchMedia').mockReturnValue({ matches: true, addEventListener: vi.fn(), removeEventListener: vi.fn() } as any);
    store = useSettingsStore();
    await settle();
    store.setTheme('light');
    await settle();
    expect(store.resolvedTheme).toBe('light');
    expect(document.documentElement.hasAttribute('data-theme')).toBe(false);
    expect(invoke).toHaveBeenLastCalledWith('set_window_theme', { theme: 'light' });
  });

  it('switches scheduled themes at midnight-spanning boundaries and rechecks after resume', async () => {
    store = useSettingsStore();
    await settle();
    vi.useFakeTimers();
    try {
      vi.setSystemTime(new Date(2026, 10, 30, 21, 59, 59));
      store.setTheme('scheduled');
      await nextTick();
      expect(store.resolvedTheme).toBe('light');
      await vi.advanceTimersByTimeAsync(1000);
      expect(store.resolvedTheme).toBe('dark');
      expect(invoke).toHaveBeenLastCalledWith('set_window_theme', { theme: 'dark' });
      vi.setSystemTime(new Date(2026, 11, 1, 6, 0, 0));
      window.dispatchEvent(new Event('focus'));
      expect(store.resolvedTheme).toBe('light');
      expect(vi.mocked(invoke).mock.calls.filter(([name]) => name === 'set_window_theme').at(-1)).toEqual(['set_window_theme', { theme: 'light' }]);
      store.settings.nightModeStart = '06:00';
      await nextTick();
      expect(store.resolvedTheme).toBe('light');
    } finally {
      store.$dispose();
      store = undefined;
      vi.useRealTimers();
    }
  });
});
