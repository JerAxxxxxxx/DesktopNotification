<script setup lang="ts">
import { computed, ref } from "vue";
import { beijingDate, nextPayday, type PaydayRule } from "../holidays";
import Icon from "./AppIcon.vue";

const props = defineProps<{ now: number }>();
const key = "offwork-payday";
const day = ref(0);
const rule = ref<PaydayRule>("fixed");
const error = ref("");
try {
  const saved = JSON.parse(localStorage.getItem(key) ?? "null");
  if (Number.isInteger(saved?.day) && saved.day >= 0 && saved.day <= 31) day.value = saved.day;
  if (["fixed", "earlier", "later"].includes(saved?.rule)) rule.value = saved.rule;
} catch { error.value = "读取发薪设置失败"; }

const today = computed(() => beijingDate(props.now));
const payday = computed(() => nextPayday(today.value, day.value, rule.value));
const format = new Intl.DateTimeFormat("zh-CN", { month: "long", day: "numeric", weekday: "short", timeZone: "UTC" });
function save() {
  try {
    localStorage.setItem(key, JSON.stringify({ day: day.value, rule: rule.value }));
    error.value = "";
  } catch { error.value = "本次设置生效，保存失败"; }
}
</script>

<template>
  <details class="payday">
    <summary>
      <Icon name="wallet" :size="17" />
      <strong>发薪日</strong>
      <span v-if="payday" class="date">{{ format.format(new Date(payday.date)) }}{{ payday.estimated ? ' · 预计' : '' }}</span>
      <b>{{ payday ? (payday.daysUntil === 0 ? '今天发薪' : '还有 ' + payday.daysUntil + ' 天') : '设置日期' }}</b>
      <Icon name="chevron" :size="13" />
    </summary>
    <div class="fields">
      <label>每月发薪日
        <select v-model.number="day" @change="save">
          <option :value="0">未设置</option>
          <option v-for="n in 31" :key="n" :value="n">{{ n }} 日</option>
        </select>
      </label>
      <label>遇休息日
        <select v-model="rule" :disabled="!day" @change="save">
          <option value="fixed">按原日期</option><option value="earlier">提前到工作日</option><option value="later">顺延到工作日</option>
        </select>
      </label>
    </div>
    <small v-if="day >= 29">当月没有这个日期时，按月末计算。</small>
    <small v-if="rule !== 'fixed'">按法定放假与调休计算，未收录年份按周一至周五估算。</small>
    <small v-if="error" role="alert">{{ error }}</small>
  </details>
</template>

<style scoped>
.payday { margin: 0 0 12px; padding: 0 14px; background: #f7faf8; border: 1px solid #d9e6df; border-radius: 12px; color: #315a4d; }
summary { cursor: pointer; display: flex; align-items: center; gap: 8px; padding: 9px 0; font-size: 13px; }
summary b { margin-left: auto; font-size: 12px; }
.date, small { color: #576b62; font-size: 12px; }
.fields { display: flex; flex-wrap: wrap; gap: 8px 18px; padding: 3px 0 10px; }
.fields label { display: flex; align-items: center; gap: 7px; font-size: 12px; }
select { width: auto; }
small { display: block; padding-bottom: 7px; }
</style>
