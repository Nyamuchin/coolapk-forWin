import { onActivated, onBeforeUnmount, onDeactivated, onMounted, ref, watch, type Ref } from 'vue';

/**
 * 收缩吸顶头（ShyHeader）的换算部分。
 *
 * 规格来源是 UWP 版 ShyHeaderListView：顶部大区（封面、资料卡、大图）随滚动淡出，
 * 其下方那条 Tab 栏由 `VerticalOffsetConverter` 顶住，滚过阈值后继续随内容上移并被裁掉。
 * 桌面版把「裁掉」换成更符合鼠标操作习惯的「吸顶 + 玻璃底」，阈值算法保持一致：
 * 吸顶条在滚动内容里的布局位置，就是它开始停靠的那个 scrollTop。
 */
export function shyHeaderThreshold(heroHeight: number, dockHeight = 0): number {
  const hero = Number.isFinite(heroHeight) ? heroHeight : 0;
  const dock = Number.isFinite(dockHeight) ? dockHeight : 0;
  return Math.max(0, Math.round(hero - dock));
}

/** 0 表示完全展开，1 表示已经滚到吸顶条要停靠的位置。用于淡出大区、渐显玻璃底色。 */
export function shyHeaderProgress(scrollTop: number, threshold: number): number {
  if (!Number.isFinite(scrollTop) || scrollTop <= 0) return 0;
  if (!Number.isFinite(threshold) || threshold <= 0) return 1;
  if (scrollTop >= threshold) return 1;
  return scrollTop / threshold;
}

/**
 * 元素在滚动内容中的布局高度位置（相对祖先元素的内容原点）。
 *
 * 刻意用 offsetTop 链而不是 getBoundingClientRect：吸顶条一旦停靠，rect 会一直等于滚动偏移，
 * 再拿它算阈值就会越滚越大，窗口尺寸变化时触发重算还会把判定推倒重来。
 */
function layoutOffsetTop(element: HTMLElement, ancestor: HTMLElement): number {
  let top = 0;
  let node: HTMLElement | null = element;
  while (node) {
    if (node === ancestor) return top;
    top += node.offsetTop;
    node = node.offsetParent as HTMLElement | null;
  }
  // offsetParent 链断开（例如祖先有 transform）时退回 rect，减去当前滚动量还原成布局位置。
  return Math.round(element.getBoundingClientRect().top - ancestor.getBoundingClientRect().top + ancestor.scrollTop);
}

type ShyHeaderOptions = {
  /** 真正产生滚动的容器（不是 window）。 */
  scrollContainer: Readonly<Ref<HTMLElement | null>>;
  /** 会被滚走并淡出的顶部大区。 */
  hero?: Readonly<Ref<HTMLElement | null>>;
  /** 吸顶条自身，它在内容里的位置就是收缩阈值。 */
  dock?: Readonly<Ref<HTMLElement | null>>;
  /** 进度超过该值即视为收缩完成，默认 1。 */
  completeAt?: number;
};

/**
 * 订阅滚动容器的纵向滚动，给出收缩进度与完成标记。
 *
 * 只读取 scrollTop，用 rAF 合并同一帧内的多次滚动事件；大区和吸顶条的尺寸变化时重算阈值，
 * 因为封面图是异步加载的，首次测量时高度经常还是占位值。
 */
export function useShyHeader(options: ShyHeaderOptions) {
  const progress = ref(0);
  const collapsed = ref(false);
  const threshold = ref(0);

  let frame = 0;
  let lastScrollTop = 0;
  let observedTargets: HTMLElement[] = [];
  let observer: ResizeObserver | null = null;
  let listening: HTMLElement | null = null;

  function computeThreshold(): number {
    const scroller = options.scrollContainer.value;
    const hero = options.hero?.value;
    const dock = options.dock?.value;
    if (scroller && dock) {
      const measured = layoutOffsetTop(dock, scroller);
      // 只有吸顶条确实排在滚动内容里时才采信几何值，否则退回高度相减。
      if (measured > 0) return measured;
    }
    return shyHeaderThreshold(hero?.offsetHeight ?? 0, dock?.offsetHeight ?? 0);
  }

  function measure() {
    threshold.value = computeThreshold();
    if (typeof ResizeObserver === 'undefined') return;
    const targets = [options.hero?.value, options.dock?.value]
      .filter((item): item is HTMLElement => Boolean(item));
    // 目标没变就不重建观察器，避免每次窗口尺寸变化都打断。
    // 首帧挂载时 ref 往往还是空的，这里不能把「空数组 === 空数组」当成没变化提前返回，
    // 否则观察器永远不会装上，封面图加载完也不会补测一次。
    if (targets.length > 0
      && targets.length === observedTargets.length
      && targets.every((item, index) => item === observedTargets[index])) return;
    observer?.disconnect();
    observer = new ResizeObserver(() => {
      threshold.value = computeThreshold();
      apply(lastScrollTop);
    });
    targets.forEach(item => observer!.observe(item));
    observedTargets = targets;
  }

  function apply(scrollTop: number) {
    lastScrollTop = scrollTop;
    progress.value = shyHeaderProgress(scrollTop, threshold.value);
    collapsed.value = progress.value >= (options.completeAt ?? 1);
  }

  function flush() {
    frame = 0;
    apply(listening?.scrollTop ?? 0);
  }

  function onScroll() {
    if (frame) return;
    frame = requestAnimationFrame(flush);
  }

  function attach() {
    const element = options.scrollContainer.value;
    if (!element || element === listening) return;
    detach();
    listening = element;
    element.addEventListener('scroll', onScroll, { passive: true });
    measure();
    apply(element.scrollTop);
  }

  function detach() {
    if (frame) {
      cancelAnimationFrame(frame);
      frame = 0;
    }
    listening?.removeEventListener('scroll', onScroll);
    listening = null;
  }

  onMounted(() => {
    attach();
    measure();
  });
  // 页面内容常常是异步到达的：挂载那一刻滚动容器或吸顶条可能还没渲染出来。
  // 等它们出现后再挂监听、补测阈值，否则阈值会一直停在 0、永远不收缩。
  watch(
    [options.scrollContainer, options.dock, options.hero],
    () => {
      attach();
      measure();
      apply(options.scrollContainer.value?.scrollTop ?? 0);
    },
    { flush: 'post' },
  );
  // keep-alive 复用时滚动容器还是原来那个，重新挂监听并补一次测量即可。
  onActivated(() => {
    attach();
    measure();
  });
  onDeactivated(detach);
  onBeforeUnmount(() => {
    detach();
    observer?.disconnect();
    observer = null;
    observedTargets = [];
  });

  return { progress, collapsed, threshold, measure };
}
