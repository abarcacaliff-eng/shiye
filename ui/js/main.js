import { state } from "./state.js";
import { api } from "./api.js";
import { $ } from "./dom.js";
import { toNote, toClip, toCategory } from "./dto.js";
import { render } from "./render.js";
import { openModal } from "./modal.js";
import { openBackup } from "./backup.js";
import { bootTheme } from "./theme.js";
import { bootStatus } from "./status.js";

async function loadNotes() {
  const [notes, cats] = await Promise.all([api.notesList(), api.categoriesList()]);
  state.notes = notes.map(toNote);
  state.cats = cats.map(toCategory);
}

async function loadClips() {
  state.clips = (await api.clipsList()).map(toClip);
  if (!state.clips.some((c) => c.id === state.selectedClip)) {
    state.selectedClip = state.clips.length ? state.clips[0].id : null;
  }
}

window.addEventListener("api-error", (e) => {
  console.error("[api]", e.detail);
});

window.addEventListener("data-changed", async () => {
  state.editing = null;
  state.freshId = null;
  await Promise.all([loadNotes(), loadClips()]);
  if (state.cat !== "all" && state.cat !== "none" && !state.cats.some((c) => c.id === state.cat)) state.cat = "all";
  render();
});

$("tabNotes").onclick = () => { state.tab = "notes"; render(); };
$("tabClips").onclick = () => { state.tab = "clips"; render(); };
$("search").oninput = (e) => { state.query = e.target.value; render(); };
$("quickAdd").onclick = openModal;
$("backupBtn").onclick = openBackup;
document.addEventListener("click", (e) => {
  if (!e.target.closest("#catWrap")) $("catMenu").classList.remove("show");
  if (!e.target.closest("#sortWrap")) $("sortMenu").classList.remove("show");
});

async function boot() {
  bootTheme();
  await Promise.all([loadNotes(), loadClips(), bootStatus()]);
  render();
  if (globalThis.__TAURI__) {
    globalThis.__TAURI__.event.listen("clips-changed", () => { loadClips().then(render); });
    globalThis.__TAURI__.event.listen("open-clips", () => { state.tab = "clips"; render(); });
  }
  window.addEventListener("focus", () => {
    if (state.editing || state.zoomEdit) return;
    Promise.all([loadNotes(), loadClips()]).then(render);
  });
}

boot();
