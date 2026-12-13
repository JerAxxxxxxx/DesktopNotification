<script setup lang="ts">
import { computed } from "vue";
import { workYear, type Schedule } from "../countdown";
import Icon from "./AppIcon.vue";

const props = defineProps<{
  today: string;
  finished: boolean;
  settings: Schedule;
  temporaryWorkDate?: string | null;
}>();
// Each snapshot supplies a new settings object even when the weekly schedule is unchanged.
const schedule = computed<Schedule>((previous) => {
  const { days, followHolidayCalendar } = props.settings;
  if (previous && previous.followHolidayCalendar === followHolidayCalendar &&
      previous.days.length === days.length && days.every((day, i) => day === previous.days[i])) {
    return previous;
  }
  return { days: [...days], followHolidayCalendar };
});
const stats = computed(() => workYear(schedule.value, props.today, props.finished, props.temporaryWorkDate));
const percent = computed(() => stats.value.total ? stats.value.completed / stats.value.total * 100 : 0);
const rule = computed(() => {
  if (stats.value.estimated) return "法定日历未覆盖全年，未收录日期按已选星期估算";
  return schedule.value.followHolidayCalendar ? "按法定放假与调休计算" : "按已保存的星期安排计算";
});
</script>

<template>
  <section class="work-year" aria-label="本年度打工进度" :title="rule + '，当天到下班时间才计入已完成'">
    <div class="work-count">
      <Icon name="flag" :size="17" />
      <strong>{{ today.slice(0, 4) }} 年打工进度</strong>
      <b>{{ percent.toFixed(1) }}%</b>
    </div>
    <div class="track" role="progressbar" aria-label="年度工作日完成比例"
      :aria-valuenow="Number(percent.toFixed(1))">
      <div :style="{ width: percent + '%' }" />
    </div>
    <div class="work-stats">
      <span>{{ stats.estimated ? '预计' : '已完成' }} {{ stats.completed }} / {{ stats.total }} 个工作日</span>
      <span>还剩 <b>{{ stats.remaining }}</b> 天</span>
    </div>
  </section>
</template>

<style scoped>
.work-year { padding-inline: var(--inset); grid-column: 3; font-variant-numeric: tabular-nums; }
.work-count, .work-stats { display: flex; align-items: center; }
.work-count { gap: 7px; font-size: 14px; }
.work-count svg, .work-year b { color: var(--accent); }
.work-count b { margin-left: auto; font-size: 16px; }
.track {
  margin: 9px 0 7px;
  border-radius: 6px;
  background: #e7e5f2;
  height: 7px;
  mask: repeating-linear-gradient(to right, #000 0 calc(100% / 12 - 2px), transparent calc(100% / 12 - 2px) calc(100% / 12));
}
.track div { height: 100%; background: linear-gradient(90deg, #9586dc, #7360c5); }
.work-stats { justify-content: space-between; color: #686577; font-size: 11.5px; }
</style>
