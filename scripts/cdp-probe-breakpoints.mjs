// M3 验收用：在指定的一组窗口宽度下，逐个量断点相关的关键尺寸。
// 通过 CDP 的 Emulation.setDeviceMetricsOverride 改视口，不需要真的把窗口拖到那个宽度，
// 因此可以覆盖 2560 这类超出本机物理屏幕的宽度。
//
// 用法：node scripts/cdp-probe-breakpoints.mjs <ws-url> [width1,width2,...]
import { writeFileSync } from 'node:fs';

const target = process.argv[2];
const widths = (process.argv[3] || '800,804,876,1007,1008,1280,1920,2560')
  .split(',')
  .map((value) => Number(value.trim()))
  .filter((value) => Number.isFinite(value) && value > 0);

const ws = new WebSocket(target);
let id = 0;
const pending = new Map();

function send(method, params = {}) {
  return new Promise((resolve) => {
    const msgId = ++id;
    pending.set(msgId, resolve);
    ws.send(JSON.stringify({ id: msgId, method, params }));
  });
}

ws.addEventListener('message', (event) => {
  const msg = JSON.parse(event.data);
  const resolve = pending.get(msg.id);
  if (resolve) {
    pending.delete(msg.id);
    resolve(msg);
  }
});

const PROBE = `(() => {
  const round = (value) => Math.round(value);
  const width = (selector) => {
    const element = document.querySelector(selector);
    return element ? round(element.getBoundingClientRect().width) : null;
  };
  const sidebar = document.querySelector('.main-sidebar');
  const aside = document.querySelector('.feed-detail-aside');
  return {
    inner: window.innerWidth,
    navCompact: sidebar ? sidebar.classList.contains('is-compact') : null,
    navCollapsed: sidebar ? sidebar.classList.contains('is-collapsed') : null,
    sidebarWidth: sidebar ? round(sidebar.getBoundingClientRect().width) : null,
    rightSidebar: width('.right-sidebar'),
    feedList: width('.feed-list-padding') ?? width('.feed-list'),
    feedCard: width('.feed-card'),
    split: width('.feed-detail-split'),
    splitLeft: width('.feed-detail-split-left'),
    splitRight: width('.feed-detail-split-right'),
    asidePad: aside ? getComputedStyle(aside).paddingLeft : null,
    docScrollWidth: document.documentElement.scrollWidth,
  };
})()`;

ws.addEventListener('open', async () => {
  const rows = [];
  for (const width of widths) {
    await send('Emulation.setDeviceMetricsOverride', {
      width,
      height: Math.round((width * 9) / 16),
      deviceScaleFactor: 1,
      mobile: false,
    });
    // 断点判定走 resize 监听 + 组合式的引用计数，给两帧时间稳定。
    await new Promise((resolve) => setTimeout(resolve, 700));
    const result = await send('Runtime.evaluate', {
      expression: PROBE,
      returnByValue: true,
      awaitPromise: true,
    });
    const value = result.result?.result?.value;
    if (value) {
      rows.push(value);
      console.log(JSON.stringify(value));
    } else {
      console.error(JSON.stringify(result, null, 2));
    }
  }
  await send('Emulation.clearDeviceMetricsOverride');
  const out = process.argv[4];
  if (out) {
    writeFileSync(out, JSON.stringify(rows, null, 2));
    console.log(`saved ${out}`);
  }
  ws.close();
});

ws.addEventListener('error', (event) => {
  console.error('ws error', event.message);
  process.exit(1);
});
