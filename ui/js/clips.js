import { state } from "./state.js";
import { api } from "./api.js";
import { $, toast } from "./dom.js";
import { esc, firstLine, restText } from "./format.js";
import { render } from "./render.js";

const MAX_ROWS = 300;

function currentClip() { return state.clips.find((c) => c.id === state.selectedClip); }

export function renderClips() {
  const q = state.query.trim().toLowerCase();
  const rows = q ? state.clips.filter((c) => c.text.toLowerCase().includes(q)) : state.clips;
  const sorted = rows.slice().sort((a, b) => (b.pinned - a.pinned));

  const ul = $("items");
  ul.innerHTML = "";
  if (!sorted.length) ul.innerHTML = '<li class="empty" style="list-style:none">没有匹配的内容</li>';
  const shown = sorted.slice(0, MAX_ROWS);
  shown.forEach((c, i) => {
    const li = document.createElement("li");
    li.className = "item" + (c.id === state.selectedClip ? " on" : "");
    li.style.animationDelay = Math.min(i * 22, 180) + "ms";
    li.innerHTML = `<div class="head"><span class="title">${esc(firstLine(c.text))}</span>${c.pinned ? '<span class="pin">已固定</span>' : ""}</div>
      <div class="meta">${c.when}</div>
      ${restText(c.text) ? `<div class="snippet">${esc(restText(c.text))}</div>` : ""}`;
    li.onclick = () => { state.selectedClip = c.id; renderClips(); };
    ul.appendChild(li);
  });
  if (sorted.length > MAX_ROWS) {
    const li = document.createElement("li");
    li.className = "empty";
    li.style.listStyle = "none";
    li.textContent = `只显示前 ${MAX_ROWS} 条，用搜索缩小范围`;
    ul.appendChild(li);
  }

  const pinned = state.clips.filter((c) => c.pinned).length;
  $("footLeft").textContent = `30 天内 ${state.clips.length} 条`;
  $("footRight").textContent = `已固定 ${pinned} 条不删`;

  const cur = currentClip();
  const ed = $("editor");
  $("actCopy").disabled = $("actPin").disabled = $("actDel").disabled = !cur;
  if (!cur) { $("dWhen").textContent = ""; ed.value = ""; $("footA").textContent = ""; $("footB").textContent = ""; return; }
  $("dWhen").textContent = cur.when;
  ed.value = cur.text;
  $("actPin").classList.toggle("on", cur.pinned);
  $("actPin").textContent = cur.pinned ? "已固定" : "固定";
  $("footA").textContent = "剪贴板记录 · 只读";
  $("footB").textContent = cur.pinned ? "已固定 · 超过 30 天也保留" : "保留 30 天，到期自动删除";
}

$("actCopy").onclick = () => {
  const c = currentClip(); if (!c) return;
  api.clipboardWrite(c.text).catch(() => {});
  toast("已复制到剪贴板");
};
$("actPin").onclick = () => {
  const c = currentClip(); if (!c) return;
  c.pinned = !c.pinned; renderClips();
  api.clipSetPinned(c.id, c.pinned).catch(() => {});
  toast(c.pinned ? "已固定，不会被自动删除" : "已取消固定");
};
$("actDel").onclick = () => {
  const c = currentClip(); if (!c) return;
  state.clips.splice(state.clips.indexOf(c), 1);
  api.clipDelete(c.id).catch(() => {});
  state.selectedClip = state.clips.length ? state.clips[0].id : null;
  render(); toast("已删除");
};
