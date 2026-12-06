<script setup lang="ts">
import basketball from "../assets/countdown/basketball.png";
import type { ChickAction } from "../types";

defineProps<{ action: ChickAction; duration: number }>();
</script>

<template>
  <span class="chick-move" :data-move="action" :style="{ '--duration': duration + 'ms' }" aria-hidden="true">
    <span class="pose"></span>
    <img v-if="action === 'dribble'" :src="basketball" class="cross-ball" alt="" draggable="false" />
    <img v-if="action === 'spin'" :src="basketball" class="spin-ball" alt="" draggable="false" />
    <template v-if="action === 'rap'">
      <span class="note">♫</span>
      <span class="note reply">♪</span>
    </template>
  </span>
</template>

<style scoped>
.chick-move {
  --beat: calc(var(--duration) / 2);
  position: absolute;
  bottom: 22px;
  inset-inline: 0;
  margin-inline: auto;
  width: 48px;
  height: 40px;
  isolation: isolate;
  transform-origin: center bottom;
}
/* Match the seated chick's 33.5px head width, keeping feet and props in sync. */
[data-move="dribble"] { scale: 1.18; }
[data-move="dance"] { scale: 1.31; }
[data-move="rap"] { scale: 1.29; }
[data-move="spin"] { scale: 1.52; }
.pose {
  position: absolute;
  inset: 0;
  background: url("../assets/countdown/chick-moves.png") 0 0 / 288px 40px no-repeat;
}
[data-move="dribble"] .pose { animation: pass var(--beat) step-end 2 both; }
@keyframes pass {
  0%, 91%, 100% { background-position-x: 0; scale: 1 1; }
  11% { background-position-x: -48px; scale: 1 1; }
  22%, 72% { background-position-x: -96px; scale: 1 1; }
  41% { background-position-x: 0; scale: -1 1; }
  61% { background-position-x: -48px; scale: -1 1; }
}
.cross-ball {
  position: absolute;
  width: 8px;
  height: 8px;
  left: 20px;
  bottom: 0;
  animation: crossover var(--beat) linear 2 both, depth var(--beat) step-end 2 both;
}
/* The ball bounces in the leg gap and passes behind the receiving knee. */
@keyframes crossover {
  0%, 7%, 100% { translate: -20px -4px; rotate: 0deg; }
  25%, 75% { translate: 0 0; rotate: 180deg; }
  46%, 57% { translate: 20px -4px; rotate: 360deg; }
  96% { translate: -20px -4px; rotate: 0deg; }
}
@keyframes depth {
  0%, 46%, 96%, 100% { z-index: 1; }
  25%, 75% { z-index: -1; }
}
[data-move="dance"] .pose {
  animation: turn var(--beat) step-end 2 both, shoulder var(--beat) ease-out 2 both;
}
@keyframes turn {
  0%, 45%, 95%, 100% { background-position-x: -144px; scale: 1 1; }
  14%, 37% { background-position-x: -192px; scale: 1 1; }
  24% { background-position-x: -240px; scale: 1 1; }
  64%, 87% { background-position-x: -192px; scale: -1 1; }
  74% { background-position-x: -240px; scale: -1 1; }
}
@keyframes shoulder {
  0%, 45%, 50%, 95%, 100% { translate: 0 0; }
  12% { translate: -2px -2px; }
  25%, 35% { translate: 6px 0; }
  31% { translate: 3px 0; }
  62% { translate: 2px -2px; }
  75%, 85% { translate: -6px 0; }
  81% { translate: -3px 0; }
}
[data-move="rap"] .pose, [data-move="spin"] .pose {
  background-image: url("../assets/countdown/chick-encore.png");
}
[data-move="rap"] .pose { animation: rap var(--duration) step-end both; }
@keyframes rap {
  0%, 92%, 100% { background-position-x: 0; }
  10%, 30%, 50%, 70%, 84% { background-position-x: -48px; }
  20%, 40%, 60%, 78% { background-position-x: -96px; }
}
.note {
  position: absolute;
  left: -6px;
  top: 13px;
  color: #ffda70;
  font: bold 14px/1 "Segoe UI Symbol";
  -webkit-text-stroke: 2px #312237;
  paint-order: stroke fill;
  --drift: -6px;
  animation: notes calc(var(--duration) * .2) ease-out calc(var(--duration) * .1) 4 both;
}
.reply {
  left: auto;
  right: -6px;
  color: #f4a6dd;
  --drift: 6px;
  animation-delay: calc(var(--duration) * .2);
}
@keyframes notes {
  0% { opacity: 0; translate: 0 4px; }
  18%, 70% { opacity: 1; }
  100% { opacity: 0; translate: var(--drift) -11px; }
}
[data-move="spin"] .pose { animation: catch-ball var(--duration) step-end both; }
@keyframes catch-ball {
  0%, 76% { background-position-x: -144px; }
  19% { background-position-x: -192px; }
  87%, 100% { background-position-x: -240px; z-index: 1; }
}
.spin-ball {
  position: absolute;
  width: 8.5px;
  height: 8.5px;
  left: 29.75px;
  top: 5px;
  animation: toss var(--duration) linear both, spin var(--duration) linear both;
}
/* The middle pose's fingertip is at (34, 13.5) in the 48 × 40 frame. */
@keyframes toss {
  0%, 9% { translate: 2px 8px; animation-timing-function: ease-out; }
  19% { translate: 3px -2.5px; animation-timing-function: ease-in; }
  26%, 71% { translate: 0 0; }
  76% { translate: 3px -1.5px; animation-timing-function: ease-in; }
  85% { translate: 3px 8px; }
  91%, 100% { translate: 1px 19px; }
}
@keyframes spin {
  0%, 9% { rotate: 0turn; }
  71% { rotate: 4turn; animation-timing-function: ease-out; }
  91%, 100% { rotate: 4.75turn; }
}
</style>
