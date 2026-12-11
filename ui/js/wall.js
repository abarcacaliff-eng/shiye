import { state } from "./state.js";
import { api } from "./api.js";
import { $, toast } from "./dom.js";
import { COLORS, esc, firstLine, restText, rot, dueClass, dueLabel, noteTime, sortNotes } from "./format.js";
import { toNote } from "./dto.js";
import { catName, curCat } from "./categories.js";
import { openZoom } from "./zoom.js";
import { render } from "./render.js";

export const doneCount = (n) => (n.tasks || []).filter((t) => t.done).length;

export function visibleNotes() {
  const q = state.query.trim().toLowerCase();
  let rows = state.notes;
  if (state.cat === "none") rows = rows.filter((n) => !n.cat);
  else if (state.cat !== "all") rows = rows.filter((n) => n.cat === state.cat);
  if (q) rows = rows.filter((n) => n.text.toLowerCase().includes(q) || (n.tasks || []).some((t) => t.text.toLowerCase().includes(q)));
  return sortNotes(rows, state.sort);
}

export function toggleTask(n, t) {
  t.done = !t.done;
  document.querySelectorAll(`[data-tid="${t.id}"]`).forEach((row) => {
    row.classList.toggle("done", t.done);
    const due = row.querySelector(".due");
    if (due) { due.className = "due " + dueClass(t); due.textContent = dueLabel(t); }
  });
  const card = $("wall").querySelector(`[data-id="${n.id}"]`);
  const dc = card && card.querySelector(".done-count");
  if (dc) dc.textContent = `已完成 ${doneCount(n)}/${n.tasks.length}`;
  api.taskSetDone(t.id, t.done).catch(() => {});
}

function taskRowHtml(t) {
  const c = dueClass(t);
  return `<div class="task${t.done ? " done" : ""}" data-tid="${t.id}"><i class="ck"></i><span class="tt">${esc(t.text)}</span><span class="tm">${t.created}</span>${t.due ? `<span class="due ${c}">${dueLabel(t)}</span>` : ""}</div>`;
}

function tasksHtml(n) {
  const ts = n.tasks || [];
  if (!ts.length) return "";
  const shown = ts.slice(0, 3);
  const more = ts.length - shown.length;
  return `<div class="tasks">${shown.map(taskRowHtml).join("")}</div>${more > 0 ? `<div class="more-tasks">还有 ${more} 条</div>` : ""}`;
}

let wallFresh = true;
export function renderWall() {
  const wall = $("wall");
  const keepTop = wall.scrollTop;
  wall.classList.toggle("no-anim", !wallFresh);
  wallFresh = false;
  wall.innerHTML = "";
  const rows = visibleNotes();
  if (!rows.length) {
    wall.innerHTML = '<div class="empty">没有匹配的便签</div>';
    return;
  }
  rows.forEach((n, i) => {
    const card = document.createElement("div");
    card.className = "card";
    card.dataset.id = n.id;
    card.draggable = true;
    card.style.setProperty("--c", `var(--${n.color})`);
    card.style.setProperty("--r", rot(n.id) + "deg");
    card.style.animationDelay = Math.min(i * 30, 200) + "ms";

    const rest = restText(n.text);
    const isEditing = state.editing === n.id;
    card.innerHTML = `
      ${n.pinned ? '<span class="pin-dot"></span>' : ""}
      <button class="zoom-btn" data-a="zoom">放大</button>
      <div class="dots">${COLORS.map((c) => `<i data-c="${c}" class="${c === n.color ? "on" : ""}" style="background:var(--${c})"></i>`).join("")}</div>
      ${isEditing
        ? `<textarea spellcheck="false" placeholder="写点什么…"></textarea>`
        : `<div class="ttl">${esc(firstLine(n.text))}</div>${rest ? `<div class="txt">${esc(rest)}</div>` : ""}`}
      ${tasksHtml(n)}
      <div class="foot">
        <span>${noteTime(n, state.sort)}</span>
        ${state.cat === "all" && n.cat ? `<span class="cat-tag">${esc(catName(n.cat))}</span>` : ""}
        ${(n.tasks || []).length ? `<span class="done-count">已完成 ${doneCount(n)}/${n.tasks.length}</span>` : ""}
        <div class="acts">
          <button data-a="edit">编辑</button>
          <button data-a="pin">${n.pinned ? "取消固定" : "固定"}</button>
          <button data-a="copy">复制</button>
          <button data-a="del" class="del">删除</button>
        </div>
      </div>`;
    wall.appendChild(card);

    if (isEditing) {
      const ta = card.querySelector("textarea");
      ta.value = n.text;
      card.classList.add("editing");
      setTimeout(() => { ta.focus(); ta.setSelectionRange(ta.value.length, ta.value.length); }, 20);
    } else {
      const txt = card.querySelector(".txt");
      if (txt && txt.scrollHeight > 140) {
        card.classList.add("clamp");
        const more = document.createElement("button");
        more.className = "more";
        more.textContent = "展开";
        more.onclick = (e) => {
          e.stopPropagation();
          const open = card.classList.toggle("open");
          card.classList.toggle("clamp", !open);
          more.textContent = open ? "收起" : "展开";
        };
        txt.after(more);
      }
    }
  });

  const add = document.createElement("div");
  add.className = "add-card";
  add.textContent = "＋";
  add.title = "新建便签";
  add.onclick = addNote;
  wall.appendChild(add);
  wall.scrollTop = keepTop;
}

