import { state } from "./state.js";
import { $ } from "./dom.js";
import { renderSort } from "./sort.js";
import { renderWall } from "./wall.js";
import { renderClips } from "./clips.js";
import { renderCat } from "./categories.js";
import { renderZoom } from "./zoom.js";

export function render() {
  $("nNotes").textContent = state.notes.length;
  $("nClips").textContent = state.clips.length;
  $("tabNotes").classList.toggle("on", state.tab === "notes");
  $("tabClips").classList.toggle("on", state.tab === "clips");
  $("pageNotes").classList.toggle("on", state.tab === "notes");
  $("pageClips").classList.toggle("on", state.tab === "clips");
  $("subhint").textContent = state.tab === "notes"
    ? "拖动换位置 · 双击放大 · 悬停出按钮"
    : "保留 30 天 · 固定的不删";
  $("catWrap").style.display = state.tab === "notes" ? "" : "none";
  renderSort();
  if (state.tab === "notes") renderWall();
  else renderClips();
  renderCat();
  renderZoom();
}
