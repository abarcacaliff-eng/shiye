import { state } from "./state.js";
import { api } from "./api.js";
import { $, toast } from "./dom.js";
import { esc, firstLine, restText, dueClass, dueLabel, noteTime } from "./format.js";
import { toTask } from "./dto.js";
import { render } from "./render.js";
import { renderWall, toggleTask } from "./wall.js";

let zoomOpenedAt = 0;
export function openZoom(id) { state.zoom = id; state.zoomEdit = false; zoomOpenedAt = Date.now(); renderZoom(); }

function saveZoomEdit() {
  const ta = $("zoomSheet").querySelector("textarea");
  const n = state.notes.find((x) => x.id === state.zoom);
  if (ta && n) {
    const v = ta.value.trim();
    if (v && v !== n.text) {
      n.text = v;
      n.updated = Date.now();
      api.noteUpdateText(n.id, v).catch(() => {});
    }
  }
}

export function closeZoom() {
  if (state.zoomEdit) saveZoomEdit();
  state.zoom = null;
  state.zoomEdit = false;
  render();
}

function zoomTasksHtml(n) {
  const ts = n.tasks || [];
  const rows = ts.map((t) => {
    const head = `<i class="ck"></i>`;
    if (state.zoomEdit) {
      return `<div class="ztask${t.done ? " done" : ""}" data-tid="${t.id}">${head}<input class="tin" value="${esc(t.text)}"><span class="tm">${t.created}</span><input type="date" class="due-in" value="${t.due || ""}"><button class="x" title="删掉这条任务">×</button></div>`;
    }
    return `<div class="ztask${t.done ? " done" : ""}" data-tid="${t.id}">${head}<span class="tt">${esc(t.text)}</span><span class="tm">${t.created}</span>${t.due ? `<span class="due ${dueClass(t)}">${dueLabel(t)}</span>` : ""}</div>`;
  }).join("");
  const add = state.zoomEdit
    ? `<div class="ztask add"><i class="ck"></i><input class="tin" id="newTask" placeholder="＋ 添加任务，回车确认"></div>`
    : "";
  return `<div class="ztasks">${rows}${add}</div>`;
}

export function renderZoom(focus) {
  const layer = $("zoom"), sheet = $("zoomSheet");
  if (state.zoomEdit) saveZoomEdit();
  const n = state.notes.find((x) => x.id === state.zoom);
  if (!n) { layer.classList.remove("show"); sheet.innerHTML = ""; sheet.classList.remove("tear"); return; }
  sheet.classList.remove("tear");
  sheet.style.setProperty("--c", `var(--${n.color})`);
  const rest = restText(n.text);
  sheet.innerHTML = `
    ${n.pinned ? '<span class="pin-dot"></span>' : ""}
    ${state.zoomEdit
      ? `<textarea spellcheck="false" placeholder="写点什么…"></textarea>`
      : `<div class="zttl">${esc(firstLine(n.text))}</div><div class="ztxt">${rest ? esc(rest) : ""}</div>`}
    ${zoomTasksHtml(n)}
    <div class="zfoot">
      <span>${noteTime(n, state.sort)}</span>
      <div class="zacts">
        <button data-z="edit">${state.zoomEdit ? "完成" : "编辑"}</button>
        <button data-z="pin">${n.pinned ? "取消固定" : "固定"}</button>
        <button data-z="copy">复制</button>
        <button data-z="del" class="del">删除</button>
        <button data-z="close">关闭</button>
      </div>
    </div>`;
  layer.classList.add("show");
  if (state.zoomEdit) {
    const ta = sheet.querySelector("textarea");
    if (ta) ta.value = n.text;
    if (focus === "body" && ta) setTimeout(() => { ta.focus(); ta.setSelectionRange(ta.value.length, ta.value.length); }, 20);
    if (focus === "newTask") { const inp = sheet.querySelector("#newTask"); if (inp) setTimeout(() => inp.focus(), 20); }
  }
}

$("zoom").addEventListener("click", (e) => {
  if (Date.now() - zoomOpenedAt < 300) return;
  if (e.target === $("zoom")) { closeZoom(); return; }
  const n = state.notes.find((x) => x.id === state.zoom);
  if (!n) return;

  const row = e.target.closest(".ztask");
  if (row) {
    const t = (n.tasks || []).find((x) => x.id === row.dataset.tid);
    if (t && e.target.closest(".ck")) { toggleTask(n, t); }
    else if (t && e.target.closest(".x")) {
      n.tasks = n.tasks.filter((x) => x.id !== t.id);
      n.updated = Date.now();
      api.taskDelete(t.id).catch(() => {});
      renderZoom();
      renderWall();
    }
    return;
  }

  const btn = e.target.closest("[data-z]");
  if (!btn) return;
  const z = btn.dataset.z;
  if (z === "close") closeZoom();
  if (z === "edit") {
    if (state.zoomEdit) { saveZoomEdit(); renderWall(); }
    state.zoomEdit = !state.zoomEdit;
    renderZoom(state.zoomEdit ? "body" : null);
  }
  if (z === "pin") {
    n.pinned = !n.pinned;
    renderZoom();
    renderWall();
    api.noteSetPinned(n.id, n.pinned).catch(() => {});
  }
  if (z === "copy") { api.clipboardWrite(n.text).catch(() => {}); toast("已复制到剪贴板"); }
  if (z === "del") {
    $("zoomSheet").classList.add("tear");
    setTimeout(() => {
      state.notes.splice(state.notes.indexOf(n), 1);
      state.zoom = null;
      state.zoomEdit = false;
      render();
      api.noteDelete(n.id).catch(() => {});
    }, 340);
  }
});

$("zoom").addEventListener("keydown", (e) => {
  if (e.target.id === "newTask") {
    if (e.key !== "Enter") return;
    const v = e.target.value.trim();
    const n = state.notes.find((x) => x.id === state.zoom);
    if (!v || !n) return;
    api.taskCreate(n.id, v).then((dto) => {
      n.tasks = n.tasks || [];
      n.tasks.push(toTask(dto));
      n.updated = Date.now();
      renderZoom("newTask");
      renderWall();
    }).catch(() => {});
    return;
  }
  if (e.target.classList.contains("tin") && e.key === "Enter") e.target.blur();
});

$("zoom").addEventListener("change", (e) => {
  const row = e.target.closest(".ztask");
  const n = state.notes.find((x) => x.id === state.zoom);
  if (!row || !n) return;
  const t = (n.tasks || []).find((x) => x.id === row.dataset.tid);
  if (!t) return;
  if (e.target.classList.contains("due-in")) {
    t.due = e.target.value || null;
    n.updated = Date.now();
    api.taskSetDue(t.id, t.due).catch(() => {});
    renderZoom();
    renderWall();
    return;
  }
  if (e.target.classList.contains("tin")) {
    const v = e.target.value.trim();
    if (!v) { renderZoom(); return; }
    if (v !== t.text) {
      t.text = v;
      n.updated = Date.now();
      api.taskUpdateText(t.id, v).catch(() => {});
      renderWall();
    }
  }
});

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && state.zoom) { e.preventDefault(); closeZoom(); }
});
