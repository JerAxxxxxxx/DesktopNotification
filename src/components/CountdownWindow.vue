<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { clockCaption, crossedOffworkDate, getWorkCountdown } from "../countdown";
import type { CountdownAppearance, Settings, Snapshot } from "../types";
import Icon from "./AppIcon.vue";
import CountdownFace from "./CountdownFace.vue";

const now = ref(Date.now());
const settings = ref<Settings>();
const appearance = ref<CountdownAppearance>();
const countdownVisible = ref(false);
const temporaryWorkDate = ref<string | null>(null);
const failed = ref(false);
const celebration = ref(0);
const celebratedDays = new Set<string>();
const clock = computed(() => settings.value && getWorkCountdown(settings.value, now.value, temporaryWorkDate.value));
const caption = computed(() => {
  if (failed.value) return "悬浮窗操作失败";
  if (!clock.value || !settings.value) return "读取中";
  return clockCaption(clock.value, settings.value.startTime);
});
let ticker: ReturnType<typeof setInterval>;
let unlisten: UnlistenFn | undefined;
let dragFrame: number | undefined;
let grip: { id: number; x: number; y: number; screenX: number; screenY: number } | undefined;
let dragged = false;
let previousClickWasClean = false;

watch(now, (current, previous) => {
  if (clock.value?.state !== "overtime") {
    celebration.value = 0;
    return;
  }
  if (!settings.value || !countdownVisible.value ||
      !appearance.value?.motion || appearance.value.skin === "classic") return;
  const date = crossedOffworkDate(previous, current, settings.value.startTime);
  if (!date || celebratedDays.has(date) || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  celebratedDays.add(date);
  celebration.value++;
});

async function refresh() {
  now.value = Date.now();
  try {
    const snapshot = await invoke<Snapshot>("get_snapshot");
    settings.value = snapshot.settings;
    if (!snapshot.countdownVisible || !snapshot.countdownAppearance.motion ||
        appearance.value?.skin !== snapshot.countdownAppearance.skin) celebration.value = 0;
    appearance.value = snapshot.countdownAppearance;
    countdownVisible.value = snapshot.countdownVisible;
    temporaryWorkDate.value = snapshot.temporaryWorkDate;
    failed.value = false;
  } catch {
    failed.value = true;
  }
}

function beginDrag(event: PointerEvent) {
  if (!isTauri() || event.button !== 0 || grip) return;
  dragged = false;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  grip = {
    id: event.pointerId,
    x: event.clientX,
    y: event.clientY,
    screenX: event.screenX,
    screenY: event.screenY,
  };
}

function moveDrag(event: PointerEvent) {
  if (!grip || grip.id !== event.pointerId) return;
  // Until the drag starts, screenX/Y still hold the original press position.
  if (!dragged && Math.hypot(event.screenX - grip.screenX, event.screenY - grip.screenY) < 4) return;
  if (event.screenX === grip.screenX && event.screenY === grip.screenY) return;
  dragged = true;
  const { x, y } = grip;
  grip.screenX = event.screenX;
  grip.screenY = event.screenY;
  if (dragFrame !== undefined) return;
  dragFrame = requestAnimationFrame(() => {
    dragFrame = undefined;
    void invoke("move_countdown", { x, y }).catch(() => { failed.value = true; });
  });
}

function finishDrag(event: PointerEvent) {
  if (grip?.id !== event.pointerId) return;
  if (event.type === "pointerup") moveDrag(event);
  if (dragged) {
    if (dragFrame !== undefined) cancelAnimationFrame(dragFrame);
    dragFrame = undefined;
    void invoke("move_countdown", { x: grip.x, y: grip.y, finished: true }).catch(() => { failed.value = true; });
  }
  grip = undefined;
}

function clickGrip(event: MouseEvent) {
  const cleanClick = !dragged;
  if (event.detail === 2 && previousClickWasClean && cleanClick) void openSettings();
  previousClickWasClean = cleanClick;
}

async function openSettings() {
  if (!isTauri()) return;
  try {
    await invoke("open_settings");
  } catch {
    failed.value = true;
  }
}

async function hide() {
  try {
    await invoke("set_countdown_visibility", { visible: false });
  } catch {
    failed.value = true;
  }
}

onMounted(async () => {
  ticker = setInterval(() => { now.value = Date.now(); }, 1000);
  if (!isTauri()) return;
  try {
    unlisten = await listen("state-changed", refresh);
  } catch {
    failed.value = true;
  }
  await refresh();
});

onUnmounted(() => {
  clearInterval(ticker);
  if (dragFrame !== undefined) cancelAnimationFrame(dragFrame);
  unlisten?.();
});
</script>

<template>
  <main
    class="float-clock"
    :class="{ 'float-pet-motion': appearance?.motion }"
    :data-phase="clock?.state"
    aria-label="下班和加班计时"
    @contextmenu.prevent
  >
    <div
      class="float-grip"
      tabindex="0"
      :title="caption + ' · 双击打开主界面'"
      :aria-label="[caption, clock && clock.state !== 'dayOff' ? clock.value : '', '双击或按回车打开主界面'].join(' ')"
      @click.left="clickGrip"
      @keydown.enter.prevent="openSettings"
      @pointerdown="beginDrag"
      @pointermove="moveDrag"
      @pointerup="finishDrag"
      @pointercancel="finishDrag"
      @lostpointercapture="finishDrag"
    >
      <CountdownFace :clock="clock" :skin="appearance?.skin ?? 'classic'" :failed="failed"
        :celebration="celebration" />
    </div>
    <button class="float-close" title="隐藏悬浮窗" aria-label="隐藏悬浮窗" @click="hide">
      <Icon name="close" :size="12" />
    </button>
  </main>
</template>

<style>
html.countdown-mode {
  background: transparent;
  color: #343e44;
  overflow: hidden;
}
.float-close {
  flex: 0 0 16px;
  padding: 0;
  opacity: 0;
  pointer-events: none;
  background: transparent;
  color: #56636b;
  border-radius: 3px;
}
.float-clock:is(:hover, :has(:focus-visible)) .float-close {
  opacity: 1;
  pointer-events: auto;
}
.float-close:hover { background: #e1e5e6; }
.float-clock :focus-visible { outline: 1px solid currentColor; outline-offset: -2px; }
</style>
