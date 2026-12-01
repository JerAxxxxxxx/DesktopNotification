<script setup lang="ts">
import { computed, ref } from "vue";
import { getHolidayCountdowns, getRestCountdown, holidayYear, firstDate, lastDate, beijingDate, monthCells } from "../holidays";
import { lunarDate, dailyAlmanac } from "../almanac";
import Icon from "./AppIcon.vue";

const props = defineProps<{ now: number }>();
const expanded = ref(false);
const tab = ref<"month" | "list">("month");
const today = computed(() => beijingDate(props.now));
const picked = ref<string | null>(null);
const selected = computed(() => picked.value ?? (today.value < firstDate ? firstDate : today.value > lastDate ? lastDate : today.value));
const month = computed(() => selected.value.slice(0, 7));
const year = computed(() => Number(month.value.slice(0, 4)));
const cells = computed(() => monthCells(month.value).map(cell => ({ ...cell, lunar: lunarDate(cell.date) })));
const almanac = computed(() => dailyAlmanac(selected.value));
const active = computed(() => cells.value.find(cell => cell.date === selected.value)!);
const selectedRest = computed(() => getRestCountdown(Date.parse(selected.value)));
const labels = { work: "工作日", weekend: "普通双休", holiday: "节假日放假", makeup: "调休补班", unknown: "未收录" };
const holidays = computed(() => getHolidayCountdowns(props.now));

function changeMonth(delta: number) {
  const first = new Date(month.value + "-01T00:00:00Z");
  first.setUTCMonth(first.getUTCMonth() + delta);
  picked.value = first.toISOString().slice(0, 10);
}

const rest = computed(() => getRestCountdown(props.now));
const weekday = new Intl.DateTimeFormat("zh-CN", { weekday: "short", timeZone: "UTC" });

function shortDate(date: string) {
  return `${Number(date.slice(5, 7))} 月 ${Number(date.slice(8))} 日`;
}

function dateRange(start: string, end: string) {
  return start === end ? shortDate(start) : `${shortDate(start)}–${shortDate(end)}`;
}
</script>

