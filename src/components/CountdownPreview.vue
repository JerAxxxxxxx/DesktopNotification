<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from "vue";
import { outfits, petLine, speechDuration, type Outfit } from "../pets";
import { outfitOn } from "../almanac";
import { chickMoves, type CountdownAppearance, type PetPlayback } from "../types";
import type { WorkCountdown } from "../countdown";
import CountdownFace from "./CountdownFace.vue";

const props = defineProps<{
  skin: CountdownAppearance["skin"]; busy: boolean; visible: boolean; today: string; holidayOutfit: boolean;
}>();
defineEmits<{ challenge: [] }>();

const examples = {
  counting: { label: "平时", clock: { state: "counting", value: "00:54:08" } },
  friday: { label: "周五", clock: { state: "soon", value: "00:12:08", breakBadge: "周五" } },
  holidayEve: { label: "节前", clock: { state: "soon", value: "00:12:08", breakBadge: "节前" } },
  soon: { label: "最后半小时", clock: { state: "soon", value: "00:24:08" } },
  overtime: { label: "加班", clock: { state: "overtime", value: "01:10:08" } },
} as const satisfies Record<string, { label: string; clock: WorkCountdown }>;

const phase = ref<keyof typeof examples>("counting");
const states = computed(() => (Object.keys(examples) as (keyof typeof examples)[])
  .filter(key => props.skin !== "classic" || !("breakBadge" in examples[key].clock)));
watch(() => props.skin, skin => {
  if (skin === "classic" && !states.value.includes(phase.value)) selectPhase("counting");
});
const playback = ref<PetPlayback>();
const tryOn = ref<Outfit | "">("");
const outfit = computed(() => tryOn.value || (props.holidayOutfit ? outfitOn(props.today) : undefined));
const speech = ref("");
let speechTimer: ReturnType<typeof setTimeout>;
let lineIndex = 0;
function previewLine() {
  playback.value = undefined;
  clearTimeout(speechTimer);
  speech.value = petLine(examples[phase.value].clock, lineIndex++, outfit.value);
  speechTimer = setTimeout(() => { speech.value = ""; }, speechDuration);
}
watch([phase, tryOn, () => props.skin, playback], () => {
  speech.value = "";
}, { flush: "sync" });
onUnmounted(() => clearTimeout(speechTimer));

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
  <div class="widget-preview">
    <div class="preview-state-buttons" :class="{ 'pet-states': skin !== 'classic' }" role="group" aria-label="预览计时状态">
      <button v-for="state in states" :key="state" type="button"
        :aria-pressed="phase === state" @click="selectPhase(state)">{{ examples[state].label }}</button>
    </div>
    <div class="widget-preview-stage" :data-skin="skin">
      <div class="float-clock" :data-phase="examples[phase].clock.state">
        <div class="float-grip">
          <CountdownFace :key="skin" :skin="skin" :clock="examples[phase].clock" :playback="playback"
            :outfit="outfit" :speech="speech" />
        </div>
      </div>
    </div>
    <div v-if="skin !== 'classic'" class="widget-skin try-outfit">
      <select v-model="tryOn" aria-label="试戴节日装扮" @change="playback = undefined">
        <option value="">跟随设置</option>
        <option v-for="name in outfits" :key="name" :value="name">{{ name }}</option>
      </select>
      <button type="button" class="text-button" @click="previewLine">试说一句</button>
    </div>
    <div v-if="skin === 'chick'" class="preview-state-buttons chick-actions" role="group" aria-label="试播鸡哥动作">
      <button v-for="move in chickMoves" :key="move.action" type="button"
        @click="playback = { action: move.action }">{{ move.label }}</button>
    </div>
    <button v-if="skin !== 'classic'" class="text-button preview-celebration" type="button" @click="previewCelebration">
      试播下班彩蛋
    </button>
    <div v-if="skin === 'chick'" class="challenge">
      <button type="button" :disabled="busy" @click="$emit('challenge')">
        {{ visible ? '鸡哥罚球 · 3 球' : '显示悬浮窗并罚球' }}
      </button>
      <small>按住桌面上的鸡哥，指针进绿区松手。</small>
    </div>
  </div>
</template>

<style scoped>
.widget-preview { margin-top: 8px; }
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
.pet-states { grid-template-columns: 1fr 1fr 1fr auto 1fr; }
.pet-states button { padding-inline: 2px; }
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
.widget-preview-stage:not([data-skin="classic"]) { height: 116px; }
.try-outfit, .try-outfit button { font-size: 11px; }
.widget-preview-stage .float-clock {
  position: relative;
  inset: auto;
  width: 102px;
  padding-right: 16px;
  color: #343e44;
}
.widget-preview-stage .float-grip { cursor: default; }
.preview-celebration { margin-top: 5px; font-size: 11px; }
.challenge { margin-top: 8px; display: grid; gap: 4px; }
.challenge button { background: #273f58; color: white; border-radius: 6px; padding: 6px; font-size: 12px; }
.challenge small { color: #645775; font-size: 11px; }
</style>
