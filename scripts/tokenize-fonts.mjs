// 把动态组件里写死的字号换成 Fluent 类型阶梯令牌。
// 只替换 font-size: <数字>px;，且只在取值能明确对应阶梯时替换：
//   10 / 11      → --font-size-micro    (11px)
//   12 / 12.5    → --font-size-caption  (12px)
//   13 / 13.5    → --font-size-sub      (13px)
//   14 / 14.5    → --font-size-body     (14px)
//   15           → --font-size-title-sm (15px)
//   16           → --font-size-title-md (16px)
//   20           → --font-size-title-lg (20px)
// 其余（8/9/10.5/17/18/22/24/28/36）是图标或特殊装饰尺寸，保持原样。
import { readFileSync, writeFileSync } from 'node:fs';

const MAP = new Map([
  ['10', 'var(--font-size-micro)'],
  ['11', 'var(--font-size-micro)'],
  ['12', 'var(--font-size-caption)'],
  ['12.5', 'var(--font-size-caption)'],
  ['13', 'var(--font-size-sub)'],
  ['13.5', 'var(--font-size-sub)'],
  ['14', 'var(--font-size-body)'],
  ['14.5', 'var(--font-size-body)'],
  ['15', 'var(--font-size-title-sm)'],
  ['16', 'var(--font-size-title-md)'],
  ['20', 'var(--font-size-title-lg)'],
]);

const files = process.argv.slice(2);
let changed = 0;

for (const file of files) {
  const before = readFileSync(file, 'utf8');
  const after = before.replace(/font-size:\s*(\d+(?:\.\d+)?)px;/g, (match, size) => {
    const token = MAP.get(size);
    if (!token) return match;
    changed += 1;
    return `font-size: ${token};`;
  });
  if (after !== before) writeFileSync(file, after, 'utf8');
}

console.log(`replaced ${changed} declarations`);
