import { describe, expect, it } from 'vitest';
import { defineComponent, h, nextTick, ref } from 'vue';
import { mount } from '@vue/test-utils';
import { shyHeaderProgress, shyHeaderThreshold, useShyHeader } from '../useShyHeader';

describe('收缩吸顶头的阈值换算', () => {
  it('阈值取大区高度减去吸顶条停靠高度，负数与非法值回落到 0', () => {
    expect(shyHeaderThreshold(420, 48)).toBe(372);
    expect(shyHeaderThreshold(420)).toBe(420);
    expect(shyHeaderThreshold(40, 48)).toBe(0);
    expect(shyHeaderThreshold(Number.NaN, 48)).toBe(0);
    expect(shyHeaderThreshold(420.6, 0)).toBe(421);
  });
  it('进度在阈值区间内线性增长，越界时夹在 0 与 1', () => {
    expect(shyHeaderProgress(0, 400)).toBe(0);
    expect(shyHeaderProgress(100, 400)).toBe(0.25);
    expect(shyHeaderProgress(400, 400)).toBe(1);
    expect(shyHeaderProgress(900, 400)).toBe(1);
    expect(shyHeaderProgress(-10, 400)).toBe(0);
    // 大区还没测量出来时不能把吸顶条判成收缩态，否则首帧会闪一下。
    expect(shyHeaderProgress(120, 0)).toBe(1);
    expect(shyHeaderProgress(0, 0)).toBe(0);
  });
});

describe('收缩吸顶头跟随滚动容器', () => {
  function setup() {
    const scroller = document.createElement('div');
    const hero = document.createElement('div');
    const dock = document.createElement('div');
    Object.defineProperty(hero, 'offsetHeight', { configurable: true, value: 420 });
    Object.defineProperty(dock, 'offsetHeight', { configurable: true, value: 48 });
    scroller.appendChild(hero);
    scroller.appendChild(dock);
    document.body.appendChild(scroller);

    let state!: ReturnType<typeof useShyHeader>;
    const wrapper = mount(defineComponent({
      setup() {
        state = useShyHeader({ scrollContainer: ref(scroller), hero: ref(hero), dock: ref(dock) });
        return () => h('div');
      },
    }));
    return { wrapper, state, scroller };
  }

  it('挂载后按真实高度算出阈值，滚动时更新进度与完成标记', async () => {
    const { wrapper, state, scroller } = setup();
    await nextTick();
    expect(state.threshold.value).toBe(372);

    scroller.scrollTop = 186;
    scroller.dispatchEvent(new Event('scroll'));
    await nextTick();
    await new Promise(resolve => requestAnimationFrame(() => resolve(null)));
    await nextTick();
    expect(state.progress.value).toBeCloseTo(0.5, 2);
    expect(state.collapsed.value).toBe(false);

    scroller.scrollTop = 372;
    scroller.dispatchEvent(new Event('scroll'));
    await nextTick();
    await new Promise(resolve => requestAnimationFrame(() => resolve(null)));
    await nextTick();
    expect(state.progress.value).toBe(1);
    expect(state.collapsed.value).toBe(true);

    wrapper.unmount();
    scroller.remove();
  });

  it('卸载后不再响应滚动，残留事件不会抛错', async () => {
    const { wrapper, state, scroller } = setup();
    await nextTick();
    wrapper.unmount();
    scroller.scrollTop = 300;
    scroller.dispatchEvent(new Event('scroll'));
    await nextTick();
    expect(state.progress.value).toBe(0);
    scroller.remove();
  });
});
