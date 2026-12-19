<script setup lang="ts">
import { ref, shallowRef, onMounted, onUnmounted } from "vue";
import { invoke } from "@tauri-apps/api/core";
import CountdownFace from "../../../src/components/CountdownFace.vue";
import { getWorkCountdown, type WorkCountdown } from "../../../src/countdown";

const params = new URLSearchParams(location.search);
const single = params.get("skin") === "chick" ? "chick" : params.has("skin") ? "classic" : null;
const states = [
  { label: "上班中", seconds: 7548 },
  { label: "最后半小时", seconds: 1448 },
  { label: "加班", seconds: -4208 },
  { label: "休息日", seconds: null },
];
const selected = ref(0);
const clock = shallowRef<WorkCountdown>();
const dark = ref(false);
const error = ref("");
const classic = ref<HTMLCanvasElement>();
const chick = ref<HTMLCanvasElement>();
const schedule = { days: Array(7).fill(true), startTime: "12:00", followHolidayCalendar: false };
const noon = new Date(2026, 11, 18, 12).getTime();
let started = Date.now();
let frame = 0;
let timer: ReturnType<typeof setTimeout>;
let left: number | null = null;

async function tick() {
  const current = ++frame;
  clearTimeout(timer);
  const elapsed = Date.now() - started;
  const base = states[selected.value].seconds;
  const seconds = base === null ? null : base - Math.floor(elapsed / 1000);
  const view = seconds === null ? { state: "dayOff" } as const
    : getWorkCountdown(schedule, noon - seconds * 1000);
  try {
    if (!single) {
      const dpi = Math.round(window.devicePixelRatio * 96);
      const data = await invoke<ArrayBuffer>("frames", { seconds, dpi });
      if (current !== frame) return;
      let offset = 0;
      for (const [canvas, height] of [[classic.value!, 27], [chick.value!, 82]] as const) {
        const w = Math.round(102 * dpi / 96);
        const h = Math.round(height * dpi / 96);
        if (canvas.width !== w || canvas.height !== h) {canvas.width = w; canvas.height = h;}
        const pixels = new Uint8ClampedArray(data, offset, w * h * 4);
        canvas.getContext("2d")!.putImageData(new ImageData(pixels, w, h), 0, 0);
        offset += pixels.length;
      }
    }
    clock.value = view;
    left = seconds;
    error.value = "";
  } catch (e) { error.value = String(e); }
  if (current === frame) timer = setTimeout(tick, 1000 - (Date.now() - started) % 1000);
}

function choose(index: number) {
  selected.value = index;
  started = Date.now();
  void tick();
}
async function launch(chick: boolean) {
  try { await invoke("launch", { chick, seconds: left }); }
  catch (e) { error.value = String(e); }
}
onMounted(() => { void tick(); window.addEventListener("resize", tick); });
onUnmounted(() => { frame++; clearTimeout(timer); window.removeEventListener("resize", tick); });
</script>

<template>
  <div v-if="single" class="float-clock" :data-phase="clock?.state" @contextmenu.prevent>
    <div class="float-grip"><CountdownFace :clock="clock" :skin="single" /></div>
  </div>
  <main v-else @contextmenu.prevent>
    <header>
      <div><strong>OFFWORK</strong><h1>悬浮窗对比</h1></div>
      <button class="background" :aria-pressed="dark" @click="dark = !dark">
        <i :class="{ inverse: dark }"></i>{{ dark ? "浅色背景" : "深色背景" }}
      </button>
    </header>
    <nav>
      <button v-for="(state,index) in states" :key="state.label" :aria-pressed="selected === index"
        @click="choose(index)">{{ state.label }}</button>
    </nav>
    <section :class="{ dark }">
      <div v-for="native in [false,true]" :key="String(native)" class="column">
        <h2>{{ native ? "原生" : "现版" }} <small>{{ native ? "Direct2D" : "WebView2" }}</small></h2>
        <template v-if="native">
          <canvas :ref="el => classic = el as HTMLCanvasElement" style="height:27px" />
          <canvas :ref="el => chick = el as HTMLCanvasElement" style="height:82px" />
        </template>
        <template v-else>
          <div v-for="skin in (['classic','chick'] as const)" :key="skin" class="sample" :style="{height: skin === 'classic' ? '27px' : '82px'}">
            <div class="float-clock" :data-phase="clock?.state">
              <div class="float-grip"><CountdownFace :clock="clock" :skin="skin" /></div>
            </div>
          </div>
        </template>
      </div>
    </section>
    <footer>
      <h3>单独试用原生悬浮窗</h3>
      <div class="actions">
        <button @click="launch(false)">极简时钟</button>
        <button @click="launch(true)">静态鸡哥</button>
      </div>
      <p v-if="error" role="alert">{{ error }}</p>
      <p v-else>试用时对比页会关闭。可拖动，悬停点 × 退出。仅演示计时，不发送提醒。</p>
    </footer>
  </main>
</template>

<style>
* { box-sizing: border-box; }
body { margin: 0; user-select:none; font: 14px/1.5 "Segoe UI","Microsoft YaHei UI",sans-serif; color: #343e44; }
main { min-height: 100vh; background:#faf9fd; padding: 22px 26px; color: #302944; }
header, .actions {display:flex; align-items:center; justify-content:space-between;}
strong {color:#7854b4; font-size:11px; letter-spacing:2px;}
h1,h2,h3,p { margin:0; }
h1 {font-size:22px;letter-spacing:.3px;}
button {font:inherit; color:inherit; background:none; border:0; cursor:pointer; border-radius:8px; padding:7px;}
button:focus-visible {outline:2px solid #9770cf;}
.background {font-size:12px;display:flex;align-items:center;gap:6px;color:#615873;}
.background:hover {background:#efecf5;}
i {width:14px;height:14px;border-radius:100%;background:linear-gradient(90deg,#514963 50%,#fff 50%);border:1px solid #514963;}
.inverse {transform:rotate(180deg);}
nav {display:grid;grid-template-columns:repeat(4,1fr);padding:4px; background:#efedf6; border-radius:12px; margin:16px 0 14px;}
nav button {font-size:13px;color:#665f77; }
nav button:hover {color:#4c3379;}
nav [aria-pressed=true] {color:#593b91;font-weight:600;background:white;box-shadow:0 1px 4px #42305e1c;}
section {display:grid;grid-template-columns:1fr 1fr;border-radius:16px;background:#e8e5f3;padding:18px 0 25px;}
.column {display:flex;align-items:center;flex-direction:column;}
.column + .column {border-left:1px solid #8573a638;}
h2 {font-size:14px; margin-bottom:20px;}
small {font:12px "Segoe UI",sans-serif;opacity:.77;padding-left:3px;}
.dark {color:#f2effb; background:#2b293a;}
.dark .column + .column{border-color:#ffffff26;}
.sample, canvas {width:102px;position:relative;color:#343e44;}
.sample + .sample, canvas + canvas {margin-top:6px;}
.float-clock .float-grip {cursor:default;}
h3 {font-size:13px; margin: 19px 0 9px;}
.actions {gap:10px;}
.actions button {flex:1; border:1px solid #d1c5e5; background:#fff; color:#633fa0;font-weight:600; padding:8px;}
.actions button:hover {background:#f0eafa;}
.actions button:last-child {background:#7452ae; color:white;border-color:#7452ae;}
.actions button:last-child:hover {background:#604397;}
p {font-size:12px;color:#6e667f;margin-top:10px;}
[role=alert]{color:#a63838;}
</style>
