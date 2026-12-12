<script setup lang="ts">
import { computed, ref } from "vue";
import { beijingDate, nextPayday, type PaydayRule } from "../holidays";
import Icon from "./AppIcon.vue";

const props = defineProps<{ now: number; expanded: boolean }>();
defineEmits<{ toggle: [] }>();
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
  <button type="button" class="overview-button payday-summary" :aria-expanded="expanded"
    title="发薪日设置" @click="$emit('toggle')">
    <span class="overview-icon"><Icon name="wallet" /></span>
    <span v-if="payday">
      <strong>{{ payday.daysUntil === 0 ? '今天发薪' : payday.daysUntil + ' 天后发薪' }}</strong>
      <small>{{ payday.estimated ? '预计 ' : '' }}{{ format.format(new Date(payday.date)) }}</small>
    </span>
    <span v-else><strong>发薪日</strong><small>设置日期</small></span>
    <Icon name="chevron" :size="14" />
  </button>
  <div v-if="expanded" class="overview-detail payday">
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
  </div>
</template>

<style scoped>
.payday { padding: 12px 20px 0; }
.payday-summary .overview-icon { background: #e2f5ef; color: #29836c; }
.fields { display: flex; flex-wrap: wrap; gap: 8px 18px; padding: 3px 0 10px; }
.fields label { display: flex; align-items: center; gap: 7px; font-size: 12px; }
select { padding: 4px 8px; border: 1px solid #ddd9eb; border-radius: 6px; background: #fff; }
small { display: block; padding-bottom: 7px; }
</style>
