<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { localDateKey } from "../countdown";
import { powerAt, score, shoot, target, type DailyRecord } from "../freeThrows";
import basketball from "../assets/countdown/basketball.png";

const props = defineProps<{ now: number }>();
const emit = defineEmits<{ exit: [] }>();
const recordKey = "chick-free-throws";
const record = ref<DailyRecord>();
const saved = ref(true);
const best = computed(() => record.value?.date === localDateKey(new Date(props.now)) ? record.value.best : 0);
const shots = ref<boolean[]>([]);
const distances = [76, 68, 84];
const rim = ref(distances[0]);
const zone = computed(() => target(rim.value));
const power = ref(0);
const charging = ref<number>();
const flight = ref<ReturnType<typeof shoot>>();
const elapsed = ref(0);
const done = computed(() => shots.value.length === distances.length && !flight.value);
const hits = computed(() => shots.value.filter(Boolean).length);
const feedback = computed(() => {
  if (!flight.value || elapsed.value < 600) return "";
  return flight.value.result === "中" ? "命中!" : flight.value.result;
});

let start = 0;
let frame = 0;

function charge(event: PointerEvent) {
  if (event.button !== 0 || charging.value !== undefined || flight.value || done.value) return;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  charging.value = event.pointerId;
  start = event.timeStamp;
  function tick() {
    power.value = powerAt(performance.now() - start);
    frame = requestAnimationFrame(tick);
  }
  tick();
}

function cancelCharge() {
  if (charging.value === undefined) return;
  charging.value = undefined;
  power.value = 0;
  cancelAnimationFrame(frame);
}

function release(event: PointerEvent) {
  if (event.pointerId !== charging.value) return;
  cancelCharge();
  power.value = powerAt(event.timeStamp - start);
  const shot = shoot(power.value, rim.value);
  const hit = shot.result === "中";
  record.value = score(record.value, localDateKey(new Date(Date.now())), hit);
  try {
    localStorage.setItem(recordKey, JSON.stringify(record.value));
    saved.value = true;
  } catch {
    saved.value = false;
  }
  flight.value = shot;
  const launched = performance.now();
  function animate() {
    elapsed.value = performance.now() - launched;
    if (elapsed.value < 1350) {
      frame = requestAnimationFrame(animate);
      return;
    }
    shots.value.push(hit);
    flight.value = undefined;
    power.value = 0;
    rim.value = distances[shots.value.length % distances.length];
  }
  animate();
}

// Court coordinates use the ball center. The last part of the arc meets the
// rim, then the ball drops through the net or rebounds toward the shooter.
const ball = computed(() => {
  const shot = flight.value;
  if (!shot) return { x: 31, y: 24, angle: 0 };
  const t = elapsed.value / 600;
  const x = Math.min(shot.x, rim.value + 6);
  const angle = -360 * Math.min(t, 1.65);
  if (t <= 1) {
    return { x: 29 + (x - 29) * t, y: 17 + 11 * t - 60 * t * (1 - t), angle };
  }
  const fall = Math.min((t - 1) * 2.5, 1);
  const hit = shot.result === "中";
  const bounce = Math.min(Math.max((t - 1.4) * 2.8, 0), 1);
  if (x < rim.value - 14) {
    return { x: x + 6 * fall + 5 * bounce, y: 28 + 14 * fall - 17 * bounce * (1 - bounce), angle };
  }
  return {
    x: hit ? x + (rim.value - x) * fall : x - 12 * fall - 4 * bounce,
    y: 28 + 14 * fall - (hit ? 3 : 34) * fall * (1 - fall) - 17 * bounce * (1 - bounce),
    angle,
  };
});

function escape(event: KeyboardEvent) {
  if (event.key === "Escape") emit("exit");
}

onMounted(() => {
  try {
    const data = JSON.parse(localStorage.getItem(recordKey) ?? "null");
    if (Number.isSafeInteger(data?.streak) && Number.isSafeInteger(data?.best)) record.value = data;
  } catch {
    saved.value = false;
  }
  window.addEventListener("keydown", escape);
  window.addEventListener("blur", cancelCharge);
});
onUnmounted(() => {
  cancelAnimationFrame(frame);
  window.removeEventListener("keydown", escape);
  window.removeEventListener("blur", cancelCharge);
});
</script>

