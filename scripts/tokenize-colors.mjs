// 把动态组件里写死的强调色换成主题令牌。
// 原代码大量使用 tailwind 的 emerald/red/amber/blue 原色（#10b981 / #ef4444 / #f59e0b / #3b82f6），
// 它们和主题里的 --brand-primary(#10b768) 不是同一个绿，深浅色下也无法随主题变化。
// 只处理这四组颜色；装饰性渐变（如排名徽章的金色）与品牌无关，保持原样。
import { readFileSync, writeFileSync } from 'node:fs';

const SOLID = new Map([
  ['#10b981', 'var(--brand-primary)'],
  ['#059669', 'var(--brand-hover)'],
  ['#ef4444', 'var(--danger)'],
  ['#f59e0b', 'var(--warning)'],
  ['#3b82f6', 'var(--info)'],
]);

const ALPHA = new Map([
  ['16, 185, 129', '--brand-primary'],
  ['239, 68, 68', '--danger'],
  ['245, 158, 11', '--warning'],
  ['59, 130, 246', '--info'],
]);

const files = process.argv.slice(2);
let solidCount = 0;
let alphaCount = 0;

for (const file of files) {
  let text = readFileSync(file, 'utf8');
  const before = text;

  // 先把 var(--x, #hex) 的冗余回退收成 var(--x)，否则替换后会变成 var(--x, var(--x))。
  for (const [hex, token] of SOLID) {
    const name = token.slice(4, -1);
    text = text.replaceAll(`var(${name}, ${hex})`, `var(${name})`);
  }

  text = text.replace(/#10b981|#059669|#ef4444|#f59e0b|#3b82f6/gi, (match) => {
    solidCount += 1;
    return SOLID.get(match.toLowerCase());
  });

  text = text.replace(/rgba\(\s*(16, 185, 129|239, 68, 68|245, 158, 11|59, 130, 246)\s*,\s*([\d.]+)\s*\)/g, (_match, rgb, alpha) => {
    alphaCount += 1;
    const token = ALPHA.get(rgb);
    const percent = Math.round(Number(alpha) * 100);
    return `color-mix(in srgb, var(${token}) ${percent}%, transparent)`;
  });

  if (text !== before) writeFileSync(file, text, 'utf8');
}

console.log(`replaced ${solidCount} solid, ${alphaCount} alpha`);
