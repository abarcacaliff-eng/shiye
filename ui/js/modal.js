import { state } from "./state.js";
import { api } from "./api.js";
import { $, toast } from "./dom.js";
import { COLORS, esc } from "./format.js";
import { toNote } from "./dto.js";
import { curCat } from "./categories.js";
import { closeZoom } from "./zoom.js";
import { render } from "./render.js";

export function openModal() {
  if (state.zoom) closeZoom();
  state.modalCat = curCat();
  $("modal").classList.add("show");
  $("modalText").value = "";
  renderSwatches();
  renderModalCats();
  setTimeout(() => $("modalText").focus(), 30);
}

function closeModal() { $("modal").classList.remove("show"); }

async function saveModal() {
  const text = $("modalText").value.trim();
  if (!text) { closeModal(); return; }
  try {
    const n = toNote(await api.noteCreate(text, state.modalColor, state.modalCat));
    state.notes.unshift(n);
    state.lastColor = state.modalColor;
    state.tab = "notes";
    if (state.cat !== "all" && state.cat !== (state.modalCat || "none")) state.cat = "all";
    closeModal();
    render();
    toast("已保存为便签");
  } catch {}
}

function renderModalCats() {
  const opts = [{ id: null, name: "未分类" }].concat(state.cats);
  $("modalCats").innerHTML = opts.map((c) => `<button data-mcat="${c.id === null ? "" : c.id}" class="${state.modalCat === c.id ? "on" : ""}">${esc(c.name)}</button>`).join("");
}

function renderSwatches() {
  const box = $("swatches");
  box.innerHTML = "";
  COLORS.forEach((c) => {
    const i = document.createElement("i");
    i.style.background = `var(--${c})`;
    if (c === state.modalColor) i.className = "on";
    i.onclick = () => { state.modalColor = c; renderSwatches(); };
    box.appendChild(i);
  });
}

$("modalCats").onclick = (e) => {
  const b = e.target.closest("button");
  if (!b) return;
  state.modalCat = b.dataset.mcat || null;
  renderModalCats();
};
$("modalCancel").onclick = closeModal;
$("modalSave").onclick = saveModal;
$("modal").onclick = (e) => { if (e.target === $("modal")) closeModal(); };
$("modalText").onkeydown = (e) => {
  if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); saveModal(); }
  if (e.key === "Escape") closeModal();
};
