import { state } from "./state.js";
import { api } from "./api.js";
import { $, toast } from "./dom.js";
import { esc } from "./format.js";
import { render } from "./render.js";

export const catName = (id) => { const c = state.cats.find((x) => x.id === id); return c ? c.name : ""; };
export const curCat = () => (state.cat !== "all" && state.cat !== "none" ? state.cat : null);

function catCount(id) {
  return state.notes.filter((n) => (id === "all" ? true : id === "none" ? !n.cat : n.cat === id)).length;
}

export function renderCat() {
  $("catName").textContent = state.cat === "all" ? "全部" : state.cat === "none" ? "未分类" : catName(state.cat) || "全部";
  $("catMenu").innerHTML = `
    <button data-cat="all" class="${state.cat === "all" ? "on" : ""}">全部<span class="n">${catCount("all")}</span></button>
    <button data-cat="none" class="${state.cat === "none" ? "on" : ""}">未分类<span class="n">${catCount("none")}</span></button>
    <div class="sep"></div>
    ${state.cats.map((c) => `<div class="catrow${state.cat === c.id ? " on" : ""}" data-cat="${c.id}"><span class="nm">${esc(c.name)}</span><span class="n">${catCount(c.id)}</span><span class="ops"><i data-op="rename">改名</i><i data-op="del">删除</i></span></div>`).join("")}
    <div class="sep"></div>
    <div class="newcat"><input id="newCat" placeholder="＋ 新建分类，回车确认"></div>`;
}

$("catBtn").onclick = (e) => { e.stopPropagation(); $("catMenu").classList.toggle("show"); };
$("catMenu").onclick = (e) => {
  if (e.target.closest("input")) return;
  const op = e.target.closest("[data-op]");
  const row = e.target.closest(".catrow");
  if (op && row) {
    const c = state.cats.find((x) => x.id === row.dataset.cat);
    if (!c) return;
    if (op.dataset.op === "del") {
      state.cats = state.cats.filter((x) => x.id !== c.id);
      state.notes.forEach((n) => { if (n.cat === c.id) n.cat = null; });
      if (state.cat === c.id) state.cat = "all";
      api.categoryDelete(c.id).catch(() => {});
      render();
      toast("分类已删除，里面的便签归入未分类");
    }
    if (op.dataset.op === "rename") {
      row.innerHTML = `<input class="rn" value="${esc(c.name)}">`;
      const inp = row.querySelector("input");
      let closed = false;
      const done = (save) => {
        if (closed) return;
        closed = true;
        if (save) {
          const v = inp.value.trim();
          if (v) {
            c.name = v;
            api.categoryRename(c.id, v).catch(() => {});
          }
        }
        render();
      };
      inp.onkeydown = (ev) => { if (ev.key === "Enter") done(true); if (ev.key === "Escape") done(false); };
      inp.onblur = () => done(true);
      inp.focus();
      inp.select();
    }
    return;
  }
  const pick = e.target.closest("[data-cat]");
  if (pick) { state.cat = pick.dataset.cat; $("catMenu").classList.remove("show"); render(); }
};
$("catMenu").onkeydown = (e) => {
  if (e.target.id !== "newCat" || e.key !== "Enter") return;
  const v = e.target.value.trim();
  if (!v) return;
  api.categoryCreate(v).then((dto) => {
    state.cats.push({ id: dto.id, name: dto.name });
    state.cat = dto.id;
    render();
    toast("已新建分类");
  }).catch(() => {});
};
