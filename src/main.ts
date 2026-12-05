import { createApp } from 'vue';
import { createPinia } from 'pinia';
import { watch } from 'vue';
import { getCurrent, onOpenUrl } from '@tauri-apps/plugin-deep-link';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import '@fortawesome/fontawesome-free/css/all.min.css';
import './styles/index.css';
import App from './App.vue';
import { initializeAndroidSafeArea } from './utils/androidSafeArea';
import { router } from './router';
import { CoolapkTauriAPI } from './api/coolapk';
import { isWebBuild } from './api/runtime';
import { useAppStore } from './stores/app';
import { useNotificationStore } from './stores/notifications';
import { useSettingsStore } from './stores/settings';
import { setupGlobalAlertProxy } from './utils/toast';
import { normalizeCoolapkDeepLink } from './utils/coolapkRoute';
import { refreshPageTabGeneration } from './utils/pageTabs';
import { usePageTabsStore } from './stores/pageTabs';
import { installDiagnosticLogging, logDiagnostic, logDiagnosticLimited, logWindowErrorDiagnostic, summarizeDiagnosticError } from './utils/diagnosticLogger';
import { isResizeObserverWarning } from './utils/windowError';
import { initializeWebViewCompatibility } from './utils/webviewCompatibility';
import { createEmojiImageFallback } from './utils/emojiImageFallback';

// 在设置、路由及启动检查开始发起请求前补齐旧 WebView 接口。
initializeWebViewCompatibility();

// 启动全局原生 alert 代理拦截，统一呈现顶部高质感 Toast
// 手机上的图标不依赖系统字体；桌面继续沿用现有字体图标。
// 仅 Android 加载 SVG 规则，并在挂载前等待样式就绪，避免首屏图标闪烁。
const androidIconStylesReady = /android/i.test(navigator.userAgent) ? import('virtual:android-icons.css') : Promise.resolve();
if (/android/i.test(navigator.userAgent)) document.documentElement.dataset.iconRenderer = 'svg';
setupGlobalAlertProxy();
installDiagnosticLogging();

const app = createApp(App);
const pinia = createPinia();
app.use(pinia);
const settingsStore = useSettingsStore(pinia);
let unregisterDeepLink: (() => void) | null = null;
let unregisterTrayAction: (() => void) | null = null;
let unregisterTaskbarAction: (() => void) | null = null;

// 在捕获阶段统一处理富文本、编辑器和表情面板中不冒泡的图片错误。
document.addEventListener('error', createEmojiImageFallback(url => CoolapkTauriAPI.getImageDataUrl(url, {
  cacheDir: settingsStore.settings.cachePath,
  cacheTtlDays: settingsStore.settings.cacheTtlDays,
})), true);

// 全局挂载外部链接打开器，供 DOM v-html 中的 <a onclick="..."> 安全调用
(window as any).__openCoolapkUrl = (url: string) => {
  if (!url) return;
  console.log('Open coolapk link:', url);
  void CoolapkTauriAPI.openUrl(url, useSettingsStore().settings.externalLinkMode);
};
app.use(router);

// 全局兜底：拦截 v-html 或未来新增页面中遗漏处理的 <a> 点击，
// 防止主窗口被导航到外部域名（外部页面接管主窗口 = 钓鱼/凭据回跳源被劫持风险）。
// 冒泡阶段执行：页面级 handleAnchorClick / vue-router 已处理（preventDefault）的
// 点击自动让行，只接管"无人处理"的外部链接。
document.addEventListener('click', (e) => {
  if (e.defaultPrevented) return;
  const anchor = (e.target as HTMLElement).closest('a');
  if (!anchor) return;
  const href = anchor.getAttribute('href') || '';
  // 站内相对/锚点链接交给 vue-router 与页面级逻辑
  if (!href || (href.startsWith('/') && !href.startsWith('//')) || href.startsWith('#')) return;
  e.preventDefault();
  if (/^(https?:)?\/\//i.test(href)) {
    void CoolapkTauriAPI.openUrl(href.startsWith('//') ? href : anchor.href, useSettingsStore().settings.externalLinkMode);
  }
  // 其余 scheme（javascript:、file: 等）直接静默阻止，协议白名单由 open_url 兜底
}, false);

// 全局错误捕获：把渲染期/异步崩溃显示出来，避免静默白屏，便于定位问题
function showGlobalError(message: string) {
  try {
    let el = document.getElementById('__global_error_overlay__');
    if (!el) {
      el = document.createElement('div');
      el.id = '__global_error_overlay__';
      el.style.cssText = 'position:fixed;left:12px;bottom:12px;z-index:99999;max-width:80vw;padding:10px 14px;background:#f04444;color:#fff;border-radius:8px;font:12px/1.5 system-ui,sans-serif;white-space:pre-wrap;word-break:break-all;box-shadow:0 4px 16px rgba(0,0,0,.25)';
      document.body.appendChild(el);
    }
    el.textContent = '[全局错误] ' + message;
    el.style.display = 'block';
    setTimeout(() => { el.style.display = 'none'; }, 15000);
  } catch {
    // 忽略叠加层自身的错误
  }
}

