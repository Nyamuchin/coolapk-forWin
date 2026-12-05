// 通过 CDP 读取页面状态，用于验证 Mica 背景是否真的透出来。
const target = process.argv[2];
const expr = process.argv[3];

const ws = new WebSocket(target);
let id = 0;
const pending = new Map();

function send(method, params) {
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
  const result = await send('Runtime.evaluate', {
    expression: expr,
    returnByValue: true,
    awaitPromise: true,
  });
  console.log(JSON.stringify(result.result, null, 2));
  ws.close();
});

ws.addEventListener('error', (e) => {
  console.error('ws error', e.message);
  process.exit(1);
});
