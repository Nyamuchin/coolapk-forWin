<template>
  <div class="window-controls" data-tauri-drag-region="false" role="group" aria-label="窗口控制">
    <button type="button" class="window-control-button" aria-label="最小化" title="最小化" @click="$emit('minimize')">
      <svg class="minimize-icon" aria-hidden="true" viewBox="0 0 12 12">
        <path d="M1 6.5h10" />
      </svg>
    </button>
    <button
      ref="maximizeButton"
      type="button"
      class="window-control-button"
      :aria-label="isMaximized ? '还原' : '最大化'"
      :title="isMaximized ? '还原' : '最大化'"
      @click="$emit('toggle-maximize')"
    >
      <svg v-if="isMaximized" class="restore-icon" aria-hidden="true" viewBox="0 0 12 12">
        <path d="M4 3.25V1.5h6.5V8H8.75M1.5 3.5h7v7h-7z" />
      </svg>
      <svg v-else class="maximize-icon" aria-hidden="true" viewBox="0 0 12 12">
        <rect x="1" y="1" width="10" height="10" />
      </svg>
    </button>
    <button type="button" class="window-control-button close-button" aria-label="关闭" title="关闭" @click="$emit('close')">
      <svg class="close-icon" aria-hidden="true" viewBox="0 0 12 12">
        <path d="m1.25 1.25 9.5 9.5m0-9.5-9.5 9.5" />
      </svg>
    </button>
  </div>
</template>

<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
import { invoke, isTauri } from '@tauri-apps/api/core';

defineProps<{ isMaximized: boolean }>();
defineEmits<{
  minimize: [];
  'toggle-maximize': [];
  close: [];
}>();

// Win11 的 Snap 面板只在系统把鼠标判成「悬停在最大化按钮」时才弹出。
// 无边框窗口没有系统按钮，只能把自绘按钮的位置报给后端，由 WM_NCHITTEST
// 子类化钩子把该区域改判成 HTMAXBUTTON。坐标用 CSS 逻辑像素，DPI 换算在 Rust 侧做。
const maximizeButton = ref<HTMLElement | null>(null);
const nativeRuntime = isTauri();
let frame = 0;
let observer: ResizeObserver | null = null;

function reportRect() {
  if (!nativeRuntime) return;
  const element = maximizeButton.value;
  if (!element) return;
  const rect = element.getBoundingClientRect();
  const visible = rect.width > 0 && rect.height > 0;
  void invoke('set_snap_button_rect', {
    x: visible ? Math.round(rect.left) : 0,
    y: visible ? Math.round(rect.top) : 0,
    width: visible ? Math.round(rect.width) : 0,
    height: visible ? Math.round(rect.height) : 0,
  }).catch(() => undefined);
}

function schedule() {
  if (frame) return;
  frame = requestAnimationFrame(() => {
    frame = 0;
    reportRect();
  });
}

onMounted(() => {
  reportRect();
  window.addEventListener('resize', schedule);
  if (typeof ResizeObserver !== 'undefined' && maximizeButton.value) {
    observer = new ResizeObserver(schedule);
    observer.observe(maximizeButton.value);
  }
});

onUnmounted(() => {
  window.removeEventListener('resize', schedule);
  observer?.disconnect();
  observer = null;
  if (frame) cancelAnimationFrame(frame);
  frame = 0;
  // 全屏时整组按钮会 v-if 消失，必须主动清空命中区，否则那片区域仍是 HTMAXBUTTON。
  if (nativeRuntime) {
    void invoke('set_snap_button_rect', { x: 0, y: 0, width: 0, height: 0 }).catch(() => undefined);
  }
});
</script>

<style scoped>
.window-controls {
  align-self: stretch;
  display: flex;
  gap: 8px;
  flex: 0 0 auto;
  height: var(--app-titlebar-height);
  border-left: 1px solid transparent;
}

.window-control-button {
  width: var(--window-control-width);
  height: 100%;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 0;
  border-radius: 0;
  background: transparent;
  color: var(--text-primary);
  cursor: default;
  transition: background-color var(--duration-fast) var(--ease-default),
              color var(--duration-fast) var(--ease-default);
}

.window-control-button svg {
  width: 14px;
  height: 14px;
  overflow: visible;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.2;
  stroke-linecap: square;
  stroke-linejoin: miter;
  shape-rendering: geometricPrecision;
}

.window-control-button .close-icon {
  stroke-width: 1.1;
}

.window-control-button svg * {
  vector-effect: non-scaling-stroke;
}

.window-control-button:hover {
  background-color: var(--window-control-hover);
}

.window-control-button:active {
  background-color: var(--window-control-active);
}

.window-control-button.close-button:hover,
.window-control-button.close-button:active {
  background-color: #c42b1c;
  color: #ffffff;
}

.window-control-button:focus-visible {
  outline: 2px solid var(--brand-primary);
  outline-offset: -2px;
}
</style>
