/**
 * Windows 版的布局断点。
 *
 * 取值直接对齐 UWP `NavigationView` 的展开/紧凑切换宽度：原生控件在
 * 1008px 以下把导航栏收成图标条，低于 641px 才进入最小态。本客户端只发
 * 布 Windows 桌面版，窗口最小宽度锁在 800px（见 `tauri.windows.conf.json`），
 * 因此实际只会用到「展开 / 紧凑」两态，641 那一档仅作规格记录。
 *
 * 之前桌面版把紧凑阈值写成 1100，比原生控件早了近 100px，1280 宽的笔记本
 * 上侧栏会莫名收成图标条；集中到这里之后所有调用方共用同一个数字。
 */

/** 导航栏保持展开标签的最小窗口宽度。 */
export const NAV_EXPANDED_MIN_WIDTH = 1008;

/** 导航栏收成图标条的窗口宽度上限（含）。 */
export const NAV_COMPACT_MAX_WIDTH = NAV_EXPANDED_MIN_WIDTH - 1;

/** UWP 最小态阈值，仅作规格记录。 */
export const NAV_MINIMAL_MAX_WIDTH = 640;

/** 主窗口允许的最小尺寸，避免出现手机布局。与 Rust 侧 `MIN_WINDOW_W` / `MIN_WINDOW_H` 保持一致。 */
export const WINDOW_MIN_WIDTH = 800;
export const WINDOW_MIN_HEIGHT = 600;

/** 当前窗口宽度下导航栏是否应显示为紧凑图标条。 */
export function isCompactNavigation(width: number): boolean {
  return width < NAV_EXPANDED_MIN_WIDTH;
}

/**
 * 详情页并排分栏的最小可用宽度。
 *
 * 数字来自 UWP `FeedShellPage` 的 `TwoPaneView.MinWideModeWidth`：普通动态 804，
 * 图文长文章 876（文章左侧要放更宽的头图与标题）。低于该宽度就回退单栏，
 * 把评论收到正文下方，和原生控件的行为一致。
 */
export const FEED_SPLIT_MIN_WIDTH = 804;
export const FEED_SPLIT_ARTICLE_MIN_WIDTH = 876;

/** 分栏左侧（正文）的默认宽度，同样对齐 UWP 的 `Pane1Length`。 */
export const FEED_SPLIT_LEFT_WIDTH = 420;
export const FEED_SPLIT_ARTICLE_LEFT_WIDTH = 520;

/** 右侧评论栏至少要留出的宽度，低于它时优先压缩左侧。 */
export const FEED_SPLIT_RIGHT_MIN_WIDTH = 320;

/** 左侧正文栏的拖动下限，再窄正文就挤成一条了。 */
export const FEED_SPLIT_LEFT_MIN_WIDTH = 360;

/** 按动态类型返回分栏所需的最小窗口宽度。 */
export function feedSplitMinWidth(isArticle: boolean): number {
  return isArticle ? FEED_SPLIT_ARTICLE_MIN_WIDTH : FEED_SPLIT_MIN_WIDTH;
}

/** 按动态类型返回左侧正文栏的默认宽度。 */
export function feedSplitLeftWidth(isArticle: boolean): number {
  return isArticle ? FEED_SPLIT_ARTICLE_LEFT_WIDTH : FEED_SPLIT_LEFT_WIDTH;
}
