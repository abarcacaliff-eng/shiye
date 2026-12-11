import { state } from "./state.js";
import { api } from "./api.js";
import { $ } from "./dom.js";

export function setPaused(v) {
  state.paused = v;
  $("win").classList.toggle("paused", v);
  $("status").classList.toggle("paused", v);
  $("statusText").textContent = v ? "已暂停" : "记录中";
}

export async function bootStatus() {
  const { paused } = await api.getStatus();
  setPaused(paused);

  $("status").onclick = () => {
    const next = !state.paused;
    setPaused(next);
    api.setPaused(next).catch(() => {});
  };
  $("win").querySelector(".pause-banner").onclick = () => {
    setPaused(false);
    api.setPaused(false).catch(() => {});
  };

  if (globalThis.__TAURI__) {
    globalThis.__TAURI__.event.listen("paused-changed", (e) => setPaused(e.payload));
  }

  const asked = localStorage.getItem("autostartAsked");
  if (!asked) {
    const box = $("askAuto");
    box.hidden = false;
    box.onclick = (e) => {
      const b = e.target.closest("button");
      if (!b) return;
      localStorage.setItem("autostartAsked", "1");
      box.hidden = true;
      api.autostartSet(b.dataset.a === "yes").catch(() => {});
    };
  }
}
