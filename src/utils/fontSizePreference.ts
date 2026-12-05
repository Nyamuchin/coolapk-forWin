/**
 * 正文字号默认值从移动端的 15px 调整到 Fluent 的 14px 之后，老用户磁盘里存着的
 * 15 会继续通过内联样式覆盖样式表，看起来像「新令牌没生效」。
 *
 * 这里用一次性迁移标记处理：升级后首次读取时，只有「等于旧默认值 15」且「迁移尚未
 * 执行」两个条件同时成立才降到 14px；用户此后主动调回 15 不会再被改。
 */
export const LEGACY_DEFAULT_FONT_SIZE = 15;
export const DEFAULT_FONT_SIZE = 14;

export function resolveFontSize(
  value: unknown,
  migrationCompleted: unknown,
  fallback: number = DEFAULT_FONT_SIZE,
): number {
  const parsed = typeof value === 'number' && Number.isFinite(value) ? value : fallback;
  if (migrationCompleted !== true && parsed === LEGACY_DEFAULT_FONT_SIZE) {
    return DEFAULT_FONT_SIZE;
  }
  return parsed;
}