function describeError(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (error && typeof error === 'object' && 'message' in error) {
    const message = (error as { message?: unknown }).message;
    if (typeof message === 'string' && message.trim()) return message;
  }
  return String(error);
}

app.config.errorHandler = (err, _instance, info) => {
  const msg = `${info || 'render'}: ${describeError(err)}`;
  logDiagnostic('error', 'vue', 'render_exception', `${info || 'render'} ${summarizeDiagnosticError(err)}`);
  console.error('[global-error]', msg, err);
  showGlobalError(msg);
};

window.addEventListener('error', (e) => {
  if (isResizeObserverWarning(e)) {
    logDiagnosticLimited('warn', 'window', 'resize_notification_deferred', e.message);
    e.preventDefault();
    return;
  }
  const msg = `${e.message || 'unknown'} @ ${e.filename || ''}:${e.lineno || ''}:${e.colno || ''}`;
  logWindowErrorDiagnostic(e);
  console.error('[window-error]', msg, e.error);
  showGlobalError(msg);
});

window.addEventListener('unhandledrejection', (e) => {
  const msg = describeError(e.reason || e);
  logDiagnostic('error', 'window', 'unhandled_rejection', summarizeDiagnosticError(e.reason));
  console.error('[unhandledrejection]', msg, e.reason);
  showGlobalError(msg);
});

async function focusMainWindow() {
  // Android 由深链 Intent 激活 Activity，不调用桌面窗口聚焦接口。
  if (/android/i.test(navigator.userAgent)) return;
  try {
    const mainWindow = getCurrentWindow();
    await mainWindow.show();
    await mainWindow.unminimize();
    await mainWindow.setFocus();
  } catch (error) {
    console.warn('处理酷安深链时聚焦主窗口失败:', error);
  }
}

async function navigateCoolapkDeepLinks(urls: string[]) {
  const route = urls.map(normalizeCoolapkDeepLink).find((item): item is string => Boolean(item));
  if (!route || !router.resolve(route).matched.length) return;
  await router.isReady();
  await router.push(route);
  await focusMainWindow();
}

async function setupDeepLinkHandling() {
  if (!isTauri()) return;
  try {
    // 已安装应用首次被深链启动时，从 getCurrent 读取启动参数；已有实例则接收 onOpenUrl 事件。
    unregisterDeepLink = await onOpenUrl((urls) => { void navigateCoolapkDeepLinks(urls); });
    const startupUrls = await getCurrent();
    if (startupUrls?.length) await navigateCoolapkDeepLinks(startupUrls);
  } catch (error) {
    console.warn('初始化酷安深链处理失败:', error);
  }
}

/**
 * 托盘菜单里的快捷项。
 *
 * 原生侧先把窗口还原再发事件，所以这里只负责切页或打开浮层；
 * 事件名与 `src-tauri/src/lib.rs` 里的托盘菜单 id 保持一致。
 */
async function setupTrayActions() {
  if (!isTauri()) return;
  try {
    unregisterTrayAction = await listen<string>('tray:navigate', async (event) => {
      const action = String(event.payload || '');
      if (!action) return;
      if (action === 'publish') {
        useAppStore(pinia).openPublish();
        return;
      }
      if (action === 'search') {
        useAppStore(pinia).openSearch();
        return;
      }
      if (!action.startsWith('/')) return;
      await router.isReady();
      if (router.resolve(action).matched.length) await router.push(action);
    });
  } catch (error) {
    console.warn('初始化托盘菜单动作失败:', error);
  }
}

/**
 * 缩略图工具栏（悬停任务栏图标时预览下方的按钮）的动作。
 *
 * 刷新走和 Ctrl+R 同一条通路，这样首页栏目、分页标签的行为完全一致；
 * 搜索与发动态直接复用应用级浮层，不再各写一套。
 */
async function setupTaskbarActions() {
  if (!isTauri()) return;
  try {
    unregisterTaskbarAction = await listen<string>('taskbar:action', async (event) => {
      const action = String(event.payload || '');
      if (!action) return;
      if (action === 'refresh') {
        refreshPageTabGeneration(usePageTabsStore().tabs, router.currentRoute.value);
        return;
      }
      if (action === 'publish') {
        useAppStore(pinia).openPublish();
        return;
      }
      if (action === 'search') {
        useAppStore(pinia).openSearch();
      }
    });
  } catch (error) {
    console.warn('初始化任务栏缩略图动作失败:', error);
  }
}

