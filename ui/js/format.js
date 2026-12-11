export const COLORS = ["yellow", "green", "blue", "pink", "white"];

export const esc = (s) => s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
export const lines = (t) => t.split("\n").filter((s) => s.trim().length);
export const firstLine = (t) => { const l = lines(t); return l.length ? l[0].trim() : "（空白便签）"; };
export const restText = (t) => { const l = lines(t); return l.slice(1).join("\n").trim(); };
export const rot = (id) => { const s = String(id); let h = 0; for (const c of s) h = (h * 31 + c.charCodeAt(0)) % 1000; return ((h % 9) - 4) * 0.45; };
export const fmtDue = (d) => { const p = d.split("-"); return `${+p[1]}月${+p[2]}日`; };

export const todayStr = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

export const dueClass = (t) => {
  const today = todayStr();
  return !t.due || t.done ? "" : t.due < today ? "over" : t.due === today ? "today" : "";
};
export const dueLabel = (t) => { const c = dueClass(t); return c === "over" ? `过期 ${fmtDue(t.due)}` : c === "today" ? "今天到期" : `截止 ${fmtDue(t.due)}`; };

export const fmtWhen = (ms) => {
  const d = new Date(ms), now = new Date();
  const same = (a, b) => a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
  const hm = `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  const y = new Date(now); y.setDate(y.getDate() - 1);
  if (same(d, now)) return `今天 ${hm}`;
  if (same(d, y)) return `昨天 ${hm}`;
  return `${d.getMonth() + 1}月${d.getDate()}日`;
};

export const fmtDay = (ms) => { const d = new Date(ms); return `${d.getMonth() + 1}月${d.getDate()}日`; };

export const fmtClipWhen = (ms) => {
  const diff = Date.now() - ms;
  if (diff < 60000) return "刚刚";
  if (diff < 3600000) return `${Math.floor(diff / 60000)} 分钟前`;
  return fmtWhen(ms);
};

export const joinNote = (title, body) => (body ? `${title}\n${body}` : title);

export const noteTime = (n, sort) => fmtWhen(sort.by === "created" ? n.created : n.updated);

export const SORT_BY = { updated: "最后编辑", created: "创建时间", manual: "手动" };
export const SORT_DIR = { desc: "倒序", asc: "顺序" };

export const sortNotes = (rows, sort) => {
  const key = sort.by === "created" ? "created" : "updated";
  return rows
    .slice()
    .sort((a, b) => (b.pinned - a.pinned) || (sort.by === "manual" ? 0 : sort.dir === "desc" ? b[key] - a[key] : a[key] - b[key]));
};