<template>
  <section class="court" aria-label="鸡哥罚球">
    <button class="exit" title="退出罚球" aria-label="退出罚球" @click="emit('exit')">×</button>
    <div v-if="done" class="result">
      <strong>{{ hits === 3 ? '三球全中!' : '命中 ' + hits + ' / 3' }}</strong>
      <span>{{ saved ? '今日最高连中 ' + best : '纪录未保存' }}</span>
      <button @click="shots = []">再来一局</button>
    </div>
    <div v-else class="play" @pointerdown="charge" @pointerup="release"
      @lostpointercapture="cancelCharge" @pointercancel="cancelCharge">
      <div class="attempts">
        <i v-for="(_, i) in distances" :key="i"
          :data-hit="feedback && i === shots.length ? flight?.result === '中' : shots[i]"></i>
      </div>
      <strong v-if="feedback || !flight" class="prompt" :class="{ success: feedback === '命中!' }">
        {{ feedback || (charging === undefined ? '按住蓄力' : '绿区松手') }}
      </strong>
      <span class="player" :class="{ shooting: flight }"></span>
      <span class="hoop" :style="{left: rim + 'px'}">
        <span class="net" :class="{ swish: feedback === '命中!' }"></span>
      </span>
      <img :src="basketball" draggable="false" alt="" class="ball"
        :style="{ transform: 'translate(' + ball.x + 'px,' + ball.y + 'px) rotate(' + ball.angle + 'deg)' }" />
      <span class="rim" :style="{left: rim + 'px'}"></span>
      <span class="meter">
        <span class="target" :style="{left: zone[0]*100+'%', right: (1-zone[1])*100+'%'}"></span>
        <i :style="{left: power*100+'%'}"></i>
      </span>
    </div>
  </section>
</template>

<style scoped>
.court {
  position: absolute;
  left: -1px;
  bottom: 26px;
  width: 102px;
  height: 55px;
  border-radius: 6px 6px 3px 3px;
  background: linear-gradient(160deg, #273f58, #132335);
  color: #f9fafc;
  overflow: hidden;
  font-size: 10px;
}
.court button { border: 0; padding: 0; cursor: pointer; }
.exit {
  position: absolute;
  z-index: 1;
  inset: 0 0 auto auto;
  width: 16px;
  height: 16px;
  color: #d8e5f1;
  background: transparent;
  font: 16px/1 Arial;
}
.exit:hover { background: #49627d; }
.play { height: 100%; touch-action: none; cursor: pointer; }
.play > * { position: absolute; pointer-events: none; }
.attempts { display: flex; gap: 3px; top: 5px; left: 5px; }
.attempts i { width: 6px; height: 6px; border: 1px solid #b1c1cc; border-radius: 50%; }
.attempts [data-hit="true"] { background: #5bf1ae; border-color: #5bf1ae; }
.attempts [data-hit="false"] { background: #ff806c; border-color: #ff806c; }
.prompt { left: 32px; width: 50px; top: 1px; text-align: center; color: #ffe4a6; }
.success { color: #5bf1ae; }
.player {
  width: 48px;
  height: 40px;
  left: -5px;
  top: 7px;
  background: url("../assets/countdown/chick-encore.png") -144px 0 / 288px 40px no-repeat;
}
.player.shooting { background-position-x: -192px; }
.ball { left: -4.5px; top: -4.5px; width: 9px; height: 9px; }
.hoop { top: 28px; }
.hoop::before {
  content: "";
  position: absolute;
  left: 10px;
  top: -12px;
  width: 3px;
  height: 15px;
  background: #dbedfb;
  border-radius: 1px;
}
.net {
  position: absolute;
  left: -8px;
  width: 16px;
  height: 10px;
  clip-path: polygon(0 0,100% 0,80% 100%,20% 100%);
  background: repeating-linear-gradient(60deg, #c2d9e8 0 1px, transparent 1px 4px),
              repeating-linear-gradient(-60deg, #c2d9e8 0 1px, transparent 1px 4px);
}
.rim { top: 27px; margin-left: -9px; width: 20px; height: 2px; background: #ff8752; border-radius: 2px; }
@media (prefers-reduced-motion: no-preference) {
  .swish { transform-origin: top; animation: swish 380ms ease-out; }
  @keyframes swish {
    35% { transform: skewX(12deg) scaleY(1.35); }
    68% { transform: skewX(-8deg) scaleY(.94); }
  }
}
.meter { inset: auto 6px 3px; height: 4px; border-radius: 4px; background: #586985; }
.target { position: absolute; height: 100%; background: #51e7a4; border-inline: 1px solid white; }
.meter i { position: absolute; top: -2px; margin-left: -1.5px; width: 3px; height: 8px; background: #ffcf52; box-shadow: 0 0 0 1px #162637; }
.result { display: grid; justify-items: center; align-content: center; height: 100%; line-height: 16px; }
.result strong { color: #ffe4a6; font-size: 12px; }
.result button { background: #72edb5; color: #122d30; border-radius: 4px; padding: 2px 9px; font-size: 11px; }
</style>
