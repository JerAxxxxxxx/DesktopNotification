<script setup lang="ts">
import { ref } from "vue";
import { chickMoves, type CountdownAppearance, type PetPlayback } from "../types";
import type { WorkCountdown } from "../countdown";
import CountdownFace from "./CountdownFace.vue";

defineProps<{ skin: CountdownAppearance["skin"] }>();

const examples = {
  counting: { label: "平时", clock: { state: "counting", value: "00:54:08" } },
  soon: { label: "最后半小时", clock: { state: "soon", value: "00:24:08" } },
  overtime: { label: "加班", clock: { state: "overtime", value: "01:10:08" } },
} as const satisfies Record<string, { label: string; clock: WorkCountdown }>;

const phase = ref<keyof typeof examples>("counting");
const playback = ref<PetPlayback>();

function selectPhase(value: keyof typeof examples) {
  phase.value = value;
  playback.value = undefined;
}

function previewCelebration() {
  phase.value = "overtime";
  playback.value = { action: "celebrate" };
}
</script>

<template>
  <details class="widget-preview">
    <summary>预览皮肤</summary>
    <div class="preview-state-buttons" role="group" aria-label="预览计时状态">
      <button v-for="(example, state) in examples" :key="state" type="button"
        :aria-pressed="phase === state" @click="selectPhase(state)">{{ example.label }}</button>
    </div>
    <div class="widget-preview-stage">
      <div class="float-clock" :data-phase="phase">
        <div class="float-grip">
          <CountdownFace :key="skin" :skin="skin" :clock="examples[phase].clock" :playback="playback" />
        </div>
      </div>
    </div>
    <div v-if="skin === 'chick'" class="preview-state-buttons chick-actions" role="group" aria-label="试播鸡哥动作">
      <button v-for="move in chickMoves" :key="move.action" type="button"
        @click="playback = { action: move.action }">{{ move.label }}</button>
    </div>
    <button v-if="skin !== 'classic'" class="text-button preview-celebration" type="button" @click="previewCelebration">
      试播下班彩蛋
    </button>
  </details>
</template>

<style scoped>
.widget-preview { margin-top: 8px; }
.widget-preview summary { cursor: pointer; color: #614479; font-size: 12px; }
.preview-state-buttons {
  display: grid;
  grid-template-columns: 1fr auto 1fr;
  gap: 2px;
  margin: 7px 0 5px;
}
.preview-state-buttons button {
  padding: 4px 5px;
  background: #f7f3fa;
  color: #645775;
  font-size: 11px;
  white-space: nowrap;
}
.preview-state-buttons [aria-pressed="true"] { background: #e9def6; color: #44306b; font-weight: 600; }
.chick-actions { grid-template-columns: 1fr 1fr; }
.chick-actions button:hover { background: #e9def6; }
.widget-preview-stage {
  display: grid;
  place-items: end center;
  height: 78px;
  padding-bottom: 7px;
  border-radius: 7px;
  background: #273043;
}
.widget-preview-stage .float-clock {
  position: relative;
  inset: auto;
  width: 102px;
  padding-right: 16px;
  color: #343e44;
}
.widget-preview-stage .float-grip { cursor: default; }
.preview-celebration { margin-top: 5px; font-size: 11px; }
</style>
