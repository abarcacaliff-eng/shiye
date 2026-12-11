import { state } from "./state.js";
import { $ } from "./dom.js";

function setTheme(t) {
  state.theme = t;
  if (t === "dark") document.documentElement.dataset.theme = "dark";
  else delete document.documentElement.dataset.theme;
  document.querySelectorAll("#theme button").forEach((b) => b.classList.toggle("on", b.dataset.t === t));
}

export function bootTheme() {
  setTheme(localStorage.getItem("theme") === "dark" ? "dark" : "light");
  $("theme").onclick = (e) => {
    const b = e.target.closest("button");
    if (!b) return;
    setTheme(b.dataset.t);
    localStorage.setItem("theme", b.dataset.t);
  };
}
