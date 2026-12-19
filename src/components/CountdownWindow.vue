<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useVisibleInterval } from "../useVisibleInterval";
import { clockCaption, crossedOffworkDate, getWorkCountdown, localDateKey } from "../countdown";
import { petLine, speechDuration, speechInterval } from "../pets";
import { chickMoves, type CountdownAppearance, type PetPlayback, type Settings, type Snapshot } from "../types";
import Icon from "./AppIcon.vue";
import CountdownFace from "./CountdownFace.vue";
import ChickCourt from "./ChickCourt.vue";

const now = ref(Date.now());
const settings = ref<Settings>();
const appearance = ref<CountdownAppearance>();
const edge = ref<"left" | "right" | null>(null);
let edgeCheck: ReturnType<typeof setTimeout>;
let edgeRequest = 0;
let stopMoveListener: UnlistenFn | undefined;
function checkEdge() {
  const request = ++edgeRequest;
  clearTimeout(edgeCheck);
  if (!appearance.value?.edgePeek || appearance.value.skin === "classic" || !countdownVisible.value) {
    edge.value = null;
    return;
  }
  edgeCheck = setTimeout(async () => {
    try {
      const side = await invoke<typeof edge.value>("countdown_peek_side");
      if (request === edgeRequest) edge.value = side;
    } catch {
      if (request === edgeRequest) edge.value = null;
    }
  }, 90);
}
const countdownVisible = ref(false);
const temporaryWorkDate = ref<string | null>(null);
const failed = ref(false);
const playback = ref<PetPlayback>();
const nextMove = ref(0);
const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");
const challenge = ref(false);
const chickInteractive = computed(() => !challenge.value && appearance.value?.skin === "chick" && appearance.value.motion);
const celebratedDays = new Set<string>();
const clock = computed(() => settings.value && getWorkCountdown(settings.value, now.value, temporaryWorkDate.value));
const today = computed(() => localDateKey(new Date(now.value)));
// Only a visible pet with holiday outfits needs the lunar calendar.
const needsOutfit = computed(() => countdownVisible.value && appearance.value?.holidayOutfit && appearance.value.skin !== "classic");
const outfitOn = ref<typeof import("../almanac").outfitOn>();
watch(needsOutfit, async (enabled) => {
  if (enabled && !outfitOn.value) outfitOn.value = (await import("../almanac")).outfitOn;
});
const outfit = computed(() => needsOutfit.value ? outfitOn.value?.(today.value) : undefined);
const speech = ref("");
const speaker = computed(() => countdownVisible.value && appearance.value?.speech && appearance.value.skin !== "classic" && (!needsOutfit.value || outfitOn.value)
  ? appearance.value.skin : undefined);
let lastSpeech: number | undefined;
let lineIndex = 0;
watch([speaker, now], ([skin, time], [previousSkin]) => {
  if (skin !== previousSkin || (lastSpeech !== undefined && time < lastSpeech)) lastSpeech = undefined;
  if (!skin || !clock.value || challenge.value) {
    speech.value = "";
    return;
  }
  if (lastSpeech !== undefined && time - lastSpeech < speechInterval) {
    if (time - lastSpeech >= speechDuration) speech.value = "";
    return;
  }
  lastSpeech = time;
  speech.value = petLine(clock.value, lineIndex++, outfit.value);
});
const caption = computed(() => {
  if (failed.value) return "悬浮窗操作失败";
  if (!clock.value || !settings.value) return "读取中";
  const tomorrowOff = clock.value.breakBadge && appearance.value?.skin !== "classic" && !challenge.value;
  return clockCaption(clock.value, settings.value.startTime) + (tomorrowOff ? " · 明天休息" : "");
});
let unlisten: UnlistenFn | undefined;
let stopChallengeListener: UnlistenFn | undefined;
let dragFrame: number | undefined;
let grip: { id: number; x: number; y: number; screenX: number; screenY: number } | undefined;
let dragged = false;
let previousClickWasClean = false;
let doubleClickMs = 500;
let pendingMove: ReturnType<typeof setTimeout> | undefined;

function cancelPendingMove() {
  clearTimeout(pendingMove);
  pendingMove = undefined;
}

watch(now, (current, previous) => {
  if (clock.value?.state !== "overtime") {
    if (playback.value?.action === "celebrate") playback.value = undefined;
    return;
  }
  if (challenge.value || !settings.value || !countdownVisible.value ||
      !appearance.value?.motion || appearance.value.skin === "classic") return;
  const date = crossedOffworkDate(previous, current, settings.value.startTime);
  if (!date || celebratedDays.has(date) || reducedMotion.matches) return;
  celebratedDays.add(date);
  cancelPendingMove();
  playback.value = { action: "celebrate" };
});

