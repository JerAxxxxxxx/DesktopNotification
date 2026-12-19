<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import Icon from "./AppIcon.vue";
import CommuteScene from "./CommuteScene.vue";
import CountdownFace from "./CountdownFace.vue";
import CountdownPreview from "./CountdownPreview.vue";
import HolidayPanel from "./HolidayPanel.vue";
import PaydayPanel from "./PaydayPanel.vue";
import WorkYearPanel from "./WorkYearPanel.vue";

import { version as appVersion } from "../../package.json";
import { getWorkCountdown, localDateKey } from "../countdown";
import { beijingDate } from "../holidays";
import { useVisibleInterval } from "../useVisibleInterval";
import { defaultSettings } from "../defaults";
import type { CountdownAppearance, Snapshot } from "../types";

import { lunarDate, outfitOn } from "../almanac";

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
const scene = computed(() => workClock.value.state === "counting" && new Date(now.value).getHours() < 12
  ? "morning" : workClock.value.state);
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
const expanded = ref<"calendar" | "payday" | null>(null);
function togglePanel(name: "calendar" | "payday") {
  expanded.value = expanded.value === name ? null : name;
}
const moreOpen = ref(false);
const daysOpen = ref(false);
const previewOpen = ref(false);
const daysSummary = computed(() => {
  const selected = weekdays.filter((_, i) => settings.value.days[i]);
  if (!selected.length) return "请选择日期";
  if (selected.length === 7) return "每天";
  if (selected.join("") === "一二三四五") return "周一至周五";
  return "周" + selected.join("、");
});
const petOptions = [
  { id: "widget-motion", key: "motion", label: "悬浮窗动效", hint: "开启到点彩蛋、桌宠偶尔的小动作和单击互动" },
  { id: "edge-peek", key: "edgePeek", label: "靠边探头", hint: "拖到左右边缘后松手，移入展开" },
  { id: "holiday-outfit", key: "holidayOutfit", label: "节日限定装扮", hint: "节前一周自动换装，节日当天恢复" },
  { id: "pet-speech", key: "speech", label: "桌宠对话气泡", hint: "每半小时显示一句，约 4 秒后消失" },
] as const;
const phaseLabel = computed(
  () =>
    ({
      scheduled: "提醒已安排",
      due: "已到提醒时间",
      paused: "今日下班提醒已暂停",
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
const localToday = computed(() => localDateKey(new Date(now.value)));
const beijingToday = computed(() => beijingDate(now.value));
const lunarToday = computed(() => lunarDate(localToday.value).monthDay);
const skin = computed(() => snapshot.value?.countdownAppearance.skin ?? "classic");
const outfit = computed(() => skin.value !== "classic" && snapshot.value?.countdownAppearance.holidayOutfit
  ? outfitOn(localToday.value) : undefined);
const temporaryToday = computed(() => snapshot.value?.temporaryWorkDate === localToday.value);
const todayHeading = computed(() => (temporaryToday.value ? "临时上班 · " : "今天 ") + (snapshot.value?.settings.startTime ?? defaultSettings.startTime) + " 下班");
const reminderSummary = computed(() => {
  if (!snapshot.value) return "正在读取提醒安排";
  if (snapshot.value.paused) return "今日下班提醒已暂停";
  if (workClock.value.state === "dayOff") return "今天没有下班和久坐提醒";
  if (snapshot.value.nextAt != null) return "下次下班提醒 " + nextLabel.value;
  return phaseLabel.value;
});
const breakStatus = computed(() => {
  const data = snapshot.value;
  if (!data?.settings.sedentaryMinutes || data.settings.sedentaryMinutes !== settings.value.sedentaryMinutes) return null;
  if (workClock.value.state === "dayOff" || workClock.value.state === "overtime") return null;
  if (data.sedentaryIdle) return { label: "离开中 · 返回后重新计时", progress: 0 };
  if (!data.sedentaryAt) return null;
  const seconds = Math.max(0, data.sedentaryAt - Math.floor(now.value / 1000));
  const total = (data.sedentarySnoozed ? 5 : data.settings.sedentaryMinutes) * 60;
  const time = [Math.floor(seconds / 60), seconds % 60].map(n => String(n).padStart(2, "0")).join(":");
  return {
    label: seconds ? (data.sedentarySnoozed ? "已推迟 · " : "") + time + " 后提醒" : "该活动一下了",
    progress: Math.min(100, Math.max(0, 100 * (1 - seconds / total))),
  };
});
const today = computed(() => {
  const date = new Date(localToday.value + "T12:00:00");
  return `${date.getMonth() + 1} 月 ${date.getDate()} 日　星期${weekdays[(date.getDay() + 6) % 7]}`;
});
let toastTimer: ReturnType<typeof setTimeout>;
const unlisteners: UnlistenFn[] = [];

async function refresh() {
  if (!connected || document.hidden) return;
  try {
    const data = await invoke<Snapshot>("get_snapshot");
    if (!snapshot.value) {
      const draft = await invoke<typeof settings.value | null>("get_settings_draft");
      if (!snapshot.value) settings.value = Object.assign(structuredClone(data.settings), draft);
    }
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
function undo() {
  if (!snapshot.value) return;
  settings.value = JSON.parse(JSON.stringify(snapshot.value.settings));
  error.value = "";
  notify("已恢复上次保存的提醒安排");
}
async function save() {
  if (!settings.value.message.trim()) {
    moreOpen.value = true;
    notify("请填写提醒文案");
    return;
  }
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
      { pause: "今日下班提醒已暂停，久坐提醒不受影响", resume: "下班提醒已恢复", work_today: "已开启今天的上班安排，次日自动恢复", cancel_work_today: "已取消临时上班" }[value],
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
    await invoke("set_countdown_visibility", { visible: true, challenge: true });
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

useVisibleInterval(() => { now.value = Date.now(); }, 1000);
if (connected) {
  useVisibleInterval(refresh, 5000);
  watch(settings, () => {
    if (!snapshot.value) return;
    void invoke("set_settings_draft", { draft: dirty.value ? settings.value : null })
      .catch((e) => { error.value = `暂存修改失败：${e}`; });
  }, { deep: true });
}

onMounted(async () => {
  if (connected) {
    unlisteners.push(await listen("state-changed", () => refresh()));
    unlisteners.push(await listen("reminder-shown", () => refresh()));
  }
});
onUnmounted(() => {
  clearTimeout(toastTimer);
  unlisteners.forEach((fn) => fn());
});
</script>

<template>
  <main class="app-shell">
    <header class="page-header">
      <div class="brand">
        <div class="brand-symbol"><Icon name="sunset" :size="23" /></div>
        <h1>下班啦</h1><span>OFFWORK</span>
      </div>
      <div class="header-date">{{ today }} <span>农历{{ lunarToday }}</span></div>
    </header>
    <div v-if="!connected" class="notice">当前为界面预览。请在桌面应用中设置和接收提醒。</div>
    <div v-if="error || readError || snapshot?.warning" class="notice error" role="alert">
      {{ error || readError || snapshot?.warning }}
    </div>

    <section class="hero" :data-phase="workClock.state" aria-label="今日计时">
      <CommuteScene :data-scene="scene" />
      <div class="hero-copy">
        <span class="hero-clock-label">{{ workClockLabel }}</span>
        <h2 class="hero-clock-value" v-if="workClock.state === 'dayOff'">休息中</h2>
        <h2 class="hero-clock-value" v-else>
          <template v-for="(part, index) in workClock.value.split(':')" :key="index"><span v-if="index">:</span>{{ part }}</template>
        </h2>
        <div class="today-actions">
          <span>{{ workClock.state === 'dayOff' ? '今天没有下班和久坐提醒' : todayHeading }}</span>
          <button v-if="workClock.state === 'dayOff' || temporaryToday" :disabled="busy || !snapshot"
            @click="action(temporaryToday ? 'cancel_work_today' : 'work_today')">{{ temporaryToday ? "取消临时上班" : "今天临时上班" }}</button>
          <button v-if="workClock.state !== 'dayOff' && snapshot && snapshot.phase !== 'finished'" :disabled="busy"
            @click="action(snapshot.paused ? 'resume' : 'pause')">
            <Icon :name="snapshot.paused ? 'play' : 'pause'" :size="13" />
            {{ snapshot.paused ? "恢复下班提醒" : "暂停今日下班提醒" }}
          </button>
        </div>
      </div>
    </section>

    <section class="overview" aria-label="日历和年度进度" @keydown.esc="expanded = null">
      <HolidayPanel :today="beijingToday" :expanded="expanded === 'calendar'" @toggle="togglePanel('calendar')" />
      <PaydayPanel :today="beijingToday" :expanded="expanded === 'payday'" @toggle="togglePanel('payday')" />
      <WorkYearPanel :today="localToday" :finished="workClock.state === 'overtime'"
        :settings="snapshot?.settings ?? defaultSettings" :temporary-work-date="snapshot?.temporaryWorkDate" />
    </section>

    <div class="workspace-grid">
      <form class="settings-card" :inert="connected && (!snapshot || busy)" @submit.prevent="save">
        <div class="section-heading">
          <h2><Icon name="bell" :size="17" />提醒安排</h2>
          <button type="button" class="more-toggle link" :aria-expanded="moreOpen" @click="moreOpen = !moreOpen">
            更多设置 <Icon name="chevron" :size="13" />
          </button>
        </div>
        <div class="time-fields">
          <label>下班时间<input v-model="settings.startTime" type="time" required aria-label="下班时间" /></label>
          <label>停止提醒<input v-model="settings.endTime" type="time" required aria-label="停止提醒时间" /></label>
          <label>重复间隔
            <span class="number-field">
              <input id="interval" v-model.number="settings.intervalMinutes" type="number" min="1" max="1440" step="1" required />
              分钟
            </span>
          </label>
        </div>
        <div class="toggle-row sedentary-setting">
          <label for="break-minutes">久坐提醒</label>
          <div v-if="breakStatus" class="break-status">
            <span>{{ breakStatus.label }}</span>
            <span class="break-track"><i :style="{ width: breakStatus.progress + '%' }"></i></span>
          </div>
          <select id="break-minutes" v-model.number="settings.sedentaryMinutes" aria-label="久坐提醒间隔">
            <option :value="0">关闭</option>
            <option v-for="minutes in [30, 45, 60]" :key="minutes" :value="minutes">每 {{ minutes }} 分钟</option>
          </select>
        </div>
        <div class="toggle-row calendar-rule">
          <span id="calendar-rule-title">跟随法定放假与调休</span>
          <input v-model="settings.followHolidayCalendar" type="checkbox" class="switch" role="switch"
            aria-labelledby="calendar-rule-title" />
        </div>
        <div class="toggle-row">
          <span>{{ settings.followHolidayCalendar ? '日历未收录时' : '提醒日期' }}</span>
          <button type="button" class="days-toggle link" :aria-expanded="daysOpen" @click="daysOpen = !daysOpen">
            {{ daysSummary }} <Icon name="chevron" :size="14" />
          </button>
        </div>
        <div v-if="daysOpen" class="day-buttons" role="group" aria-label="选择要提醒的星期">
          <button v-for="(day, index) in weekdays" :key="day" type="button"
            :aria-pressed="settings.days[index]" :aria-label="`星期${day}`"
            @click="settings.days[index] = !settings.days[index]">{{ day }}</button>
        </div>
        <div v-if="moreOpen" class="more-settings">
          <div class="toggle-row">
            <span id="smart-label">智能久坐提醒<small>无键鼠操作满 5 分钟，回来后重新计时</small></span>
            <input id="smart" v-model="settings.smartBreaks" :disabled="!settings.sedentaryMinutes"
              type="checkbox" class="switch" role="switch" aria-labelledby="smart-label" />
          </div>
          <label class="toggle-row sedentary-setting">下班前收尾提醒
            <select id="wrap" v-model.number="settings.wrapMinutes" aria-label="下班前收尾提醒">
              <option :value="0">关闭</option>
              <option v-for="m in [5, 10, 15]" :key="m" :value="m">提前 {{ m }} 分钟</option>
            </select>
          </label>
          <label class="message-label" for="message">提醒文案<span>{{ settings.message.length }} / 200</span></label>
          <textarea id="message" v-model="settings.message" maxlength="200" rows="2" placeholder="写一句想在下班时对自己说的话…" />
          <div class="toggle-row">
            <span id="sound-label">提示音</span>
            <input id="sound" v-model="settings.sound" type="checkbox" class="switch" role="switch" aria-labelledby="sound-label" />
          </div>
          <div class="toggle-row">
            <span id="autostart-label">登录后自动启动</span>
            <input id="autostart" v-model="settings.autostart" type="checkbox" class="switch" role="switch" aria-labelledby="autostart-label" />
          </div>
        </div>
        <div class="form-footer">
          <button type="button" class="secondary" :disabled="busy || !connected" @click="test"
            title="使用已保存的设置测试，提醒显示 15 秒后自动收起"><Icon name="play" :size="14" />测试提醒</button>
          <span v-if="dirty" class="unsaved">未保存 · <button type="button" class="link" title="放弃未保存的提醒安排" @click="undo">撤销修改</button></span>
          <button class="primary" type="submit" :disabled="busy || !snapshot">
            <Icon name="check" :size="15" />{{ busy ? "处理中…" : "保存设置" }}
          </button>
        </div>
      </form>

      <aside class="widget-card">
        <div class="section-heading">
          <h2 id="widget-title"><Icon name="screen" :size="17" />桌面悬浮窗</h2>
          <input id="widget-visible" type="checkbox" class="switch" role="switch" aria-labelledby="widget-title"
            :checked="!!snapshot?.countdownVisible" :disabled="busy || !snapshot" @change="toggleCountdown" />
        </div>
        <div class="skin-panel">
          <div class="live-preview" aria-hidden="true">
            <div class="float-clock" :data-phase="workClock.state">
              <div class="float-grip"><CountdownFace :skin="skin" :clock="workClock" :outfit="outfit" /></div>
            </div>
          </div>
          <div class="widget-skin">
            <select aria-label="皮肤" :value="skin" :disabled="busy || !snapshot"
              @change="changeAppearance({ skin: ($event.target as HTMLSelectElement).value as CountdownAppearance['skin'] })">
              <option value="classic">极简时钟</option>
              <option value="cat">趴趴猫</option>
              <option value="dog">伯恩山小狗</option>
              <option value="chick">鸡哥</option>
              <option value="dragon">星辰白龙</option>
            </select>
            <button type="button" class="preview-toggle link" :aria-expanded="previewOpen" @click="previewOpen = !previewOpen">
              {{ previewOpen ? "收起预览" : "预览皮肤" }}
            </button>
          </div>
        </div>
        <CountdownPreview v-if="previewOpen" :skin="skin" :today="localToday"
          :holiday-outfit="!!snapshot?.countdownAppearance.holidayOutfit"
          :busy="busy" :visible="!!snapshot?.countdownVisible" @challenge="startChallenge" />
        <template v-if="snapshot && skin !== 'classic'">
          <div v-for="option in petOptions" :key="option.id" class="toggle-row widget-motion">
            <span :id="option.id + '-label'" :title="option.hint">{{ option.label }}</span>
            <input :id="option.id" class="switch" type="checkbox" role="switch" :aria-labelledby="option.id + '-label'"
              :checked="snapshot.countdownAppearance[option.key]" :disabled="busy"
              @change="changeAppearance({ [option.key]: ($event.target as HTMLInputElement).checked })" />
          </div>
        </template>
        <div v-else class="clock-help">
          <p>拖动计时条调整位置，双击打开主界面。</p>
          <p>切换到桌宠皮肤，可设置动效、靠边探头、节日装扮和对话气泡。</p>
        </div>
      </aside>
    </div>
    <footer class="page-footer">
      <span :class="{ muted: snapshot?.paused || workClock.state === 'dayOff' }">
        {{ reminderSummary }} · 关闭窗口后仍在托盘运行
      </span>
      <span>OFFWORK　v{{ appVersion }}</span>
    </footer>
    <Transition name="toast">
      <div v-if="toast" class="toast-message" role="status"><Icon name="check" :size="18" />{{ toast }}</div>
    </Transition>
  </main>
</template>
