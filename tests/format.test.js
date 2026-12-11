import test from "node:test";
import assert from "node:assert/strict";
import {
  esc, firstLine, restText, rot, fmtDue, dueClass, dueLabel, fmtWhen, fmtDay, fmtClipWhen,
  joinNote, noteTime, sortNotes,
} from "../ui/js/format.js";

test("esc 转义五个特殊字符", () => {
  assert.equal(esc(`<a href="x">&'`), "&lt;a href=&quot;x&quot;&gt;&amp;&#39;");
});

test("firstLine / restText 按非空行切分", () => {
  assert.equal(firstLine("标题\n\n正文"), "标题");
  assert.equal(restText("标题\n\n正文\n第二行"), "正文\n第二行");
  assert.equal(firstLine(""), "（空白便签）");
  assert.equal(restText("只有标题"), "");
});

test("rot 对同一编号稳定、范围在 ±1.8 度内", () => {
  assert.equal(rot("n1"), rot("n1"));
  assert.ok(Math.abs(rot("n1")) <= 1.8);
});

test("fmtDue / dueLabel / dueClass", () => {
  assert.equal(fmtDue("2026-12-09"), "12月9日");
  const today = new Date();
  const t = `${today.getFullYear()}-${String(today.getMonth() + 1).padStart(2, "0")}-${String(today.getDate()).padStart(2, "0")}`;
  assert.equal(dueClass({ due: t, done: false }), "today");
  assert.equal(dueLabel({ due: t, done: false }), "今天到期");
  assert.equal(dueClass({ due: "2000-01-01", done: false }), "over");
  assert.equal(dueClass({ due: "2000-01-01", done: true }), "");
  assert.equal(dueClass({ due: null, done: false }), "");
});

test("fmtWhen / fmtDay / fmtClipWhen", () => {
  const now = new Date();
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 9, 5).getTime();
  const yesterday = today - 86400000;
  assert.equal(fmtWhen(today), "今天 09:05");
  assert.equal(fmtWhen(yesterday), "昨天 09:05");
  assert.equal(fmtDay(today), `${now.getMonth() + 1}月${now.getDate()}日`);
  assert.equal(fmtClipWhen(Date.now() - 5000), "刚刚");
  assert.equal(fmtClipWhen(Date.now() - 4 * 60000), "4 分钟前");
});

test("joinNote 与 split 规则互逆", () => {
  assert.equal(joinNote("标题", "\n正文"), "标题\n\n正文");
  assert.equal(joinNote("标题", ""), "标题");
});

test("sortNotes 固定的排最前，再按时间", () => {
  const rows = [
    { id: "a", pinned: false, created: 1, updated: 30 },
    { id: "b", pinned: true, created: 2, updated: 20 },
    { id: "c", pinned: false, created: 3, updated: 10 },
  ];
  assert.deepEqual(sortNotes(rows, { by: "updated", dir: "desc" }).map((n) => n.id), ["b", "a", "c"]);
  assert.deepEqual(sortNotes(rows, { by: "created", dir: "asc" }).map((n) => n.id), ["b", "a", "c"]);
  assert.deepEqual(sortNotes(rows, { by: "manual", dir: "desc" }).map((n) => n.id), ["b", "a", "c"]);
  assert.equal(noteTime(rows[0], { by: "created" }), fmtWhen(1));
});
