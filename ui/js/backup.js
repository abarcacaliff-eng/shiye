import { api } from "./api.js";
import { $, toast } from "./dom.js";
import { esc } from "./format.js";

const KIND = { manual: "手动", auto: "自动", preRestore: "还原前" };
const DEFAULT_HINT = "每天第一次启动会自动备份一份，只留最近 10 份。";

let pending = null;

const pad = (n) => String(n).padStart(2, "0");
const whenText = (ms) => {
  const d = new Date(ms);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
};
const sizeText = (n) => {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
};

function rowHtml(b) {
  const counts = `分类 ${b.categories} · 便签 ${b.notes} · 任务 ${b.tasks} · 剪贴板 ${b.clips}`;
  const kind = Object.prototype.hasOwnProperty.call(KIND, b.kind) ? b.kind : "manual";
  const asking = pending && pending.name === b.name;
  const ops = asking
    ? `<span class="bk-confirm">${pending.op === "restore" ? "还原会先备份当前数据，再清空现有内容" : "删掉这份备份"}？</span>
       <button class="btn primary" data-op="yes">确定</button>
       <button class="btn" data-op="no">取消</button>`
    : `<button class="btn" data-op="merge">合并导入</button>
       <button class="btn" data-op="restore">还原</button>
       <button class="btn ghost danger" data-op="delete">删除</button>`;
  return `<div class="bk-row" data-name="${esc(b.name)}">
    <div class="bk-main">
      <div class="bk-when">${esc(whenText(b.exportedAt))}<span class="bk-tag ${kind}">${esc(KIND[kind])}</span></div>
      <div class="bk-meta">${esc(counts)} · ${esc(sizeText(b.size))}</div>
    </div>
    <div class="bk-ops">${ops}</div>
  </div>`;
}

async function refresh() {
  try {
    const list = await api.backupList();
    $("bkList").innerHTML = list.length
      ? list.map(rowHtml).join("")
      : `<div class="bk-empty">还没有备份。点「立即导出」存一份。</div>`;
  } catch (e) {
    toast(String(e));
  }
}

async function run(name, mode) {
  try {
    const s = await api.backupImport(name, mode);
    window.dispatchEvent(new CustomEvent("data-changed"));
    await refresh();
    if (mode === "merge") {
      toast(`已合并：新增便签 ${s.notes}、剪贴板 ${s.clips}，跳过已有的 ${s.skipped} 条`);
    } else {
      toast("已还原到备份那一刻");
      $("bkHint").textContent = `还原前已自动备份当前数据：${s.safetyBackup}`;
    }
  } catch (e) {
    toast(String(e));
  }
}

async function remove(name) {
  try {
    await api.backupDelete(name);
    await refresh();
    toast("已删除这份备份");
  } catch (e) {
    toast(String(e));
  }
}

export async function openBackup() {
  pending = null;
  $("bkHint").textContent = DEFAULT_HINT;
  $("backupModal").classList.add("show");
  await refresh();
}

function closeBackup() {
  pending = null;
  $("backupModal").classList.remove("show");
}

$("bkList").onclick = async (e) => {
  const btn = e.target.closest("button[data-op]");
  if (!btn) return;
  const op = btn.dataset.op;
  const name = btn.closest(".bk-row").dataset.name;

  if (op === "no") {
    pending = null;
    await refresh();
    return;
  }
  if (op === "yes") {
    const p = pending;
    pending = null;
    if (p.op === "delete") await remove(p.name);
    else await run(p.name, p.op);
    return;
  }
  if (op === "merge") {
    await run(name, "merge");
    return;
  }
  pending = { name, op };
  await refresh();
};

$("bkExport").onclick = async () => {
  try {
    const b = await api.backupExport();
    await refresh();
    toast(`已导出：${b.name}`);
  } catch (e) {
    toast(String(e));
  }
};

$("bkOpenDir").onclick = () => api.backupOpenDir().catch((e) => toast(String(e)));
$("bkClose").onclick = closeBackup;
$("backupModal").onclick = (e) => { if (e.target === $("backupModal")) closeBackup(); };
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && $("backupModal").classList.contains("show")) closeBackup();
});
