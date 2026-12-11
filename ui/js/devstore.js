const KEY = "shiye-devstore-v1";

function splitText(text) {
  const t = String(text || "").replace(/\r\n/g, "\n");
  const lines = t.split("\n");
  for (let i = 0; i < lines.length; i++) {
    if (lines[i].trim()) {
      return { title: lines[i].trim(), body: lines.slice(i + 1).join("\n") };
    }
  }
  return { title: "", body: "" };
}

function seed() {
  const now = Date.now();
  const day = 86400000;
  const cats = [{ id: "k1", name: "日程" }, { id: "k2", name: "随笔" }];
  const notes = [
    { id: "n1", color: "yellow", pinned: true, createdAt: now, updatedAt: now, categoryId: "k1",
      title: "周报要点", body: "这周把方案定下来了，剩下这几件还没收尾。",
      tasks: [
        { id: "t1", text: "剪贴板监看改成事件触发", done: true, createdAt: now - 2 * day, due: "2026-12-10" },
        { id: "t2", text: "30 天清理每天跑一次", done: false, createdAt: now - day, due: "2026-12-15" },
      ] },
    { id: "n2", color: "green", pinned: false, createdAt: now - 6 * day, updatedAt: now - day, categoryId: null,
      title: "给妈妈的生日礼物清单", body: "别再买保健品了。", tasks: [] },
    { id: "n3", color: "blue", pinned: false, createdAt: now - 10 * day, updatedAt: now - 2 * day, categoryId: "k2",
      title: "读书笔记", body: "地方政府的钱从哪来、到哪去，决定了它怎么做事。", tasks: [] },
  ];
  const clips = [
    { id: "c1", text: "家里 Wi-Fi 名称：ZhangHome_5G", copiedAt: now - 60000, pinned: true },
    { id: "c2", text: "会议改到周四下午三点，会议室 3-12", copiedAt: now - 22 * 60000, pinned: false },
    { id: "c3", text: "https://tauri.app/zh-cn/v2/guides/", copiedAt: now - 3 * 3600000, pinned: false },
  ];
  return { seq: 100, paused: false, autostart: false, cats, notes, clips, backups: [] };
}

