// 通过 CDP 的 Page.captureScreenshot 直接取页面截图。
// 比 CopyFromScreen 可靠：不受其他窗口遮挡、不需要把窗口提到前台，
// 也不会因为窗口超出物理屏幕而截到桌面背景。
import { writeFileSync } from 'node:fs';

const target = process.argv[2];
const out = process.argv[3] || 'shot.png';
const width = Number(process.argv[4] || 0);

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

ws.addEventListener('open', async () => {
  if (width > 0) {
    await send('Emulation.setDeviceMetricsOverride', {
      width,
      height: Math.round((width * 9) / 16),
      deviceScaleFactor: 1,
      mobile: false,
    });
    await new Promise((r) => setTimeout(r, 900));
  }
  const result = await send('Page.captureScreenshot', { format: 'png', fromSurface: true });
  const data = result.result?.data;
  if (!data) {
    console.error(JSON.stringify(result, null, 2));
    process.exit(1);
  }
  writeFileSync(out, Buffer.from(data, 'base64'));
  console.log(`${out} ${Buffer.from(data, 'base64').length} bytes`);
  ws.close();
});

ws.addEventListener('error', (e) => {
  console.error('ws error', e.message);
  process.exit(1);
});
