// 一次性把动态组件里写死的圆角换成 Fluent 令牌。
// 只处理「border-radius: <数字>px;」这种单值声明，多角简写（如 9px 0 7px 0）跳过，
// 因为那类形状需要单独判断语义，不能机械替换。
import { readFileSync, writeFileSync } from 'node:fs';

const MAP = new Map([
  ['2', 'var(--radius-xs)'],
  ['3', 'var(--radius-xs)'],
  ['4', 'var(--radius-sm)'],
  ['5', 'var(--radius-sm)'],
  ['6', 'var(--radius-sm)'],
  ['8', 'var(--radius-card)'],
  ['9', 'var(--radius-card)'],
  ['10', 'var(--radius-card)'],
  ['12', 'var(--radius-card)'],
  ['999', 'var(--radius-pill)'],
]);

const files = process.argv.slice(2);
let changed = 0;

for (const file of files) {
  const before = readFileSync(file, 'utf8');
  const after = before.replace(/border-radius:\s*(\d+)px;/g, (match, size) => {
    const token = MAP.get(size);
    if (!token) return match;
    changed += 1;
    return `border-radius: ${token};`;
  });
  if (after !== before) writeFileSync(file, after, 'utf8');
}

console.log(`replaced ${changed} declarations`);
