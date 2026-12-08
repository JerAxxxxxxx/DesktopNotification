<script setup lang="ts">
import { defineAsyncComponent, computed, onMounted, onUnmounted, ref } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { emit, listen, type UnlistenFn } from "@tauri-apps/api/event";
import Icon from "./AppIcon.vue";
import CountdownPreview from "./CountdownPreview.vue";
import PaydayPanel from "./PaydayPanel.vue";

import { version as appVersion } from "../../package.json";
import { getWorkCountdown, localDateKey } from "../countdown";
import { defaultSettings } from "../defaults";
import type { CountdownAppearance, Snapshot } from "../types";

const HolidayPanel = defineAsyncComponent(() => import("./HolidayPanel.vue"));
const connected = isTauri();
const settings = ref(structuredClone(defaultSettings));
const snapshot = ref<Snapshot | null>(null);
const busy = ref(false);
const error = ref("");
const readError = ref("");
const toast = ref("");
const now = ref(Date.now());
const workClock = computed(() =>
  getWorkCountdown(snapshot.value?.settings ?? defaultSettings, now.value, snapshot.value?.temporaryWorkDate),
);
const workClockLabel = computed(() =>
  workClock.value.state === "overtime" ? "已加班" :
    workClock.value.state === "dayOff" ? "休息日" : "距离下班",
);
const dirty = computed(
  () =>
    snapshot.value &&
    JSON.stringify(settings.value) !== JSON.stringify(snapshot.value.settings),
);
const weekdays = ["一", "二", "三", "四", "五", "六", "日"];
const phaseLabel = computed(
  () =>
    ({
      scheduled: "提醒已安排",
      due: "已到提醒时间",
      paused: "今日已暂停",
      dayOff: "今天休息",
      finished: "今日提醒已结束",
    })[snapshot.value?.phase || "scheduled"],
);
const nextLabel = computed(() =>
  snapshot.value?.nextAt
    ? new Date(snapshot.value.nextAt * 1000).toLocaleTimeString("zh-CN", {
        hour: "2-digit",
        minute: "2-digit",
        hour12: false,
      })
    : "— — : — —",
);
const temporaryToday = computed(() => snapshot.value?.temporaryWorkDate === localDateKey(new Date(now.value)));
const todayHeading = computed(() => workClock.value.state === "dayOff" ? "今天休息" :
  (temporaryToday.value ? "今天临时上班 · " : "今天 ") + (snapshot.value?.settings.startTime ?? defaultSettings.startTime) + " 下班");
const reminderSummary = computed(() => {
  if (!snapshot.value) return "正在读取提醒安排";
  if (snapshot.value.paused) return "今日下班提醒已暂停";
  if (workClock.value.state === "dayOff") return "今天没有下班和久坐提醒";
  if (snapshot.value.nextAt != null) return "下次下班提醒 " + nextLabel.value;
  return phaseLabel.value;
});
const today = computed(() =>
  new Date(now.value).toLocaleDateString("zh-CN", {
    month: "long",
    day: "numeric",
    weekday: "long",
  }),
);
let interval: ReturnType<typeof setInterval>;
let toastTimer: ReturnType<typeof setTimeout>;
const unlisteners: UnlistenFn[] = [];

