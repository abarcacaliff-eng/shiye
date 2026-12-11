import test from "node:test";
import assert from "node:assert/strict";
import { toNote, toTask, toClip, toCategory } from "../ui/js/dto.js";

test("toNote 把标题正文合成一段文本，并带上任务", () => {
  const n = toNote({
    id: "7", title: "标题", body: "正文", createdAt: 1000, updatedAt: 2000,
    pinned: true, color: "blue", categoryId: "3", sortOrder: 2,
    tasks: [{ id: "9", text: "任务", done: false, createdAt: 1000, due: "2026-12-20" }],
  });
  assert.equal(n.text, "标题\n正文");
  assert.equal(n.cat, "3");
  assert.equal(n.created, 1000);
  assert.equal(n.tasks.length, 1);
  assert.match(n.tasks[0].created, /月\d+日$/);
  assert.equal(n.tasks[0].due, "2026-12-20");
});

test("toNote 允许空分类与空任务", () => {
  const n = toNote({ id: "1", title: "甲", body: "", createdAt: 1, updatedAt: 1, pinned: false, color: "yellow", categoryId: null, sortOrder: 0, tasks: [] });
  assert.equal(n.cat, null);
  assert.equal(n.text, "甲");
  assert.deepEqual(n.tasks, []);
});

test("toClip / toCategory", () => {
  assert.equal(toClip({ id: "1", text: "x", copiedAt: Date.now(), pinned: false }).when, "刚刚");
  assert.deepEqual(toCategory({ id: "2", name: "日程" }), { id: "2", name: "日程" });
  assert.equal(toTask({ id: "3", text: "t", done: true, createdAt: Date.now(), due: null }).done, true);
});