export async function addNote() {
  if (state.creating) return;
  state.creating = true;
  try {
    const dto = await api.noteCreate("", state.lastColor, curCat());
    const n = toNote(dto);
    state.notes.push(n);
    state.tab = "notes";
    state.editing = n.id;
    state.freshId = n.id;
    state.query = "";
    $("search").value = "";
    render();
    const card = $("wall").querySelector(`[data-id="${n.id}"]`);
    if (card) card.scrollIntoView({ block: "nearest" });
  } finally {
    state.creating = false;
  }
}

function startEdit(id) { state.editing = id; renderWall(); }

function stopEdit(card, save) {
  const n = state.notes.find((x) => x.id === card.dataset.id);
  const ta = card.querySelector("textarea");
  const v = ta ? ta.value.trim() : "";
  if (n && save && v) {
    if (v !== n.text) {
      n.text = v;
      n.updated = Date.now();
      api.noteUpdateText(n.id, v).catch(() => {});
    }
    state.lastColor = n.color;
  } else if (n && save && !v && state.freshId === n.id) {
    state.notes = state.notes.filter((x) => x.id !== n.id);
    api.noteDelete(n.id).catch(() => {});
    toast("空白便签已丢弃");
  }
  if (state.freshId === n?.id) state.freshId = null;
  state.editing = null;
  renderWall();
}

let dragId = null;
$("wall").addEventListener("dragstart", (e) => {
  const card = e.target.closest(".card");
  if (!card || state.editing) return;
  dragId = card.dataset.id;
  card.classList.add("dragging");
  e.dataTransfer.effectAllowed = "move";
});
$("wall").addEventListener("dragend", () => {
  dragId = null;
  document.querySelectorAll(".card.dragging,.card.over").forEach((c) => c.classList.remove("dragging", "over"));
});
$("wall").addEventListener("dragover", (e) => {
  e.preventDefault();
  const over = e.target.closest(".card");
  document.querySelectorAll(".card.over").forEach((c) => c.classList.remove("over"));
  if (over && over.dataset.id !== dragId) over.classList.add("over");
});
$("wall").addEventListener("drop", (e) => {
  e.preventDefault();
  const over = e.target.closest(".card");
  if (!over || !dragId || over.dataset.id === dragId) return;
  const shown = visibleNotes().map((n) => n.id);
  const from = shown.indexOf(dragId), to = shown.indexOf(over.dataset.id);
  if (from < 0 || to < 0) return;
  shown.splice(to, 0, shown.splice(from, 1)[0]);
  const rest = state.notes.filter((n) => !shown.includes(n.id));
  state.notes = shown.map((id) => state.notes.find((n) => n.id === id)).concat(rest);
  state.sort.by = "manual";
  dragId = null;
  render();
  api.notesReorder(state.notes.map((n) => n.id)).catch(() => {});
  toast("已调整位置，排序改为手动");
});

$("wall").addEventListener("dblclick", (e) => {
  const card = e.target.closest(".card");
  if (!card || card.classList.contains("editing") || e.target.closest(".acts") || e.target.closest(".more") || e.target.closest(".zoom-btn") || e.target.closest(".dots")) return;
  openZoom(card.dataset.id);
});

$("wall").addEventListener("click", (e) => {
  const card = e.target.closest(".card");
  if (!card) return;
  const n = state.notes.find((x) => x.id === card.dataset.id);
  if (!n) return;

  const tk = e.target.closest(".task");
  if (tk) {
    const t = (n.tasks || []).find((x) => x.id === tk.dataset.tid);
    if (t) toggleTask(n, t);
    return;
  }

  const dot = e.target.closest(".dots i");
  if (dot) {
    n.color = dot.dataset.c;
    state.lastColor = n.color;
    renderWall();
    api.noteSetColor(n.id, n.color).catch(() => {});
    return;
  }

  if (e.target.closest(".zoom-btn")) { openZoom(n.id); return; }

  const act = e.target.closest(".acts button");
  if (!act) return;
  const a = act.dataset.a;
  if (a === "edit") { state.editing === n.id ? stopEdit(card, true) : startEdit(n.id); }
  if (a === "pin") {
    n.pinned = !n.pinned;
    renderWall();
    toast(n.pinned ? "已固定，排到最前" : "已取消固定");
    api.noteSetPinned(n.id, n.pinned).catch(() => {});
  }
  if (a === "copy") { api.clipboardWrite(n.text).catch(() => {}); toast("已复制到剪贴板"); }
  if (a === "del") {
    card.classList.add("tear");
    setTimeout(() => {
      state.notes.splice(state.notes.indexOf(n), 1);
      render();
      api.noteDelete(n.id).catch(() => {});
    }, 340);
  }
});

$("wall").addEventListener("focusout", (e) => {
  if (e.target.tagName === "TEXTAREA") {
    const card = e.target.closest(".card");
    if (card) stopEdit(card, true);
  }
});
$("wall").addEventListener("keydown", (e) => {
  if (e.target.tagName !== "TEXTAREA") return;
  if (e.key === "Escape") { const card = e.target.closest(".card"); stopEdit(card, false); }
});
