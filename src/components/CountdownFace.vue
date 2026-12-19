<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from "vue";
import { compactClockText, type WorkCountdown } from "../countdown";
import type { CountdownAppearance, PetPlayback } from "../types";
import { outfits, type Outfit } from "../pets";
import CountdownCelebration from "./CountdownCelebration.vue";
import ChickMove from "./ChickMove.vue";
import moves from "../assets/countdown/chick-moves.png";
import encore from "../assets/countdown/chick-encore.png";
import catResting from "../resting-tabby.png";
import catAlert from "../assets/countdown/cat-alert.png";
import catSleeping from "../assets/countdown/cat-sleeping.png";
import dogSitting from "../assets/countdown/dog-sitting.png";
import dogStanding from "../assets/countdown/dog-standing.png";
import dogSleeping from "../assets/countdown/dog-sleeping.png";
import chickSitting from "../assets/countdown/chick-sitting.png";
import chickAlert from "../assets/countdown/chick-alert.png";
import chickSleeping from "../assets/countdown/chick-sleeping.png";
import dragonReading from "../assets/countdown/dragon-reading.png";
import dragonAlert from "../assets/countdown/dragon-alert.png";
import dragonSleeping from "../assets/countdown/dragon-sleeping.png";

const petPoses = {
  cat: { counting: catResting, soon: catAlert, overtime: catSleeping, dayOff: catSleeping },
  dog: { counting: dogSitting, soon: dogStanding, overtime: dogSleeping, dayOff: dogSleeping },
  chick: { counting: chickSitting, soon: chickAlert, overtime: chickSleeping, dayOff: chickSleeping },
  dragon: { counting: dragonReading, soon: dragonAlert, overtime: dragonSleeping, dayOff: dragonSleeping },
};

type Skin = CountdownAppearance["skin"];
const props = defineProps<{
  clock?: WorkCountdown;
  skin: Skin;
  failed?: boolean;
  playback?: PetPlayback;
  outfit?: Outfit;
  speech?: string;
}>();

// Head centre and brim height in logical pixels relative to the timer.
const heads = {
  cat: { counting: [28, 51], soon: [45, 54], overtime: [36, 49] },
  dog: { counting: [44, 55], soon: [39, 55], overtime: [37, 40] },
  chick: { counting: [52, 56], soon: [48, 56], overtime: [43, 49] },
  dragon: { counting: [52, 52], soon: [50, 54], overtime: [48, 43] },
};
const head = computed(() => {
  if (props.skin === "classic" || !props.clock) return;
  const phase = props.clock.state === "dayOff" ? "overtime" : props.clock.state;
  return heads[props.skin][phase];
});
const accessory = computed(() => {
  if (!head.value || !props.outfit) return;
  const [x, y] = head.value;
  const pin = props.outfit === "端午节" || props.outfit === "中秋节";
  return {
    left: x + (pin ? 7 : 0) + "px",
    bottom: y + "px",
    width: pin ? "16px" : "24px",
    backgroundPositionX: outfits.indexOf(props.outfit) * 20 + "%",
  };
});
const bubbleBottom = computed(() => {
  const brim = head.value?.[1] ?? 56;
  return Math.max(64, brim + (accessory.value ? 22 : 12)) + "px";
});

const petImage = computed(() => {
  return props.skin !== "classic" && props.clock ? petPoses[props.skin][props.clock.state] : undefined;
});
const durations = { celebrate: 1200, dribble: 2400, dance: 2600, rap: 2800, spin: 2700 };
const playing = ref<keyof typeof durations>();
const playId = ref(0);
let stopTimer: ReturnType<typeof setTimeout> | undefined;

watch(() => props.playback, (request) => {
  clearTimeout(stopTimer);
  playing.value = request?.action;
  if (request) {
    playId.value++;
    stopTimer = setTimeout(() => { playing.value = undefined; }, durations[request.action]);
  }
});

onUnmounted(() => clearTimeout(stopTimer));
</script>

