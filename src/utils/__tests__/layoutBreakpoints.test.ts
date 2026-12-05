import { describe, expect, it } from 'vitest';
import {
  FEED_SPLIT_ARTICLE_MIN_WIDTH,
  FEED_SPLIT_ARTICLE_LEFT_WIDTH,
  FEED_SPLIT_LEFT_WIDTH,
  FEED_SPLIT_MIN_WIDTH,
  NAV_EXPANDED_MIN_WIDTH,
  feedSplitLeftWidth,
  feedSplitMinWidth,
  isCompactNavigation,
} from '../layoutBreakpoints';

describe('布局断点与 UWP 规格一致', () => {
  it('导航栏在 1008 以下收起，边界值按「展开包含 1008」处理', () => {
    expect(isCompactNavigation(NAV_EXPANDED_MIN_WIDTH)).toBe(false);
    expect(isCompactNavigation(NAV_EXPANDED_MIN_WIDTH - 1)).toBe(true);
    expect(isCompactNavigation(1440)).toBe(false);
    // 旧实现用 1100，1280 宽笔记本上会误收；这里锁住回归。
    expect(isCompactNavigation(1280)).toBe(false);
  });

  it('详情页普通动态按 804、图文按 876 分栏', () => {
    expect(feedSplitMinWidth(false)).toBe(FEED_SPLIT_MIN_WIDTH);
    expect(feedSplitMinWidth(true)).toBe(FEED_SPLIT_ARTICLE_MIN_WIDTH);
    expect(feedSplitMinWidth(false)).toBe(804);
    expect(feedSplitMinWidth(true)).toBe(876);
  });

  it('左栏默认宽度普通动态 420、图文 520', () => {
    expect(feedSplitLeftWidth(false)).toBe(FEED_SPLIT_LEFT_WIDTH);
    expect(feedSplitLeftWidth(true)).toBe(FEED_SPLIT_ARTICLE_LEFT_WIDTH);
    expect(feedSplitLeftWidth(false)).toBe(420);
    expect(feedSplitLeftWidth(true)).toBe(520);
  });
});
