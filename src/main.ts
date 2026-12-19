import { createApp } from "vue";
import "./style.css";

async function mountWindow() {
  const countdown = new URLSearchParams(location.search).get("view") === "countdown";
  if (countdown) document.documentElement.classList.add("countdown-mode");
  const component = countdown ? await import("./components/CountdownWindow.vue")
    : await import("./components/SettingsWindow.vue");
  createApp(component.default).mount("#app");
}

void mountWindow();
