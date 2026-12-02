<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from "vue";
import { compactClockText, type WorkCountdown } from "../countdown";
import type { CountdownAppearance } from "../types";
import CountdownCelebration from "./CountdownCelebration.vue";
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
  celebration?: number;
}>();

const petImage = computed(() => {
  return props.skin !== "classic" && props.clock ? petPoses[props.skin][props.clock.state] : undefined;
});
const celebrationDuration = 1200;
const playing = ref(false);
let stopTimer: ReturnType<typeof setTimeout> | undefined;

watch(() => props.celebration, (request) => {
  clearTimeout(stopTimer);
  playing.value = Boolean(request);
  if (playing.value) stopTimer = setTimeout(() => { playing.value = false; }, celebrationDuration);
});

onUnmounted(() => clearTimeout(stopTimer));
</script>

<template>
  <span v-if="playing && clock?.state === 'overtime' && skin !== 'classic'"
    :key="celebration" class="float-celebration" :style="{ '--celebration-duration': celebrationDuration + 'ms' }">
    <CountdownCelebration :skin="skin" />
  </span>
  <img v-else-if="petImage" :src="petImage" class="float-pet" alt="" draggable="false" />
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
