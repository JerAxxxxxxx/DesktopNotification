<script setup lang="ts">
import city from "../assets/sunset.svg";
</script>

<template>
  <svg class="commute" aria-hidden="true" viewBox="0 0 780 140" preserveAspectRatio="none" xmlns="http://www.w3.org/2000/svg">
  <defs>
    <linearGradient id="sky" x2="0" y2="1">
      <stop stop-color="var(--sky-top)"/>
      <stop offset=".36" stop-color="var(--sky-mid)"/>
      <stop offset=".58" stop-color="var(--sky-low)"/>
      <stop offset=".79" stop-color="var(--horizon)"/>
    </linearGradient>
    <linearGradient id="shade"><stop stop-color="#272445"/><stop offset=".31" stop-color="#393365"/><stop offset=".55" stop-color="#494282" stop-opacity=".57"/><stop offset=".77" stop-color="#60548d" stop-opacity="0"/></linearGradient>
    <radialGradient id="halo"><stop stop-color="#ffec98" stop-opacity="1"/><stop offset="1" stop-color="#ff996a" stop-opacity="0"/></radialGradient>
    <linearGradient id="train"><stop stop-color="#f7998b"/><stop offset="1" stop-color="#ffe1a5"/></linearGradient>
  </defs>
  <path fill="url(#sky)" d="M0 0H780V140H0Z"/>
  <g class="sun">
    <ellipse fill="url(#halo)" cx="596" cy="66" rx="150" ry="100"/>
    <circle cx="596" cy="66" r="26" fill="#fff3c7"/>
  </g>
  <g class="stars" fill="#ffeed9" opacity=".77">
    <circle cx="310.24" cy="34.15" r="0.78"/>
    <circle cx="645.6" cy="29.21" r="0.82"/>
    <circle cx="379.92" cy="20.33" r="0.69"/>
    <circle cx="597.24" cy="29.17" r="0.93"/>
    <circle cx="620.35" cy="13.29" r="0.74"/>
    <circle cx="535.36" cy="40.61" r="0.69"/>
    <circle cx="626.87" cy="20.09" r="1.08"/>
    <circle cx="316.33" cy="19.38" r="0.54"/>
    <circle cx="628.86" cy="12.78" r="0.39"/>
    <circle cx="683.78" cy="36.62" r="1.08"/>
    <circle cx="766.09" cy="2.83" r="0.75"/>
    <circle cx="392.86" cy="13.33" r="1.09"/>
    <circle cx="487.92" cy="28.54" r="0.59"/>
    <circle cx="529.74" cy="23.17" r="0.96"/>
    <circle cx="502.39" cy="19.94" r="0.8"/>
    <circle cx="710.18" cy="13.42" r="0.48"/>
    <circle cx="434.92" cy="10.06" r="0.55"/>
    <circle cx="313.69" cy="39.1" r="0.61"/>
    <circle cx="342.55" cy="6.55" r="0.76"/>
    <circle cx="375.77" cy="38.51" r="0.3"/>
    <circle cx="591.41" cy="33.73" r="0.75"/>
    <circle cx="482.6" cy="4.41" r="0.33"/>
    <circle cx="692.57" cy="3.32" r="0.68"/>
    <circle cx="742.95" cy="22.99" r="0.88"/>
    <circle cx="569.66" cy="9.48" r="0.67"/>
    <circle cx="364.22" cy="1.92" r="0.55"/>
    <circle cx="319.87" cy="25.36" r="0.64"/>
    <circle cx="493.76" cy="2.65" r="0.36"/>
    <circle cx="389.38" cy="7.54" r="0.53"/>
    <circle cx="587.2" cy="40.47" r="0.7"/>
    <circle cx="597.07" cy="21.99" r="0.69"/>
    <circle cx="489.1" cy="25.39" r="0.83"/>
    <circle cx="590.33" cy="16.01" r="0.29"/>
    <circle cx="692.46" cy="41.97" r="0.55"/>
    <circle cx="421.89" cy="39.81" r="0.5"/>
  </g>
  <image :href="city" width="780" height="140" />
  <g class="train">
    <g v-for="car in 3" :key="car" :transform="'translate(' + (352 + car * 82) + ' 90)'">
      <rect width="81" height="15" :rx="car === 3 ? 5 : 2" fill="#453b5c"/>
      <rect x="4" y="2" width="73" height="1" fill="#d9adc4"/>
      <path fill="#493f5e" d="M16 0v-2h12v2m22 0v-2h12v2"/>
      <path stroke="#ff997b" d="M1 11h79"/>
      <rect v-for="n in 10" :key="n" :x="4 + (n-1) * 7.4" y="4" :width="n % 4 === 1 ? 4 : 6"
      height="5" rx=".5" fill="url(#train)"/>
    </g>
    <path d="M674 101h6" stroke="#fff7c6" stroke-width="2"/>
  </g>
  <path fill="url(#shade)" d="M0 0H780V140H0Z"/>
</svg>
</template>

<style scoped>
.commute {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  --sky-top: #7368b0;
  --sky-mid: #c090c1;
  --sky-low: #ffa190;
  --horizon: #ffce95;
}
[data-scene="morning"], [data-scene="dayOff"] {
  --sky-top: #6b8ec7;
  --sky-mid: #9bc5e7;
  --sky-low: #ffe2bb;
  --horizon: #ffd9c9;
}
[data-scene="morning"] .sun, [data-scene="dayOff"] .sun { transform: translate(-38px, -25px); }
[data-scene="morning"] .stars, [data-scene="dayOff"] .stars { display: none; }
[data-scene="soon"] {
  --sky-mid: #dd8ba0;
  --sky-low: #ff9766;
}
[data-scene="overtime"] {
  --sky-top: #222454;
  --sky-mid: #464a84;
  --sky-low: #676299;
  --horizon: #9782b1;
}
[data-scene="overtime"] .sun { transform: translate(231px, -8px) scale(.62); }
[data-scene="overtime"] ellipse { display: none; }
[data-scene="overtime"] .stars { opacity: 1; }
@media (prefers-reduced-motion: no-preference) {
  [data-scene="soon"] .train { animation: arrive 4s ease-out; }
}
@keyframes arrive {
  from { transform: translateX(-360px); }
  to { transform: translateX(0); }
}
</style>