async function refresh() {
  if (!connected) return;
  try {
    const data = await invoke<Snapshot>("get_snapshot");
    if (!snapshot.value) settings.value = structuredClone(data.settings);
    snapshot.value = data;
    readError.value = "";
  } catch (e) {
    readError.value = `读取设置失败，将自动重试。${e}`;
  }
}
function notify(message: string) {
  toast.value = message;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (toast.value = ""), 3500);
}
async function run(operation: () => Promise<void>) {
  if (busy.value || !connected || !snapshot.value) return;
  busy.value = true;
  error.value = "";
  try {
    await operation();
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}
async function save() {
  await run(async () => {
    const data = await invoke<Snapshot>("save_settings", {
      settings: JSON.parse(JSON.stringify(settings.value)),
    });
    snapshot.value = data;
    settings.value = structuredClone(data.settings);
    notify("设置已保存，新的提醒安排已生效");
  });
}
async function action(value: "pause" | "resume" | "work_today" | "cancel_work_today") {
  await run(async () => {
    snapshot.value = await invoke<Snapshot>("reminder_action", {
      action: value,
    });
    notify(
      { pause: "今天不再提醒，明天自动恢复", resume: "今日提醒已恢复", work_today: "已开启今天的上班安排，次日自动恢复", cancel_work_today: "已取消临时上班" }[value],
    );
  });
}
async function test() {
  await run(async () => {
    await invoke("test_reminder");
    notify("已发送测试提醒，使用的是已保存的设置");
  });
}
async function toggleCountdown() {
  await run(async () => {
    const visible = !snapshot.value?.countdownVisible;
    await invoke("set_countdown_visibility", { visible });
    await refresh();
    notify(visible ? "下班倒计时已显示，可拖动移动" : "倒计时已隐藏，可从托盘重新打开");
  });
}

async function startChallenge() {
  await run(async () => {
    if (!snapshot.value?.countdownVisible) {
      await invoke("set_countdown_visibility", { visible: true });
    }
    await emit("start-chick-challenge");
    notify("在桌面悬浮窗投篮，点球场右上角 × 退出");
  });
}

async function changeAppearance(patch: Partial<CountdownAppearance>) {
  if (!snapshot.value) return;
  await run(async () => {
    snapshot.value = await invoke<Snapshot>("set_countdown_appearance", {
      appearance: { ...snapshot.value!.countdownAppearance, ...patch },
    });
  });
}

onMounted(async () => {
  clockInterval = setInterval(() => { now.value = Date.now(); }, 1000);
  if (connected) {
    interval = setInterval(() => void refresh(), 5000);
    await refresh();
    unlisteners.push(await listen("state-changed", () => refresh()));
    unlisteners.push(await listen("reminder-shown", () => refresh()));
  }
});
let clockInterval: ReturnType<typeof setInterval>;
onUnmounted(() => {
  clearInterval(interval);
  clearInterval(clockInterval);
  clearTimeout(toastTimer);
  unlisteners.forEach((fn) => fn());
});
</script>

<template>
  <main class="app-shell">
    <header class="page-header">
      <div class="brand">
        <div class="brand-symbol"><Icon name="sun" :size="28" /></div>
        <div>
          <h1>下班啦<span>OFFWORK</span></h1>
          <p>工作有时，生活也是。</p>
        </div>
      </div>
      <div class="header-date"><span class="live-dot" /> {{ today }}</div>
    </header>
    <div v-if="!connected" class="notice">
      当前为界面预览。请在桌面应用中设置和接收提醒。
    </div>
    <div v-if="error || readError || snapshot?.warning" class="notice error" role="alert">
      {{ error || readError || snapshot?.warning }}
    </div>

    <section class="hero" :data-phase="workClock.state" aria-label="今日计时">
      <div class="hero-copy">
        <span class="eyebrow">今日安排</span>
        <h2>{{ todayHeading }}</h2>
        <div class="today-actions">
          <span>{{ reminderSummary }}</span>
          <button v-if="workClock.state === 'dayOff' || temporaryToday" :disabled="busy || !snapshot"
            @click="action(temporaryToday ? 'cancel_work_today' : 'work_today')">{{ temporaryToday ? "取消临时上班" : "今天临时上班" }}</button>
          <button v-if="workClock.state !== 'dayOff' && snapshot && snapshot.phase !== 'finished'" :disabled="busy"
            @click="action(snapshot.paused ? 'resume' : 'pause')">{{ snapshot.paused ? "恢复今日提醒" : "今天不再提醒" }}</button>
        </div>
      </div>
      <div class="hero-art" aria-hidden="true">
      </div>
      <div class="hero-clock">
        <span class="hero-clock-label"><span class="tiny-dot" />{{ workClockLabel }}</span>
        <p v-if="workClock.state !== 'dayOff'" class="hero-clock-value">{{ workClock.value }}</p>
        <p v-else class="hero-clock-value day-off">休息中</p>
      </div>
    </section>

    <HolidayPanel :now="now" />
    <PaydayPanel :now="now" />

    <div class="workspace-grid">
      <form class="settings-card" :inert="connected && (!snapshot || busy)" @submit.prevent="save">
        <div class="section-heading">
          <div>
            <h2><Icon name="clock" /> 提醒安排</h2>
          </div>
          <label class="sedentary-setting">久坐提醒
            <select v-model.number="settings.sedentaryMinutes" aria-label="久坐提醒间隔">
              <option :value="0">关闭</option>
              <option v-for="minutes in [30, 45, 60]" :key="minutes" :value="minutes">每 {{ minutes }} 分钟</option>
            </select>
          </label>
        </div>
        <div class="time-fields">
          <label
            >下班时间<input
              v-model="settings.startTime"
              type="time"
              required
              aria-label="下班时间" /></label
          ><span class="time-separator">至</span
          ><label
            >停止提醒时间<input
              v-model="settings.endTime"
              type="time"
              required
              aria-label="停止提醒时间"
          /></label>
        </div>
        <div class="interval-row">
          <div>
            <label for="interval">重复提醒间隔</label>
          </div>
          <div class="number-field">
            <input
              id="interval"
              v-model.number="settings.intervalMinutes"
              type="number"
              min="1"
              max="1440"
              step="1"
              required
            /><span>分钟</span>
          </div>
        </div>
        <div class="calendar-rule toggle-row">
          <span id="calendar-rule-title">跟随法定放假与调休</span>
          <input
            v-model="settings.followHolidayCalendar"
            type="checkbox"
            class="switch"
            role="switch"
            aria-labelledby="calendar-rule-title"
          />
        </div>
        <fieldset class="days-field">
          <legend>{{ settings.followHolidayCalendar ? "日历未收录时，按以下星期提醒" : "哪些天提醒" }}</legend>
          <div class="day-buttons">
            <button
              v-for="(day, index) in weekdays"
              :key="day"
              type="button"
              :class="{ selected: settings.days[index] }"
              :aria-pressed="settings.days[index]"
              :aria-label="`星期${day}`"
              @click="settings.days[index] = !settings.days[index]"
            >
              {{ day }}
            </button>
          </div>
        </fieldset>
        <div class="divider" />
        <details class="more-settings"><summary>提醒文案、声音与自启动</summary>
        <label class="message-label" for="message"
          >提醒文案<span>{{ settings.message.length }} / 200</span></label
        ><textarea
          id="message"
          v-model="settings.message"
          maxlength="200"
          rows="2"
          required
          placeholder="写一句想在下班时对自己说的话…"
        />
        <div class="settings-toggles">
          <div class="toggle-row">
            <span class="option-icon"><Icon name="volume" /></span>
            <label for="sound">提示音</label>
            <input
              id="sound"
              v-model="settings.sound"
              type="checkbox"
              class="switch"
              role="switch"
            />
          </div>
          <div class="toggle-row">
            <span class="option-icon"><Icon name="power" /></span>
            <label for="autostart">登录后自动启动</label>
            <input
              id="autostart"
              v-model="settings.autostart"
              type="checkbox"
              class="switch"
              role="switch"
            />
          </div>
        </div>
        </details>
        <div class="form-footer">
          <span :class="{ unsaved: dirty }"
            ><span class="tiny-dot" />{{
              dirty ? "有尚未保存的修改" : "设置仅保存在这台电脑"
            }}</span
          ><button class="primary" type="submit" :disabled="busy || !snapshot">
            <Icon name="check" :size="17" />{{ busy ? "处理中…" : "保存设置" }}
          </button>
        </div>
      </form>

      <aside class="sidebar">
        <section class="preview-card widget-card">
          <div class="section-heading">
            <h3>桌面悬浮窗</h3>
            <Icon name="clock" :size="19" />
          </div>
          <label class="widget-skin">
            <span>皮肤</span>
            <select
              :value="snapshot?.countdownAppearance.skin ?? 'classic'"
              :disabled="busy || !snapshot"
              @change="changeAppearance({ skin: ($event.target as HTMLSelectElement).value as CountdownAppearance['skin'] })"
            >
              <option value="classic">极简时钟</option>
              <option value="cat">趴趴猫</option>
              <option value="dog">伯恩山小狗</option>
              <option value="chick">鸡哥</option>
              <option value="dragon">星辰白龙</option>
            </select>
          </label>
          <div v-if="snapshot && snapshot.countdownAppearance.skin !== 'classic'" class="toggle-row widget-motion">
            <label for="widget-motion">悬浮窗动效</label>
            <input id="widget-motion" class="switch" type="checkbox"
              :checked="snapshot.countdownAppearance.motion" :disabled="busy"
              @change="changeAppearance({ motion: ($event.target as HTMLInputElement).checked })" />
          </div>
          <div v-if="snapshot && snapshot.countdownAppearance.skin !== 'classic'" class="toggle-row widget-motion">
            <span id="edge-peek-label" title="拖到屏幕左边或右边，移开鼠标后收起">靠边探头</span>
            <input id="edge-peek" class="switch" type="checkbox" role="switch" aria-labelledby="edge-peek-label"
              :checked="snapshot.countdownAppearance.edgePeek" :disabled="busy"
              @change="changeAppearance({ edgePeek: ($event.target as HTMLInputElement).checked })" />
          </div>
          <small v-if="snapshot?.countdownAppearance.edgePeek && snapshot.countdownAppearance.skin !== 'classic'" class="edge-hint">拖到左右边缘后松手，移入展开。</small>
          <CountdownPreview :skin="snapshot?.countdownAppearance.skin ?? 'classic'"
            :busy="busy" :visible="!!snapshot?.countdownVisible" @challenge="startChallenge" />
          <button
            class="secondary full-width"
            :disabled="busy || !snapshot"
            @click="toggleCountdown"
          >{{ snapshot?.countdownVisible ? '隐藏悬浮窗' : '显示悬浮窗' }}</button>
        </section>

        <section class="preview-card">
          <div class="section-heading">
            <h3>预览下班提醒</h3>
            <Icon name="bell" :size="19" />
          </div>
          <p>提醒显示 15 秒后自动收起。</p>
          <button
            class="secondary full-width"
            :disabled="busy || !connected"
            @click="test"
          >
            <Icon name="play" :size="16" /> 测试提醒</button
          ><span v-if="dirty" class="test-note">测试使用已保存的设置</span>
        </section>
      </aside>
    </div>
    <footer class="page-footer">
      <span
        ><Icon name="info" :size="14" />关闭窗口后，提醒仍在托盘中运行。</span
      ><span>下班啦 <span class="footer-dot">·</span> v{{ appVersion }}</span>
    </footer>
    <Transition name="toast"
      ><div v-if="toast" class="toast-message" role="status">
        <Icon name="check" :size="18" />{{ toast }}
      </div></Transition
    >
  </main>
</template>
