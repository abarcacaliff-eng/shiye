import { createDevStore } from "./devstore.js";

const tauri = globalThis.__TAURI__;
const dev = tauri ? null : createDevStore();

async function call(cmd, args) {
  if (dev) return dev[cmd](args || {});
  try {
    return await tauri.core.invoke(cmd, args);
  } catch (e) {
    window.dispatchEvent(new CustomEvent("api-error", { detail: String(e) }));
    throw e;
  }
}

export const api = {
  notesList: () => call("notes_list"),
  noteCreate: (text, color, categoryId) => call("note_create", { text, color, categoryId }),
  noteUpdateText: (id, text) => call("note_update_text", { id, text }),
  noteSetColor: (id, color) => call("note_set_color", { id, color }),
  noteSetPinned: (id, pinned) => call("note_set_pinned", { id, pinned }),
  noteSetCategory: (id, categoryId) => call("note_set_category", { id, categoryId }),
  noteDelete: (id) => call("note_delete", { id }),
  notesReorder: (ids) => call("notes_reorder", { ids }),
  taskCreate: (noteId, text) => call("task_create", { noteId, text }),
  taskUpdateText: (id, text) => call("task_update_text", { id, text }),
  taskSetDone: (id, done) => call("task_set_done", { id, done }),
  taskSetDue: (id, due) => call("task_set_due", { id, due }),
  taskDelete: (id) => call("task_delete", { id }),
  categoriesList: () => call("categories_list"),
  categoryCreate: (name) => call("category_create", { name }),
  categoryRename: (id, name) => call("category_rename", { id, name }),
  categoryDelete: (id) => call("category_delete", { id }),
  clipsList: () => call("clips_list"),
  clipSetPinned: (id, pinned) => call("clip_set_pinned", { id, pinned }),
  clipDelete: (id) => call("clip_delete", { id }),
  clipboardWrite: (text) => call("clipboard_write", { text }),
  getStatus: () => call("get_status"),
  setPaused: (paused) => call("set_paused", { paused }),
  autostartIsEnabled: () => call("autostart_is_enabled"),
  autostartSet: (enabled) => call("autostart_set", { enabled }),
  quickaddSave: (text) => call("quickadd_save", { text }),
  backupList: () => call("backup_list"),
  backupExport: () => call("backup_export"),
  backupImport: (name, mode) => call("backup_import", { name, mode }),
  backupDelete: (name) => call("backup_delete", { name }),
  backupOpenDir: () => call("backup_open_dir"),
};
