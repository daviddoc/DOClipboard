// DOClipboard — interfaz de la fase 0.
"use strict";

const tauri = window.__TAURI__;
const call = (cmd, args) => (tauri ? tauri.core.invoke(cmd, args) : Promise.resolve(null));
const listen = (ev, fn) => tauri && tauri.event.listen(ev, (e) => fn(e.payload));

const $q = document.getElementById("q");
const $list = document.getElementById("list");
const $preview = document.getElementById("preview");
const $count = document.getElementById("count");
const $state = document.getElementById("state");
const $hint = document.getElementById("hint");

let items = [];        // historial completo, el más reciente primero
let view = [];         // items que cumplen la búsqueda, con su puntuación
let active = 0;        // posición del item activo en `view`
let picked = [];       // ids marcados, en orden de pegado
let anchor = null;     // id desde el que se amplía la selección con Mayús
let status = { capture_error: null, layer_shell: false, portal: "pendiente" };
let openMs = null;
let lastError = null;

/* ---------- Búsqueda difusa ---------- */

const fold = (s) => s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();

// Puntúa una subsecuencia: más si las letras van seguidas o empiezan palabra.
function score(hay, needle) {
  let s = 0, run = 0, from = 0;
  for (const ch of needle) {
    const i = hay.indexOf(ch, from);
    if (i < 0) return 0;
    run = i === from ? run + 1 : 0;
    const wordStart = i === 0 || /[\s\-_/.,:;([]/.test(hay[i - 1]);
    s += 1 + run * 2 + (wordStart ? 3 : 0);
    from = i + 1;
  }
  return s;
}

function searchText(it) {
  if (!it._hay) it._hay = fold(it.kind === "image" ? "imagen" : it.text.slice(0, 4000));
  return it._hay;
}

function filter() {
  const terms = fold($q.value.trim()).split(/\s+/).filter(Boolean);
  if (!terms.length) {
    view = items.map((it) => ({ it, s: 0 }));
  } else {
    view = [];
    for (const it of items) {
      const hay = searchText(it);
      let total = 0;
      for (const t of terms) {
        const s = score(hay, t);
        if (!s) { total = 0; break; }
        total += s;
      }
      if (total) view.push({ it, s: total });
    }
    view.sort((a, b) => b.s - a.s); // estable: a igual puntuación, el más reciente
  }
  active = Math.min(active, Math.max(view.length - 1, 0));
}

/* ---------- Pintado ---------- */

const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

function size(n) {
  if (n < 1024) return `${n} B`;
  if (n < 1048576) return `${Math.round(n / 1024)} KB`;
  return `${(n / 1048576).toFixed(1)} MB`;
}

function rowHtml(it, i) {
  const n = picked.indexOf(it.id);
  const cls = [i === active ? "activo" : "", n >= 0 ? "marcado" : ""].join(" ");
  const orden = `<span class="orden">${n >= 0 ? n + 1 : ""}</span>`;
  if (it.kind === "image") {
    return `<li class="${cls}" data-i="${i}" role="option">${orden}<img class="mini" src="${it.image}" alt="">` +
      `<span class="texto">Imagen</span><span class="meta">${size(it.bytes)}</span></li>`;
  }
  const lines = it.text.split("\n");
  const first = lines.find((l) => l.trim()) || "";
  const extra = lines.length > 1 ? `+${lines.length - 1} líneas` : "";
  return `<li class="${cls}" data-i="${i}" role="option">${orden}` +
    `<span class="texto">${esc(first.trim().slice(0, 300))}</span><span class="meta">${extra}</span></li>`;
}

function render() {
  if (!view.length) {
    $list.innerHTML = `<li class="vacio">${items.length ? "Nada coincide con la búsqueda." : "Copia algo y aparecerá aquí."}</li>`;
  } else {
    $list.innerHTML = view.map((v, i) => rowHtml(v.it, i)).join("");
    $list.children[active]?.scrollIntoView({ block: "nearest" });
  }
  $count.textContent = picked.length ? `${picked.length} marcados` : `${view.length}`;
  renderPreview();
  renderFooter();
}

function renderPreview() {
  if ($preview.hidden) return;
  const it = view[active]?.it;
  if (!it) { $preview.textContent = ""; return; }
  if (it.kind === "image") {
    $preview.innerHTML = `<img src="${it.image}" alt="Vista previa de la imagen">`;
  } else {
    $preview.textContent = it.text;
  }
}

function renderFooter() {
  const parts = [];
  if (lastError) parts.push(`<span class="mal">${esc(String(lastError))}</span>`);
  if (status.capture_error) parts.push(`<span class="mal">Captura: ${esc(status.capture_error)}</span>`);
  if (status.portal === "pendiente") parts.push("Pegado: esperando permiso");
  else if (status.portal !== "ok") parts.push(`<span class="mal">Pegado: ${esc(status.portal)}</span> <kbd>Ctrl R</kbd> reintentar`);
  if (!status.layer_shell) parts.push(`<span class="mal">Sin layer-shell</span>`);
  if (openMs !== null) parts.push(`Abierta en ${openMs} ms`);
  $state.innerHTML = parts.join("   ");

  $hint.innerHTML = picked.length
    ? "<kbd>Ctrl Enter</kbd> líneas   <kbd>Alt Enter</kbd> tabulador   <kbd>Alt Mayús Enter</kbd> formulario"
    : "<kbd>Enter</kbd> pegar   <kbd>Ctrl Espacio</kbd> marcar   <kbd>Tab</kbd> vista previa";
}

/* ---------- Acciones ---------- */

const activeId = () => view[active]?.it.id;

function move(delta, extend) {
  if (!view.length) return;
  if (extend) {
    if (anchor === null) anchor = activeId();
    if (!picked.includes(activeId())) picked.push(activeId());
  } else {
    anchor = null;
  }
  active = Math.max(0, Math.min(view.length - 1, active + delta));
  if (extend && !picked.includes(activeId())) picked.push(activeId());
  render();
}

function toggleMark() {
  const id = activeId();
  if (id === undefined) return;
  const i = picked.indexOf(id);
  if (i >= 0) picked.splice(i, 1); else picked.push(id);
  anchor = null;
  render();
}

function reset() {
  picked = [];
  anchor = null;
  $q.value = "";
  active = 0;
  filter();
  render();
}

async function paste(mode) {
  const ids = mode === "uno" ? [activeId()] : (picked.length ? [...picked] : [activeId()]);
  if (ids[0] === undefined) return;
  lastError = null;
  try {
    await call("paste", { ids, mode });
    reset();
  } catch (e) {
    lastError = e; // la ventana ya está oculta: se verá al volver a abrirla
    renderFooter();
  }
}

/* ---------- Teclado ---------- */

document.addEventListener("keydown", (e) => {
  const k = e.key;
  if (k === "ArrowDown" || k === "ArrowUp") {
    if (e.ctrlKey) return; // reordenar: fase 2
    e.preventDefault();
    move(k === "ArrowDown" ? 1 : -1, e.shiftKey);
  } else if (k === "PageDown" || k === "PageUp") {
    e.preventDefault();
    move(k === "PageDown" ? 8 : -8, e.shiftKey);
  } else if (e.ctrlKey && (k === "Home" || k === "End")) {
    e.preventDefault();
    move(k === "End" ? view.length : -view.length, false);
  } else if (e.ctrlKey && e.code === "Space") {
    e.preventDefault();
    toggleMark();
  } else if (k === "Enter") {
    e.preventDefault();
    if (e.altKey && e.shiftKey) paste("form");
    else if (e.altKey) paste("tab");
    else if (e.ctrlKey) paste("lineas");
    else paste("uno");
  } else if (k === "Tab") {
    e.preventDefault();
    $preview.hidden = !$preview.hidden;
    renderPreview();
  } else if (e.ctrlKey && (k === "r" || k === "R")) {
    e.preventDefault();
    status.portal = "pendiente";
    renderFooter();
    call("connect_portal").catch(() => {});
  } else if (k === "Escape") {
    e.preventDefault();
    if (picked.length) { picked = []; anchor = null; render(); }
    else if ($q.value) { $q.value = ""; filter(); render(); }
    else call("hide");
  }
});

$q.addEventListener("input", () => { active = 0; filter(); render(); });

/* ---------- Ratón ---------- */

$list.addEventListener("mousedown", (e) => {
  const li = e.target.closest("li[data-i]");
  if (!li) return;
  e.preventDefault(); // no quitar el foco al buscador
  active = Number(li.dataset.i);
  if (e.ctrlKey) toggleMark(); else render();
});

$list.addEventListener("dblclick", (e) => {
  if (e.target.closest("li[data-i]")) paste("uno");
});

/* ---------- Eventos del núcleo ---------- */

listen("clip", (clip) => {
  const keep = activeId();
  items = items.filter((it) => it.id !== clip.id);
  items.unshift(clip);
  filter();
  const i = view.findIndex((v) => v.it.id === keep);
  active = i >= 0 && keep !== clip.id ? i : 0;
  render();
});

listen("status", (s) => { status = s; renderFooter(); });

listen("shown", (t) => {
  $q.focus();
  $q.select();
  requestAnimationFrame(() => {
    openMs = Math.max(0, Date.now() - t);
    renderFooter();
  });
});

window.addEventListener("focus", () => $q.focus());

(async () => {
  items = (await call("history_list")) || [];
  status = (await call("status")) || status;
  filter();
  render();
  $q.focus();
})();
