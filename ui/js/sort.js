import { state } from "./state.js";
import { $ } from "./dom.js";
import { SORT_BY, SORT_DIR } from "./format.js";
import { renderWall } from "./wall.js";

export function renderSort() {
  const { by, dir } = state.sort;
  $("sortName").textContent = by === "manual" ? "手动" : `${SORT_BY[by]} · ${SORT_DIR[dir]}`;
  $("sortMenu").innerHTML = `
    <div class="grp">按什么排</div>
    <button data-by="updated" class="${by === "updated" ? "on" : ""}">最后编辑时间</button>
    <button data-by="created" class="${by === "created" ? "on" : ""}">创建时间</button>
    <button data-by="manual" class="${by === "manual" ? "on" : ""}">手动（拖动调整）</button>
    <div class="sep"></div>
    <div class="grp">顺序</div>
    <button data-dir="desc" class="${dir === "desc" ? "on" : ""}" ${by === "manual" ? "disabled" : ""}>倒序（最新在前）</button>
    <button data-dir="asc" class="${dir === "asc" ? "on" : ""}" ${by === "manual" ? "disabled" : ""}>顺序（最早在前）</button>`;
}

$("sortBtn").onclick = (e) => { e.stopPropagation(); $("sortMenu").classList.toggle("show"); };
$("sortMenu").onclick = (e) => {
  const b = e.target.closest("button");
  if (!b || b.disabled) return;
  if (b.dataset.by) state.sort.by = b.dataset.by;
  if (b.dataset.dir) state.sort.dir = b.dataset.dir;
  $("sortMenu").classList.remove("show");
  renderSort();
  renderWall();
};
