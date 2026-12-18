// DOClipboard — interfaz.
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

let items = [];        // historial, el usado más recientemente primero
let view = [];         // lo que se muestra: { it, s }
let active = 0;        // posición del item activo en `view`
let picked = [];       // ids marcados, en orden de pegado
let anchor = null;
let terms = [];        // términos de búsqueda ya normalizados
let status = { capture_error: null, layer_shell: false, portal: "pendiente" };
let openMs = null;
let lastError = null;
const fullCache = new Map(); // id → { text, image }

/* ---------- Búsqueda difusa ---------- */

// Minúsculas y sin tildes, carácter a carácter (misma longitud que el original).
const foldChar = (c) => c.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase().charAt(0) || c;
const fold = (s) => Array.from(s, foldChar).join("");

function score(hay, needle) {
  const exact = hay.indexOf(needle);
  if (exact >= 0) {
    const wordStart = exact === 0 || /[\s\-_/.,:;([@]/.test(hay[exact - 1]);
    return 100 + needle.length * 4 + (wordStart ? 20 : 0) + (exact === 0 ? 10 : 0) - Math.min(exact, 50) / 10;
  }
  let s = 0, run = 0, from = 0;
  for (const ch of needle) {
    const i = hay.indexOf(ch, from);
    if (i < 0) return 0;
    run = i === from ? run + 1 : 0;
    const wordStart = i === 0 || /[\s\-_/.,:;([@]/.test(hay[i - 1]);
    s += 1 + run * 2 + (wordStart ? 3 : 0);
    from = i + 1;
  }
  return s;
}

function hayOf(it) {
  if (it._hay === undefined) {
    it._hay = fold(it.kind === "image" ? "imagen" : (it.text || ""));
  }
  return it._hay;
}

function filter() {
  terms = fold($q.value.trim()).split(/\s+/).filter(Boolean);
  if (!terms.length) {
    // Sin búsqueda: primero los fijados, luego el resto, por uso.
    view = [...items.filter((it) => it.pinned), ...items.filter((it) => !it.pinned)].map((it) => ({ it, s: 0 }));
  } else {
    view = [];
    for (const it of items) {
      const hay = hayOf(it);
      let total = 0;
      for (const t of terms) {
        const s = score(hay, t);
        if (!s) { total = 0; break; }
        total += s;
      }
      if (total) view.push({ it, s: total + (it.pinned ? 5 : 0) });
    }
    view.sort((a, b) => b.s - a.s);
  }
  active = Math.min(active, Math.max(view.length - 1, 0));
}

/* ---------- Pintado ---------- */

const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

// Marca en `line` las letras que coinciden con la búsqueda.
function highlight(line) {
  if (!terms.length) return esc(line);
  const chars = Array.from(line);
  const folded = chars.map(foldChar).join("");
  const hit = new Array(chars.length).fill(false);
  for (const t of terms) {
    const i = folded.indexOf(t);
    if (i >= 0) {
      for (let k = i; k < i + t.length; k++) hit[k] = true;
      continue;
    }
    let from = 0;
    const pos = [];
    for (const ch of t) {
      const j = folded.indexOf(ch, from);
      if (j < 0) { pos.length = 0; break; }
      pos.push(j);
      from = j + 1;
    }
    pos.forEach((j) => (hit[j] = true));
  }
  let out = "", open = false;
  chars.forEach((c, i) => {
    if (hit[i] !== open) { out += hit[i] ? "<mark>" : "</mark>"; open = hit[i]; }
    out += esc(c);
  });
  return open ? out + "</mark>" : out;
}

function size(n) {
  if (n < 1024) return `${n} B`;
  if (n < 1048576) return `${Math.round(n / 1024)} KB`;
  return `${(n / 1048576).toFixed(1)} MB`;
}

const PIN = '<svg class="pin" viewBox="0 0 16 16" aria-label="Fijado"><path d="M10 1.5 14.5 6l-1.4.6-2.6 2.6.4 3.3-1.2 1.2L7 10.9l-3.6 3.6-.9-.9L6.1 10 3.3 7.3l1.2-1.2 3.3.4 2.6-2.6z"/></svg>';

function rowHtml(it, i) {
  const n = picked.indexOf(it.id);
  const cls = [i === active ? "activo" : "", n >= 0 ? "marcado" : ""].join(" ");
  const orden = `<span class="orden">${n >= 0 ? n + 1 : ""}</span>`;
  const pin = it.pinned ? PIN : "";
  if (it.kind === "image") {
    const dims = it.width ? `${it.width}×${it.height}` : "";
    return `<li class="${cls}" data-i="${i}" role="option">${orden}` +
      (it.thumb ? `<img class="mini" src="${it.thumb}" alt="">` : "") +
      `<span class="texto">Imagen <span class="tenue">${dims}</span></span>` +
      `<span class="meta">${size(it.size)}</span>${pin}</li>`;
  }
  const text = it.text || "";
  const lines = text.split("\n");
  // Con búsqueda, se muestra la línea donde está la coincidencia.
  const hitLine = terms.length ? lines.find((l) => fold(l).includes(terms[0])) : null;
  const first = (hitLine || lines.find((l) => l.trim()) || "").trim().slice(0, 300);
  const extra = lines.length > 1 ? `+${lines.length - 1}${it.more ? "…" : ""} líneas` : "";
  return `<li class="${cls}" data-i="${i}" role="option">${orden}` +
    `<span class="texto">${highlight(first)}</span><span class="meta">${extra}</span>${pin}</li>`;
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

async function renderPreview() {
  if ($preview.hidden) return;
  const it = view[active]?.it;
  if (!it) { $preview.innerHTML = ""; return; }
  const info = [];
  if (it.kind === "image") info.push(`${it.width}×${it.height}`, size(it.size));
  else {
    const chars = (it.text || "").length + it.more;
    info.push(`${chars.toLocaleString("es")} caracteres`);
    if (it.kind === "html") info.push("con formato");
  }
  if (it.pinned) info.push("fijado");
  const head = `<div class="info">${info.join(", ")}</div>`;

  if (it.kind === "image" || it.more) {
    $preview.innerHTML = head + (it.kind === "image" && it.thumb ? `<img src="${it.thumb}" alt="">` : `<div class="cuerpo">${esc(it.text || "")}</div>`);
    let full = fullCache.get(it.id);
    if (!full) {
      full = await call("item_full", { id: it.id });
      if (full) fullCache.set(it.id, full);
      if (fullCache.size > 20) fullCache.delete(fullCache.keys().next().value);
    }
    if (!full || view[active]?.it.id !== it.id) return; // el usuario ya se movió
    $preview.innerHTML = head + (full.image
      ? `<img src="${full.image}" alt="Vista previa de la imagen">`
      : `<div class="cuerpo">${esc(full.text || "")}</div>`);
  } else {
    $preview.innerHTML = head + `<div class="cuerpo">${esc(it.text || "")}</div>`;
  }
}

const HINTS_NORMAL = [
  ["Enter", "pegar"], ["Mayús Enter", "sin formato"], ["Ctrl Espacio", "marcar"], ["Ctrl P", "fijar"], ["Tab", "vista previa"],
];
const HINTS_MARCADOS = [
  ["Ctrl Enter", "líneas"], ["Alt Enter", "seguido"], ["Ctrl Mayús Enter", "párrafos"], ["Alt Mayús Enter", "formulario"],
];

function renderFooter() {
  const parts = [];
  if (lastError) parts.push(`<span class="mal">${esc(String(lastError))}</span>`);
  if (status.capture_error) parts.push(`<span class="mal">Captura: ${esc(status.capture_error)}</span>`);
  if (status.portal === "pendiente") parts.push("Pegado: esperando permiso");
  else if (status.portal !== "ok") parts.push(`<span class="mal">Pegado: ${esc(status.portal)}</span>  <kbd>Ctrl R</kbd> reintentar`);
  if (!status.layer_shell) parts.push(`<span class="mal">Sin layer-shell</span>`);
  $state.innerHTML = parts.join("   ");
  const hints = picked.length ? HINTS_MARCADOS : (parts.length ? HINTS_NORMAL.slice(0, 3) : HINTS_NORMAL);
  $hint.innerHTML = hints.map(([k, a]) => `<kbd>${k}</kbd> ${a}`).join("   ");
  $hint.title = openMs !== null ? `Abierta en ${openMs} ms` : "";
}

/* ---------- Acciones ---------- */

const activeItem = () => view[active]?.it;

function move(delta, extend) {
  if (!view.length) return;
  const id = activeItem().id;
  if (extend) {
    if (anchor === null) anchor = id;
    if (!picked.includes(id)) picked.push(id);
  } else {
    anchor = null;
  }
  active = Math.max(0, Math.min(view.length - 1, active + delta));
  if (extend && !picked.includes(activeItem().id)) picked.push(activeItem().id);
  render();
}

function toggleMark() {
  const it = activeItem();
  if (!it) return;
  const i = picked.indexOf(it.id);
  if (i >= 0) picked.splice(i, 1); else picked.push(it.id);
  anchor = null;
  render();
}

function upsert(clip) {
  const keep = activeItem()?.id;
  const old = items.findIndex((it) => it.id === clip.id);
  if (old >= 0) items.splice(old, 1);
  fullCache.delete(clip.id);
  // Insertar en su sitio por fecha de uso (normalmente, el primero).
  const at = items.findIndex((it) => it.used <= clip.used);
  items.splice(at < 0 ? items.length : at, 0, clip);
  filter();
  const i = view.findIndex((v) => v.it.id === keep);
  active = i >= 0 ? i : 0;
  render();
}

function removeIds(ids) {
  const gone = new Set(ids);
  items = items.filter((it) => !gone.has(it.id));
  picked = picked.filter((id) => !gone.has(id));
  ids.forEach((id) => fullCache.delete(id));
  filter();
  render();
}

async function togglePin() {
  const it = activeItem();
  if (!it) return;
  const v = await call("set_pinned", { id: it.id, pinned: !it.pinned });
  if (v) {
    Object.assign(it, { pinned: v.pinned });
    filter();
    active = Math.max(0, view.findIndex((x) => x.it.id === it.id));
    render();
  }
}

async function deleteActive() {
  const it = activeItem();
  if (!it) return;
  await call("delete_item", { id: it.id });
  removeIds([it.id]);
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
  const it = activeItem();
  if (!it) return;
  const multi = ["lineas", "seguido", "parrafos", "form"].includes(mode);
  const ids = multi && picked.length ? [...picked] : [it.id];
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
  const ctrl = e.ctrlKey, alt = e.altKey, shift = e.shiftKey;

  if (k === "ArrowDown" || k === "ArrowUp") {
    if (ctrl) return; // reordenar: fase 2
    e.preventDefault();
    move(k === "ArrowDown" ? 1 : -1, shift);
  } else if (k === "PageDown" || k === "PageUp") {
    e.preventDefault();
    move(k === "PageDown" ? 8 : -8, shift);
  } else if (ctrl && (k === "Home" || k === "End")) {
    e.preventDefault();
    move(k === "End" ? view.length : -view.length, false);
  } else if (ctrl && e.code === "Space") {
    e.preventDefault();
    toggleMark();
  } else if (k === "Enter") {
    e.preventDefault();
    if (alt && shift) paste("form");
    else if (ctrl && shift) paste("parrafos");
    else if (alt) paste("seguido");
    else if (ctrl) paste("lineas");
    else if (shift) paste("plano");
    else paste("uno");
  } else if (k === "Tab") {
    e.preventDefault();
    $preview.hidden = !$preview.hidden;
    renderPreview();
  } else if (ctrl && e.code === "KeyP") {
    e.preventDefault();
    togglePin();
  } else if (ctrl && e.code === "KeyQ") {
    e.preventDefault();
    call("quit");
  } else if (ctrl && e.code === "KeyR") {
    e.preventDefault();
    status.portal = "pendiente";
    renderFooter();
    call("connect_portal").catch(() => {});
  } else if (k === "Delete" && ($q.selectionStart === $q.value.length || shift)) {
    // Supr borra el item si no queda texto por borrar a la derecha del cursor.
    e.preventDefault();
    deleteActive();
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

listen("clip", upsert);
listen("removed", removeIds);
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