/**
 * 把未读数同步到任务栏角标。
 *
 * 角标是 Windows 用户判断「这个应用有没有新消息」的第一入口，
 * 比窗口内的红点更早被看到；关闭到托盘后更是唯一的提示。
 * 用 watch 而不是在每个改未读数的地方手动调用：未读数有十来处写入点，
 * 集中在 store 上监听才能保证不漏。
 */
function setupTaskbarBadge() {
  if (!isTauri()) return;
  const notifications = useNotificationStore(pinia);
  let last = -1;
  watch(
    () => notifications.unreadCount,
    (count) => {
      const value = Math.max(0, Number(count) || 0);
      if (value === last) return;
      last = value;
      invoke('set_taskbar_badge', { count: value }).catch((error) => {
        logDiagnostic('warn', 'app', 'taskbar_badge_failed', summarizeDiagnosticError(error));
      });
    },
    { immediate: true },
  );
}

/**
 * 处理 JumpList 传进来的 `--route=`。
 *
 * 原生侧在窗口创建前就把参数存起来了，这里取走并跳转；
 * 取走后原生存的那份会清空，热重载或二次挂载不会重复跳。
 */
async function setupStartupRoute() {
  if (!isTauri()) return;
  try {
    const route = await invoke<string | null>('take_startup_route');
    if (!route || !route.startsWith('/')) return;
    await router.isReady();
    if (router.resolve(route).matched.length) await router.push(route);
  } catch (error) {
    logDiagnostic('warn', 'app', 'startup_route_unavailable', summarizeDiagnosticError(error));
  }
}

async function prepareWebImageRequests() {
  if (!isWebBuild || !navigator.serviceWorker) return;
  const workers = navigator.serviceWorker;
  let timeout: number | undefined;
  let onControllerChange: (() => void) | undefined;
  try {
    const controlled = new Promise<void>(resolve => {
      onControllerChange = () => { if (workers.controller) resolve(); };
      workers.addEventListener('controllerchange', onControllerChange);
      onControllerChange();
      // 首次加载时等 Worker 接管，注册受限时仍允许页面启动。
      timeout = window.setTimeout(resolve, 1500);
    });
    await Promise.race([controlled, workers.register('/coolapk-image-worker.js').then(() => controlled)]);
  } catch (error) {
    logDiagnostic('warn', 'app', 'image_worker_registration_failed', summarizeDiagnosticError(error));
  } finally {
    if (timeout !== undefined) window.clearTimeout(timeout);
    if (onControllerChange) workers.removeEventListener('controllerchange', onControllerChange);
  }
}

/**
 * 让页面知道窗口当前有没有系统材质。
 *
 * 原生层在窗口创建时就决定了用 Mica 还是纯色兜底，WebView 自身底色也随之设成透明
 * 或实色；但页面自己的 html/body 仍然是不透明底色，会把材质整个盖住。
 * 这里把材质名写到根元素上，由 mica.css 用它切换到半透明色板。
 */
async function applyWindowBackdrop() {
  if (!isTauri()) return;
  try {
    const backdrop = await invoke<string>('get_window_backdrop');
    if (backdrop && backdrop !== 'solid') {
      document.documentElement.dataset.backdrop = backdrop;
    } else {
      delete document.documentElement.dataset.backdrop;
    }
  } catch (error) {
    logDiagnostic('warn', 'app', 'window_backdrop_unavailable', summarizeDiagnosticError(error));
  }
}

async function bootstrap() {
  const webImageRequestsReady = prepareWebImageRequests();
  await androidIconStylesReady;
  await initializeAndroidSafeArea();
  await settingsStore.initializeSettings();
  // 原生层已恢复登录状态，启动时只为缺少设备 ID 的当前账号或游客生成。
  if (isTauri()) {
    try { await invoke('initialize_device_identity'); }
    catch { logDiagnostic('warn', 'device', 'identity_initialization_failed'); }
  }
  logDiagnostic('info', 'app', 'settings-ready');
  await webImageRequestsReady;
  app.mount('#app');
  // 设置文件在应用挂载前读取；缩放等依赖 #app 的外观设置需在挂载后再应用一次。
  settingsStore.applyAppearance();
  await applyWindowBackdrop();
  await setupStartupRoute();
  await setupDeepLinkHandling();
  await setupTrayActions();
  await setupTaskbarActions();
  setupTaskbarBadge();
  logDiagnostic('info', 'app', 'ready');
  const readyAt = Date.now();
  window.setInterval(() => {
    if (!document.hidden) {
      logDiagnostic('info', 'app', 'heartbeat', `uptime_s=${Math.floor((Date.now() - readyAt) / 1000)}`);
    }
  }, 30_000);
}

void bootstrap();