<template>
  <details class="holiday-panel" @toggle.self="expanded = ($event.currentTarget as HTMLDetailsElement).open">
    <summary class="holiday-summary">
      <span class="holiday-icon"><Icon name="calendar" :size="20" /></span>
      <span class="holiday-intro">
        <strong>休息日倒计时</strong>
        <span v-if="rest">{{ shortDate(rest.date) }} · {{ weekday.format(Date.parse(rest.date)) }}</span>
        <span v-else>已收录至 {{ holidayYear }} 年底</span>
      </span>
      <span v-if="rest" class="holiday-featured">
        <span>{{ rest.name }}</span>
        <strong>{{ rest.daysUntil === 0 ? "今天休息" : `还有 ${rest.daysUntil} 天` }}</strong>
      </span>
      <span v-else class="holiday-featured">暂无后续安排</span>
      <Icon class="holiday-chevron" name="chevron" :size="16" />
    </summary>
    <nav class="calendar-tabs" aria-label="日历视图">
      <button :aria-pressed="tab === 'month'" @click="tab = 'month'">月历</button>
      <button :aria-pressed="tab === 'list'" @click="tab = 'list'">假期列表</button>
    </nav>
    <template v-if="expanded && tab === 'month'">
      <div class="calendar-layout">
        <div>
          <div class="month-controls">
            <h3>{{ year }} 年 {{ Number(month.slice(5)) }} 月</h3>
            <button :disabled="today < firstDate || today > lastDate" @click="picked = null">今天</button>
            <button aria-label="上个月" :disabled="month === firstDate.slice(0, 7)" @click="changeMonth(-1)">‹</button>
            <button aria-label="下个月" :disabled="month === lastDate.slice(0, 7)" @click="changeMonth(1)">›</button>
          </div>
          <div class="month-grid">
            <span v-for="day in '一二三四五六日'" :key="day" class="weekday">{{ day }}</span>
            <button v-for="cell in cells" :key="cell.date" :data-kind="cell.kind"
              :class="{ adjacent: !cell.date.startsWith(month) }" :aria-pressed="cell.date === selected"
              :aria-current="cell.date === today ? 'date' : undefined" :disabled="cell.kind === 'unknown'"
              :title="[...cell.lunar.festivals, cell.lunar.solarTerm].filter(Boolean).join(' · ') || undefined"
              :aria-label="[cell.date, labels[cell.kind], cell.name, '农历' + cell.lunar.full, cell.lunar.solarTerm, ...cell.lunar.festivals].filter(Boolean).join(' ')" @click="picked = cell.date">
              <span class="solar-number">{{ Number(cell.date.slice(8)) }}</span>
              <span class="lunar-day" :class="{ 'solar-term': cell.lunar.solarTerm || cell.lunar.festivals.length }">{{ cell.lunar.solarTerm || cell.lunar.festivals[0]?.split('（')[0] || cell.lunar.label }}</span>
              <small v-if="cell.date.startsWith(month) && (cell.kind === 'holiday' || cell.kind === 'makeup')">{{ cell.kind === 'holiday' ? '休' : '班' }}</small>
            </button>
          </div>
        </div>
        <aside class="calendar-detail" aria-live="polite">
          <span>选中日期</span>
          <p class="selected-day"><b>{{ selected.slice(8) }}</b> {{ Number(month.slice(5)) }} 月 · {{ weekday.format(Date.parse(selected)) }}</p>
          <p class="lunar-full">农历 {{ active.lunar.full }}</p>
          <p v-if="active.lunar.solarTerm" class="term-detail">节气 · {{ active.lunar.solarTerm }}</p>
          <p v-if="active.lunar.festivals.length" class="term-detail">节日 · {{ active.lunar.festivals.join("、") }}</p>
          <strong class="kind-label" :data-kind="active.kind">{{ labels[active.kind] }}</strong>
          <p v-if="active.kind === 'makeup'">{{ active.name }}调休补班</p>
          <p v-if="active.kind === 'holiday'">{{ active.name }}</p>
          <div class="next-rest"><span>{{ selectedRest?.daysUntil === 0 ? '当日安排' : '下一次休息' }}</span>
            <b v-if="selectedRest?.daysUntil === 0">当天休息</b>
            <b v-else-if="selectedRest">{{ shortDate(selectedRest.date) }} · {{ weekday.format(Date.parse(selectedRest.date)) }}</b>
            <b v-else>暂无后续安排</b>
          </div>
          <details class="almanac">
            <summary>传统黄历 · 宜忌</summary>
            <dl>
              <dt>宜</dt><dd>{{ almanac.yi.join("、") }}</dd>
              <dt>忌</dt><dd>{{ almanac.ji.join("、") }}</dd>
            </dl>
          </details>
        </aside>
      </div>
      <div class="calendar-legend"><span v-for="kind in (['work', 'weekend', 'holiday', 'makeup'] as const)" :key="kind"><i :data-kind="kind"></i>{{ labels[kind] }}</span></div>
    </template>
    <template v-else-if="expanded">
      <ul v-if="holidays.length" class="holiday-list">
        <li v-for="holiday in holidays" :key="holiday.start">
          <span class="holiday-name">{{ holiday.name }}</span>
          <span class="holiday-dates">{{ holiday.start.slice(0, 4) }} 年 {{ dateRange(holiday.start, holiday.end) }} · {{ holiday.duration }} 天</span>
          <span class="holiday-status">{{ holiday.status === "ongoing" ? "放假中" : `还有 ${holiday.daysUntil} 天` }}</span>
        </li>
      </ul>
      <p v-else class="holiday-note">已收录至 {{ holidayYear }} 年，暂无后续假期安排。</p>
    </template>
  </details>
</template>