export function createDevStore() {
  let data;
  try {
    data = JSON.parse(localStorage.getItem(KEY)) || seed();
  } catch {
    data = seed();
  }
  data.backups = data.backups || [];
  const save = () => localStorage.setItem(KEY, JSON.stringify(data));
  const nextId = (p) => `${p}${++data.seq}`;
  const findNote = (id) => data.notes.find((n) => n.id === id);

  const clone = (v) => JSON.parse(JSON.stringify(v));
  const stamp = () => {
    const d = new Date();
    const p = (n) => String(n).padStart(2, "0");
    return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}`;
  };
  const makeBackup = (kind) => {
    const snap = clone({ cats: data.cats, notes: data.notes, clips: data.clips });
    const tag = kind === "auto" ? "自动-" : kind === "preRestore" ? "还原前-" : "";
    const b = {
      name: `拾页备份-${tag}${stamp()}.json`,
      kind,
      exportedAt: Date.now(),
      size: JSON.stringify(snap).length,
      categories: snap.cats.length,
      notes: snap.notes.length,
      tasks: snap.notes.reduce((n, x) => n + x.tasks.length, 0),
      clips: snap.clips.length,
      snap,
    };
    data.backups.push(b);
    save();
    return b;
  };
  const info = (b) => ({
    name: b.name, kind: b.kind, exportedAt: b.exportedAt, size: b.size,
    categories: b.categories, notes: b.notes, tasks: b.tasks, clips: b.clips,
  });

  return {
    async notes_list() { return data.notes; },
    async note_create({ text, color, categoryId }) {
      const { title, body } = splitText(text);
      const now = Date.now();
      const n = { id: nextId("n"), color, pinned: false, createdAt: now, updatedAt: now, categoryId: categoryId || null, title, body, tasks: [] };
      data.notes.push(n);
      save();
      return n;
    },
    async note_update_text({ id, text }) {
      const n = findNote(id);
      Object.assign(n, splitText(text), { updatedAt: Date.now() });
      save();
      return n;
    },
    async note_set_color({ id, color }) { findNote(id).color = color; save(); },
    async note_set_pinned({ id, pinned }) { findNote(id).pinned = pinned; save(); },
    async note_set_category({ id, categoryId }) { findNote(id).categoryId = categoryId || null; save(); },
    async note_delete({ id }) { data.notes = data.notes.filter((n) => n.id !== id); save(); },
    async notes_reorder({ ids }) {
      const rest = data.notes.filter((n) => !ids.includes(n.id));
      data.notes = ids.map(findNote).filter(Boolean).concat(rest);
      save();
    },
    async task_create({ noteId, text }) {
      const n = findNote(noteId);
      const t = { id: nextId("t"), text, done: false, createdAt: Date.now(), due: null };
      n.tasks.push(t);
      n.updatedAt = Date.now();
      save();
      return t;
    },
    async task_update_text({ id, text }) {
      for (const n of data.notes) {
        const t = n.tasks.find((x) => x.id === id);
        if (t) { t.text = text; n.updatedAt = Date.now(); }
      }
      save();
    },
    async task_set_done({ id, done }) {
      for (const n of data.notes) {
        const t = n.tasks.find((x) => x.id === id);
        if (t) t.done = done;
      }
      save();
    },
    async task_set_due({ id, due }) {
      for (const n of data.notes) {
        const t = n.tasks.find((x) => x.id === id);
        if (t) { t.due = due || null; n.updatedAt = Date.now(); }
      }
      save();
    },
    async task_delete({ id }) {
      for (const n of data.notes) {
        if (n.tasks.some((x) => x.id === id)) { n.tasks = n.tasks.filter((x) => x.id !== id); n.updatedAt = Date.now(); }
      }
      save();
    },
    async categories_list() { return data.cats; },
    async category_create({ name }) {
      const c = { id: nextId("k"), name };
      data.cats.push(c);
      save();
      return c;
    },
    async category_rename({ id, name }) { data.cats.find((c) => c.id === id).name = name; save(); },
    async category_delete({ id }) {
      data.cats = data.cats.filter((c) => c.id !== id);
      data.notes.forEach((n) => { if (n.categoryId === id) n.categoryId = null; });
      save();
    },
    async clips_list() { return data.clips.slice().sort((a, b) => b.copiedAt - a.copiedAt); },
    async clip_set_pinned({ id, pinned }) { data.clips.find((c) => c.id === id).pinned = pinned; save(); },
    async clip_delete({ id }) { data.clips = data.clips.filter((c) => c.id !== id); save(); },
    async clipboard_write() {},
    async get_status() { return { paused: data.paused }; },
    async set_paused({ paused }) { data.paused = paused; save(); },
    async autostart_is_enabled() { return data.autostart; },
    async autostart_set({ enabled }) { data.autostart = enabled; save(); },
    async quickadd_save({ text }) {
      const { title, body } = splitText(text);
      const now = Date.now();
      const n = { id: nextId("n"), color: "yellow", pinned: false, createdAt: now, updatedAt: now, categoryId: null, title, body, tasks: [] };
      data.notes.push(n);
      save();
      return n;
    },
    async backup_list() {
      return data.backups.map(info).sort((a, b) => b.exportedAt - a.exportedAt);
    },
    async backup_export() {
      return info(makeBackup("manual"));
    },
    async backup_import({ name, mode }) {
      const b = data.backups.find((x) => x.name === name);
      if (!b) throw new Error("找不到这份备份");
      const s = { mode, categories: 0, notes: 0, tasks: 0, clips: 0, skipped: 0, safetyBackup: null };
      if (mode === "restore") {
        s.safetyBackup = makeBackup("preRestore").name;
        data.cats = clone(b.snap.cats);
        data.notes = clone(b.snap.notes);
        data.clips = clone(b.snap.clips);
        s.categories = data.cats.length;
        s.notes = data.notes.length;
        s.tasks = data.notes.reduce((n, x) => n + x.tasks.length, 0);
        s.clips = data.clips.length;
      } else {
        b.snap.cats.forEach((c) => {
          if (data.cats.some((x) => x.name === c.name)) { s.skipped++; return; }
          data.cats.push({ ...c, id: nextId("k") });
          s.categories++;
        });
        const catMap = new Map(b.snap.cats.map((c) => [c.id, (data.cats.find((x) => x.name === c.name) || {}).id]));
        b.snap.notes.forEach((n) => {
          if (data.notes.some((x) => x.createdAt === n.createdAt && x.title === n.title && x.body === n.body)) {
            s.skipped += 1 + n.tasks.length;
            return;
          }
          const copy = clone(n);
          copy.id = nextId("n");
          copy.categoryId = catMap.get(n.categoryId) || null;
          copy.tasks.forEach((t) => { t.id = nextId("t"); });
          data.notes.push(copy);
          s.notes++;
          s.tasks += copy.tasks.length;
        });
        b.snap.clips.forEach((c) => {
          if (data.clips.some((x) => x.copiedAt === c.copiedAt && x.text === c.text)) { s.skipped++; return; }
          data.clips.push({ ...c, id: nextId("c") });
          s.clips++;
        });
      }
      save();
      return s;
    },
    async backup_delete({ name }) {
      data.backups = data.backups.filter((x) => x.name !== name);
      save();
    },
    async backup_open_dir() {},
  };
}
