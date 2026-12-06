<script setup lang="ts">
import type { CountdownAppearance } from "../types";
import catStretch from "../assets/countdown/cat-stretch.png";
import dogStanding from "../assets/countdown/dog-standing.png";
import chickBounce from "../assets/countdown/chick-bounce.png";
import basketball from "../assets/countdown/basketball.png";
import dragonOpen from "../assets/countdown/dragon-alert.png";
import dragonClosing from "../assets/countdown/dragon-closing.png";
import dragonClosed from "../assets/countdown/dragon-reading.png";

defineProps<{ skin: Exclude<CountdownAppearance["skin"], "classic"> }>();
</script>

<template>
  <template v-if="skin === 'cat'">
    <img :src="catStretch" class="float-pet cat-stretch" alt="" draggable="false" />
  </template>
  <template v-else-if="skin === 'dog'">
    <img :src="dogStanding" class="float-pet dog-without-tail" alt="" draggable="false" />
    <img :src="dogStanding" class="float-pet dog-wagging-tail" alt="" draggable="false" />
  </template>
  <template v-else-if="skin === 'chick'">
    <img :src="chickBounce" class="float-pet chick-bounce" alt="" draggable="false" />
    <img :src="basketball" class="bouncing-ball" alt="" draggable="false" />
  </template>
  <template v-else>
    <img :src="dragonOpen" class="float-pet dragon-open" alt="" draggable="false" />
    <img :src="dragonClosing" class="float-pet dragon-closing" alt="" draggable="false" />
    <img :src="dragonClosed" class="float-pet dragon-closed" alt="" draggable="false" />
  </template>
</template>

<style scoped>
.cat-stretch { animation: stretch var(--celebration-duration) ease-in-out both; }
@keyframes stretch {
  0%, 100% { scale: .85 .96; }
  42%, 70% { scale: 1.06 1; }
}
.dog-without-tail {
  clip-path: polygon(0 0, 58% 0, 58% 34%, 64% 37%, 68% 42%, 76% 49%, 100% 49%, 100% 100%, 0 100%);
}
.dog-wagging-tail {
  clip-path: polygon(58% 0, 100% 0, 100% 48%, 76% 48%, 68% 42%, 64% 38%, 58% 35%);
  transform-origin: 68% 43%;
  animation: wag calc(var(--celebration-duration) / 4) ease-in-out 4;
}
@keyframes wag {
  25% { rotate: -14deg; }
  75% { rotate: 15deg; }
}
.chick-bounce { animation: pat var(--celebration-duration) ease-in-out both; }
@keyframes pat {
  0%, 39%, 100% { scale: 1.08; }
  21% { scale: 1.12 1.04; }
}
.bouncing-ball {
  position: absolute;
  width: 13px;
  height: 13px;
  left: calc(50% + 13px);
  bottom: 22px;
  animation: bounce var(--celebration-duration) ease-in-out both;
}
@keyframes bounce {
  0% { translate: 0 -8px; rotate: -16deg; }
  25%, 87%, 100% { translate: 0 0; }
  25% { rotate: 0deg; }
  53% { translate: 0 -7px; rotate: 25deg; }
  87%, 100% { rotate: 48deg; }
}
.dragon-open { animation: open-book var(--celebration-duration) step-end both; }
.dragon-closing { animation: closing-book var(--celebration-duration) step-end both; }
.dragon-closed { animation: closed-book var(--celebration-duration) step-end both; }
@keyframes open-book {
  0% { opacity: 1; }
  28%, 100% { opacity: 0; }
}
@keyframes closing-book {
  0%, 60%, 100% { opacity: 0; }
  28% { opacity: 1; }
}
@keyframes closed-book {
  0% { opacity: 0; }
  60%, 100% { opacity: 1; }
}
</style>
