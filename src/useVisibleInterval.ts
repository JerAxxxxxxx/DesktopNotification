import { onMounted, onUnmounted } from "vue";

// Refresh immediately on return, including after a sleep or date change.
export function useVisibleInterval(update: () => void, delay: number) {
  let timer: ReturnType<typeof setInterval> | undefined;
  function sync() {
    clearInterval(timer);
    if (document.hidden) return;
    update();
    timer = setInterval(update, delay);
  }
  onMounted(() => {
    document.addEventListener("visibilitychange", sync);
    sync();
  });
  onUnmounted(() => {
    document.removeEventListener("visibilitychange", sync);
    clearInterval(timer);
  });
}
