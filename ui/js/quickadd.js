import { api } from "./api.js";

const t = document.getElementById("t");

async function save() {
  const text = t.value.trim();
  if (!text) return;
  try {
    await api.quickaddSave(text);
    t.value = "";
  } catch {}
}

t.addEventListener("keydown", (e) => {
  if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); save(); }
  if (e.key === "Escape") { t.value = ""; }
});