<style scoped>
.holiday-panel {
  margin-bottom: 12px;
  border: 1px solid #e7dfee;
  border-radius: 15px;
  background: #fff;
  box-shadow: 0 4px 16px #3e235708;
}
.holiday-summary {
  display: flex;
  align-items: center;
  gap: 11px;
  min-height: 49px;
  padding: 6px 12px;
  cursor: pointer;
  list-style: none;
  border-radius: 14px;
}
.holiday-summary::-webkit-details-marker { display: none; }
.holiday-summary:hover { background: #fbf8fd; }
.holiday-summary:focus-visible { outline: 3px solid #a888de; outline-offset: 2px; }
.holiday-icon {
  display: grid;
  place-items: center;
  width: 31px;
  height: 31px;
  flex: 0 0 auto;
  color: #65479c;
  background: #f1e9f9;
  border-radius: 10px;
}
.holiday-intro { display: grid; }
.holiday-intro > span,
.holiday-dates,
.holiday-note { font-size: 12px; color: #6e637d; }
.holiday-featured {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 10px;
  white-space: nowrap;
  color: #503b73;
}
.holiday-featured strong {
  padding: 3px 9px;
  border-radius: 8px;
  background: #f1e9f9;
  font-variant-numeric: tabular-nums;
}
.holiday-chevron { flex: 0 0 auto; color: #765aa8; }
.holiday-panel[open] .holiday-chevron { transform: rotate(180deg); }
.holiday-list { margin: 0 15px; padding: 0; list-style: none; }
.holiday-list li {
  display: grid;
  grid-template-columns: 4.5em minmax(0, 1fr) auto;
  align-items: center;
  gap: 8px;
  border-top: 1px solid #eee7f4;
  min-height: 37px;
}
.holiday-name { font-size: 13px; }
.holiday-status { font-size: 12px; color: #65479c; font-variant-numeric: tabular-nums; }
.holiday-note { margin: 8px 15px 12px; }
.calendar-tabs { display: flex; gap: 20px; padding: 0 18px; border-block: 1px solid #eeeaf2; }
.calendar-tabs button { border-radius: 0; padding: 10px 1px; background: transparent; color: #73697e; border-bottom: 2px solid transparent; }
.calendar-tabs [aria-pressed="true"] { color: #614479; font-weight: 650; border-color: #795792; }
.calendar-layout { display: grid; grid-template-columns: minmax(0, 2.1fr) minmax(150px, 1fr); gap: 22px; padding: 17px; }
.month-controls { display: flex; align-items: center; gap: 4px; margin-bottom: 8px; }
.month-controls h3 { margin: 0 auto 0 0; font-size: 19px; }
.month-controls button { padding: 2px 8px; min-height: 27px; border: 1px solid #dfdbe4; border-radius: 5px; background: white; color: #655a70; }
.month-grid { display: grid; grid-template-columns: repeat(7,minmax(0,1fr)); gap: 4px; text-align: center; }
.weekday { padding: 4px; color: #79717e; font-size: 12px; }
.calendar-layout [data-kind], .calendar-legend [data-kind] { background: var(--day-bg, white); color: var(--day-ink, #453f4c); }
[data-kind="holiday"] { --day-bg: #f2eafa; --day-ink: #694587; }
[data-kind="weekend"] { --day-bg: #eff6f2; --day-ink: #46745f; }
[data-kind="makeup"] { --day-bg: #fff3e7; --day-ink: #925929; }
.month-grid button { position: relative; height: 43px; flex-direction: column; line-height: 1.1; border-radius: 6px; gap: 2px; padding: 0; font-variant-numeric: tabular-nums; }
.month-grid small { position: absolute; top: 4px; right: 3px; font-size: 10px; }
.lunar-day { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 11px; opacity: .85; }
.solar-term { opacity: 1; font-weight: 650; }
.month-grid button:not(.adjacent) .solar-term, .term-detail { color: #32685b; }
.term-detail { margin: 0 0 10px; font-size: 13px; font-weight: 600; }
.solar-number { font-size: 15px; font-weight: 550; }
.month-grid .adjacent { color: #a49eaa; background: white; }
.month-grid [aria-pressed="true"] { box-shadow: inset 0 0 0 2px currentColor; }
.month-grid [aria-current="date"]::after { content: ""; position: absolute; top: 5px; left: 4px; width: 4px; height: 4px; border-radius: 50%; background: currentColor; }
.month-grid button:hover:not(:disabled) { outline: 1px solid #a394ae; outline-offset: -1px; }
.calendar-detail { padding: 14px; border: 1px solid #eae5ed; border-radius: 10px; background: #f9f7fa; }
.calendar-detail span, .calendar-legend { font-size: 12px; color: #746c7c; }
.selected-day { display: flex; align-items: baseline; gap: 8px; margin: 5px 0 9px; color: #65596d; }
.selected-day b { font: 48px/1.25 "Segoe UI", sans-serif; color: #44364e; }
.kind-label { display: inline-block; padding: 3px 7px; border-radius: 5px; font-size: 12px; }
.lunar-full { font-size: 13px; color: #63536e; margin-bottom: 10px; }
.almanac { border-top: 1px solid #e3dde7; margin-top: 14px; padding-top: 10px; }
.almanac summary { cursor: pointer; color: #65516e; font-size: 13px; }
.almanac dl { display: grid; grid-template-columns: 1.4em 1fr; gap: 6px; margin: 8px 0 0; font-size: 12px; }
.almanac dt { font-weight: 650; color: #49795e; }
.almanac dt:nth-of-type(2) { color: #9a5842; }
.almanac dd { margin: 0; }
.kind-label + p { margin-top: 8px; }
.next-rest { display: grid; gap: 6px; border-top: 1px solid #e3dde7; margin-top: 14px; padding-top: 12px; }
.next-rest b { color: #405e51; }
.calendar-legend { margin: 0 17px; padding: 11px 0; display: flex; flex-wrap: wrap; gap: 17px; border-top: 1px solid #eeeaf2; }
.calendar-legend span { display: inline-flex; align-items: center; gap: 5px; }
.calendar-legend i { width: 11px; height: 11px; border-radius: 3px; border: 1px solid #0002; }
@media (max-width: 530px) { .calendar-layout { grid-template-columns: 1fr; } }
</style>
