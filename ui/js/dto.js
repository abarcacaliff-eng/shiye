import { joinNote, fmtDay, fmtClipWhen } from "./format.js";

export const toTask = (d) => ({ id: d.id, text: d.text, done: d.done, created: fmtDay(d.createdAt), due: d.due });
export const toNote = (d) => ({
  id: d.id,
  color: d.color,
  pinned: d.pinned,
  created: d.createdAt,
  updated: d.updatedAt,
  cat: d.categoryId,
  text: joinNote(d.title, d.body),
  tasks: (d.tasks || []).map(toTask),
});
export const toClip = (d) => ({ id: d.id, pinned: d.pinned, when: fmtClipWhen(d.copiedAt), text: d.text });
export const toCategory = (d) => ({ id: d.id, name: d.name });