<template>
  <template v-if="skin === 'chick'">
    <img :src="moves" hidden alt="" />
    <img :src="encore" hidden alt="" />
  </template>
  <ChickMove v-if="skin === 'chick' && playing && playing !== 'celebrate'"
    :key="playId" :action="playing" :duration="durations[playing]" />
  <span v-else-if="playing === 'celebrate' && clock?.state === 'overtime' && skin !== 'classic'"
    :key="'celebrate' + playId" class="float-celebration" :style="{ '--celebration-duration': durations.celebrate + 'ms' }">
    <CountdownCelebration :skin="skin" />
  </span>
  <template v-else-if="petImage">
    <img :src="petImage" class="float-pet" alt="" draggable="false" />
    <span v-if="accessory" class="pet-accessory" :data-outfit="outfit" :style="accessory" aria-hidden="true" />
    <span v-if="clock?.breakBadge" class="break-badge" aria-hidden="true">{{ clock.breakBadge }}</span>
    <span v-if="speech" class="pet-speech" :style="{ bottom: bubbleBottom }">{{ speech }}</span>
  </template>
  <span class="float-line" aria-hidden="true"></span>
  <span v-if="failed" class="float-status">操作失败</span>
  <span v-else-if="clock" class="float-time">{{ compactClockText(clock) }}</span>
  <span v-else class="float-status">读取中</span>
</template>

<style>
.float-clock {
  --indicator: #838e94;
  position: absolute;
  inset: auto 0 0;
  height: 27px;
  display: flex;
  align-items: stretch;
  background: #f6f7f7;
  border: 1px solid #c6cbcc;
  border-radius: 5px;
  user-select: none;
}
.float-clock[data-phase="soon"] { --indicator: #438a78; }
.float-clock[data-phase="overtime"] { --indicator: #b07147; }
.float-grip {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 5px;
  padding-left: 4px;
  cursor: grab;
  touch-action: none;
  font-size: 13px;
  line-height: 1;
  white-space: nowrap;
}
.float-grip:active { cursor: grabbing; }
.float-pet {
  position: absolute;
  bottom: 22px;
  inset-inline: 0;
  margin-inline: auto;
  max-width: 92px;
  max-height: 40px;
  transform-origin: center bottom;
}
.pet-accessory {
  position: absolute;
  aspect-ratio: 1;
  background: url("../assets/countdown/festivals.png") no-repeat 0 0 / 600% 100%;
  transform: translateX(-50%) rotate(-7deg);
}
.break-badge {
  position: absolute;
  right: 0;
  bottom: 46px;
  width: 29px;
  height: 16px;
  box-sizing: border-box;
  text-align: center;
  border-radius: 6px;
  border: 1px solid #b86d32;
  background: #ffe6a3;
  color: #713819;
  font: 11px/14px "Microsoft YaHei UI", sans-serif;
  pointer-events: none;
}
.break-badge::after {
  content: "";
  position: absolute;
  left: 4px;
  bottom: -3px;
  width: 4px;
  height: 4px;
  background: inherit;
  border: solid #b86d32;
  border-width: 0 1px 1px 0;
  transform: rotate(45deg);
}
.float-clock[data-phase="soon"] .break-badge::before {
  content: "";
  position: absolute;
  width: 2px;
  height: 2px;
  top: 19px;
  right: 4px;
  background: #ffc052;
  box-shadow: -2px 0 #ffc052, 2px 0 #ffc052, 0 -2px #ffc052, 0 2px #ffc052, -8px 4px #ed883c;
}
.pet-speech {
  position: absolute;
  left: 50%;
  transform: translateX(-50%);
  padding: 4px 7px;
  border: 1px solid #d7d3de;
  border-radius: 9px;
  background: #fffdf9;
  font: 11px/12px "Microsoft YaHei UI", sans-serif;
  color: #463d50;
}
.pet-speech::after {
  content: "";
  position: absolute;
  left: calc(50% - 3px);
  bottom: -4px;
  width: 6px;
  height: 6px;
  background: inherit;
  border-right: inherit;
  border-bottom: inherit;
  transform: rotate(45deg);
}
@media (prefers-reduced-motion: no-preference) {
  .float-pet-motion .float-pet { transition: transform 170ms ease-out; }
  .float-pet-motion .float-grip:hover .float-pet { transform: scaleY(1.025); }
  .float-pet-motion .float-grip:active .float-pet { transform: scaleY(0.95); }
}
.float-line {
  width: 3px;
  height: 13px;
  border-radius: 2px;
  background: var(--indicator);
}
.float-time {
  font-family: Consolas, "Microsoft YaHei UI", monospace;
  font-size: 14px;
  font-variant-numeric: tabular-nums;
}
.float-celebration { display: contents; }
</style>