async function refresh() {
  now.value = Date.now();
  try {
    const snapshot = await invoke<Snapshot>("get_snapshot");
    settings.value = snapshot.settings;
    doubleClickMs = snapshot.doubleClickMs;
    const skinChanged = appearance.value?.skin !== snapshot.countdownAppearance.skin;
    if (challenge.value && skinChanged && snapshot.countdownVisible) void exitChallenge();
    if (!snapshot.countdownVisible) challenge.value = false;
    if (skinChanged) nextMove.value = 0;
    if (!snapshot.countdownVisible || !snapshot.countdownAppearance.motion || skinChanged) {
      cancelPendingMove();
      playback.value = undefined;
    }
    appearance.value = snapshot.countdownAppearance;
    countdownVisible.value = snapshot.countdownVisible;
    checkEdge();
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

function playNextMove() {
  cancelPendingMove();
  if (reducedMotion.matches) return;
  playback.value = { action: chickMoves[nextMove.value].action };
  nextMove.value = (nextMove.value + 1) % chickMoves.length;
}

function clickGrip(event: MouseEvent) {
  const cleanClick = !dragged;
  const gripElement = event.currentTarget as HTMLElement;
  if (event.detail === 2 && previousClickWasClean && cleanClick) {
    cancelPendingMove();
    void openSettings();
  } else if (cleanClick && chickInteractive.value && countdownVisible.value && !reducedMotion.matches &&
             !gripElement.querySelector(".float-celebration")) {
    // Separate clicks on different parts of the widget can arrive inside the double-click interval.
    if (pendingMove !== undefined) playNextMove();
    pendingMove = setTimeout(playNextMove, doubleClickMs);
  }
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

async function exitChallenge() {
  challenge.value = false;
  try {
    await invoke("end_challenge");
  } catch {
    // Keep the current WebView as a fallback if the native surface cannot return.
    await refresh();
  }
}

async function hide() {
  cancelPendingMove();
  try {
    await invoke("set_countdown_visibility", { visible: false });
  } catch {
    failed.value = true;
  }
}

useVisibleInterval(() => { now.value = Date.now(); }, 1000);

onMounted(async () => {
  if (!isTauri()) return;
  try {
    unlisten = await listen("state-changed", refresh);
    stopMoveListener = await getCurrentWindow().onMoved(checkEdge);
    stopChallengeListener = await listen("start-chick-challenge", async () => {
      await refresh();
      if (appearance.value?.skin !== "chick" || !countdownVisible.value) return;
      cancelPendingMove();
      playback.value = undefined;
      challenge.value = true;
    });
  } catch {
    failed.value = true;
  }
  await refresh();
  if (new URLSearchParams(location.search).has("challenge") && appearance.value?.skin === "chick") {
    challenge.value = true;
  }
});

onUnmounted(() => {
  cancelPendingMove();
  clearTimeout(edgeCheck);
  stopMoveListener?.();
  if (dragFrame !== undefined) cancelAnimationFrame(dragFrame);
  unlisten?.();
  stopChallengeListener?.();
});
</script>

<template>
  <main
    class="float-clock"
    :class="{ 'float-pet-motion': appearance?.motion }"
    :data-phase="clock?.state"
    :data-edge="challenge ? null : edge"
    :data-skin="appearance?.skin"
    aria-label="下班和加班计时"
    @contextmenu.prevent
  >
    <div
      class="float-grip"
      tabindex="0"
      :title="caption + (chickInteractive && !reducedMotion.matches ? ' · 单击播放' + chickMoves[nextMove].label : '') + ' · 双击打开主界面'"
      :aria-label="[caption, clock && clock.state !== 'dayOff' ? clock.value : '', '双击或按回车打开主界面'].join(' ')"
      @click.left="clickGrip"
      @mousedown.left="$event.detail === 2 && cancelPendingMove()"
      @keydown.enter.prevent="openSettings"
      @pointerdown="beginDrag"
      @pointermove="moveDrag"
      @pointerup="finishDrag"
      @pointercancel="finishDrag"
      @lostpointercapture="finishDrag"
    >
      <span v-if="edge && !challenge" class="peek-head" aria-hidden="true"></span>
      <CountdownFace :clock="clock" :skin="challenge ? 'classic' : appearance?.skin ?? 'classic'" :failed="failed"
        :playback="playback" :outfit="outfit" :speech="speech" />
    </div>
    <ChickCourt v-if="challenge" :now="now" @exit="exitChallenge" />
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
.peek-head { display: none; }
/* The pet and its props keep their normal stage while an action is playing. */
.float-clock[data-edge]:not(:hover, :has(:focus-visible, .chick-move, .float-celebration)) {
  width: max-content;
  height: 20px;
  border-bottom: 2px solid var(--indicator);
  overflow: hidden;
  &[data-edge="right"] { left: auto; }
  &[data-edge="left"] { right: auto; }
  & .float-pet, & .pet-accessory, & .pet-speech, & .break-badge, & .float-close, & .float-line { display: none; }
  & .float-grip { padding: 0 4px 0 0; gap: 3px; }
  &[data-edge="right"] .float-grip { flex-direction: row-reverse; padding: 0 0 0 4px; }
  & .float-time { font-size: 12px; }
  & .peek-head {
    display: block;
    width: 22px;
    height: 18px;
    background-repeat: no-repeat;
    background-size: 84px auto;
  }
  &[data-skin="chick"] .peek-head { background-image: url("../assets/countdown/chick-alert.png"); background-position: -29px -3px; }
  &[data-skin="cat"] .peek-head { background-image: url("../resting-tabby.png"); background-position: -10px -5px; }
  &[data-skin="dog"] .peek-head { background-image: url("../assets/countdown/dog-sitting.png"); background-position: -26px -1px; }
  &[data-skin="dragon"] .peek-head { background-image: url("../assets/countdown/dragon-reading.png"); background-position: -34px -4px; }
  &[data-edge="left"][data-skin="dog"] .peek-head,
  &[data-edge="right"]:not([data-skin="dog"]) .peek-head { transform: scaleX(-1); }
}
.float-clock :focus-visible { outline: 1px solid currentColor; outline-offset: -2px; }
</style>
