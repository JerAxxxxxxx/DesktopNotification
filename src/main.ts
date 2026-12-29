import { createApp } from "vue";
import "./style.css";

async function mountWindow() {
  if (new URLSearchParams(location.search).get("view") === "migrate") {
    const { invoke } = await import("@tauri-apps/api/core");
    const saved = (key: string) => {
      try { return localStorage.getItem(key); }
      catch { return ""; }
    };
    await invoke("import_preferences", {
      legacy: { payday: saved("offwork-payday"), record: saved("chick-free-throws") },
    });
    return;
  }
  const countdown = new URLSearchParams(location.search).get("view") === "countdown";
  if (countdown) document.documentElement.classList.add("countdown-mode");
  const component = countdown ? await import("./components/CountdownWindow.vue")
    : await import("./components/SettingsWindow.vue");
  createApp(component.default).mount("#app");
}

void mountWindow();
