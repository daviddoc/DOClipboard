// DOClipboard — interfaz.
"use strict";

const tauri = window.__TAURI__;
const call = (cmd, args) => (tauri ? tauri.core.invoke(cmd, args) : Promise.resolve(null));
const listen = (ev, fn) => tauri && tauri.event.listen(ev, (e) => fn(e.payload));
const $ = (id) => document.getElementById(id);

const $q = $("q"), $list = $("list"), $preview = $("preview"), $count = $("count");
const $state = $("state"), $hint = $("hint"), $ajustes = $("ajustes"), $form = $("form-ajustes");
const $gear = $("engranaje"), $menu = $("menu"), $guardado = $("guardado"), $ambito = $("ambito");

/* ---------- Estado ---------- */

let hist = [];                                   // historial (vistas de Rust)
let lib = { items: [], cats: [], carpeta: "", avisos: [], importado: null };
let doc = { items: [], estado: "", carpeta: "" };
let all = [];                                    // todo, normalizado
let view = [];                                   // lo que se ve: [{ it, s }]
let active = 0;
let picked = [];                                 // claves marcadas, en orden de pegado
let anchor = null;
let navegando = false;                           // tras moverse con flechas, Espacio marca
let scope = "todo";                              // ámbito elegido
let effScope = "todo";                           // ámbito efectivo (con prefijo)
let terms = [];
let status = { capture_error: null, layer_shell: false, portal: "pendiente" };
let settings = null;
let lastError = null;
let flashMsg = null, flashTimer = null;
let confirmDel = null;                           // { key, until } para categorías protegidas
let ficha = null;                                // { key, idx, picked: [] }
let editing = null;                              // clave del item en edición
let menuMode = null;                             // "menu" | "picker" | "scopes"
let menuItems = [], menuActive = 0, pickerKeys = [];
const fullCache = new Map();

const DOC_CATS = { etiquetas: { name: "Etiquetas", icon: "#" }, snippets: { name: "Snippets", icon: "/" }, personas: { name: "Personas", icon: "@" } };
const PREFIX = { "#": "etiquetas", "/": "snippets", "@": "personas", ":": "emojis", ";": "simbolos" };
// Emojis y símbolos (caracteres.js): no son items, se buscan en sus propios datos.
const CHAR_SCOPES = { emojis: { name: "Emojis", icon: ":" }, simbolos: { name: "Símbolos", icon: ";" } };
const esCaracteres = (sc) => sc in CHAR_SCOPES;
let queryText = "";                              // lo buscado, sin el prefijo

/* ---------- Utilidades ---------- */

// esc, foldChar, fold y score están en busqueda.js (compartido con Android).

function size(n) {
  if (n < 1024) return `${n} B`;
  if (n < 1048576) return `${Math.round(n / 1024)} KB`;
  return `${(n / 1048576).toFixed(1)} MB`;
}

function today() {
  const d = new Date(), p = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

function flash(msg, ms = 3500) {
  flashMsg = msg;
  clearTimeout(flashTimer);
  flashTimer = setTimeout(() => { flashMsg = null; renderFooter(); }, ms);
  renderFooter();
}

const catName = (id) => lib.cats.find((c) => c.id === id)?.nombre || null;
const catOf = (it) => (it.src === "b" ? lib.cats.find((c) => c.id === it.cat) : null);

/* ---------- Datos ---------- */

function rebuild() {
  const keep = activeItem()?.key;
  const libHashes = new Set(lib.items.map((i) => i.hash));
  all = [
    ...lib.items.map((i) => ({ ...i, key: `b:${i.id}`, src: "b", catName: catName(i.cat) })),
    ...doc.items.map((d) => ({
      key: d.key, src: "d", kind: d.cat, cat: d.cat, catName: DOC_CATS[d.cat].name,
      title: d.title, text: d.text, insert: d.insert, detail: d.detail, fields: d.fields, more: 0,
    })),
    // Lo que ya está en la biblioteca no se repite desde el historial.
    ...hist.filter((h) => !libHashes.has(h.hash)).map((h) => ({ ...h, key: `h:${h.id}`, src: "h", pinned: false })),
  ];
  const known = new Set(all.map((i) => i.key));
  picked = picked.filter((k) => known.has(k));
  filter();
  const i = keep ? view.findIndex((v) => v.it.key === keep) : -1;
  active = i >= 0 ? i : Math.min(active, Math.max(view.length - 1, 0));
}

function scopes() {
  const out = [
    { id: "todo", name: "Todo" },
    { id: "historial", name: "Historial" },
    { id: "biblioteca", name: "Biblioteca" },
    ...lib.cats.map((c) => ({ id: `cat:${c.id}`, name: c.nombre, prot: c.protegida })),
  ];
  if (lib.items.some((i) => !i.cat)) out.push({ id: "sin", name: "Sin categoría" });
  for (const [id, c] of Object.entries(DOC_CATS)) {
    if (doc.items.some((d) => d.cat === id)) out.push({ id, name: c.name, icon: c.icon });
  }
  for (const [id, c] of Object.entries(CHAR_SCOPES)) out.push({ id, name: c.name, icon: c.icon });
  return out;
}

const scopeName = (id) => scopes().find((s) => s.id === id)?.name || DOC_CATS[id]?.name || CHAR_SCOPES[id]?.name || "Todo";

function inScope(it, sc) {
  switch (sc) {
    case "todo": return true;
    case "historial": return it.src === "h";
    case "biblioteca": return it.src !== "h";
    case "sin": return it.src === "b" && !it.cat;
    default:
      if (sc.startsWith("cat:")) return it.src === "b" && it.cat === sc.slice(4);
      return it.src === "d" && it.cat === sc;
  }
}

/* ---------- Búsqueda difusa (score en busqueda.js) ---------- */

function hayOf(it) {
  if (it._hay === undefined) {
    const parts = [it.title, it.kind === "image" ? "imagen" : it.text, it.detail, it.catName];
    if (it.fields) parts.push(...it.fields.map((f) => f[1]));
    it._hay = fold(parts.filter(Boolean).join("\n"));
  }
  return it._hay;
}

function parseQuery() {
  const raw = $q.value;
  let text = raw;
  effScope = scope;
  if (raw.startsWith(" ")) {
    text = raw.trimStart(); // espacio delante: el símbolo se busca tal cual
  } else if (PREFIX[raw[0]]) {
    effScope = PREFIX[raw[0]];
    text = raw.slice(1);
  }
  queryText = text;
  terms = fold(text.trim()).split(/\s+/).filter(Boolean);
}

const byOrder = (f) => (a, b) => (a[f] ?? 0) - (b[f] ?? 0);

function filter() {
  parseQuery();
  if (esCaracteres(effScope)) return filterCaracteres();
  const pool = all.filter((it) => inScope(it, effScope));
  if (!terms.length) {
    if (effScope === "todo") {
      // Al abrir: los fijados y después el historial.
      const pins = pool.filter((i) => i.src === "b" && i.pinned).sort(byOrder("orden_fijado"));
      view = [...pins, ...pool.filter((i) => i.src === "h")].map((it) => ({ it, s: 0 }));
    } else if (effScope === "biblioteca") {
      const catIdx = new Map(lib.cats.map((c, i) => [c.id, i]));
      const own = pool.filter((i) => i.src === "b").sort((a, b) =>
        (catIdx.get(a.cat) ?? -1) - (catIdx.get(b.cat) ?? -1) || a.orden - b.orden);
      view = [...own, ...pool.filter((i) => i.src === "d")].map((it) => ({ it, s: 0 }));
    } else if (effScope === "sin" || effScope.startsWith("cat:")) {
      view = pool.sort(byOrder("orden")).map((it) => ({ it, s: 0 }));
    } else {
      view = pool.map((it) => ({ it, s: 0 }));
    }
  } else {
    view = [];
    for (const it of pool) {
      const hay = hayOf(it);
      let total = 0;
      for (const t of terms) {
        const s = score(hay, t);
        if (!s) { total = 0; break; }
        total += s;
      }
      if (total) view.push({ it, s: total + (it.src !== "h" ? 8 : 0) + (it.pinned ? 5 : 0) });
    }
    view.sort((a, b) => b.s - a.s);
  }
  active = Math.min(active, Math.max(view.length - 1, 0));
}

/* ---------- Pintado ---------- */

function highlight(line) {
  if (!terms.length) return esc(line);
  const chars = Array.from(line);
  const folded = chars.map(foldChar).join("");
  const hit = new Array(chars.length).fill(false);
  for (const t of terms) {
    const i = folded.indexOf(t);
    if (i >= 0) { for (let k = i; k < i + t.length; k++) hit[k] = true; continue; }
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

const PIN = '<svg class="pin" viewBox="0 0 16 16" aria-label="Fijado"><path d="M10 1.5 14.5 6l-1.4.6-2.6 2.6.4 3.3-1.2 1.2L7 10.9l-3.6 3.6-.9-.9L6.1 10 3.3 7.3l1.2-1.2 3.3.4 2.6-2.6z"/></svg>';
const LOCK = '<svg class="candado" viewBox="0 0 16 16" aria-label="Protegida"><path d="M4.5 7V5a3.5 3.5 0 0 1 7 0v2h1v7h-9V7zm1.5 0h4V5a2 2 0 0 0-4 0z"/></svg>';

function firstLine(text) {
  const lines = (text || "").split("\n");
  const hitLine = terms.length ? lines.find((l) => fold(l).includes(terms[0])) : null;
  return { line: (hitLine || lines.find((l) => l.trim()) || "").trim().slice(0, 300), count: lines.length };
}

function rowHtml(it, i) {
  const n = picked.indexOf(it.key);
  const cls = [i === active ? "activo" : "", n >= 0 ? "marcado" : "", it.pinned && settings?.fijados_con_fondo ? "fijado" : ""].join(" ");
  // Una sola columna a la izquierda: el número de orden si está marcado; si no,
  // el pin (fijados) o el icono de la categoría de DOCText.
  const icon = `<span class="icono">${
    n >= 0 ? `<span class="orden">${n + 1}</span>`
      : it.src === "d" ? `<span aria-hidden="true">${DOC_CATS[it.cat].icon}</span>`
      : it.pinned ? PIN : ""}</span>`;
  const showCat = it.src === "b" && it.catName && !effScope.startsWith("cat:");
  let body, meta = "";

  if (it.kind === "image") {
    const dims = it.width ? `${it.width}×${it.height}` : "";
    body = (it.thumb ? `<img class="mini" src="${it.thumb}" alt="">` : "") +
      `<span class="texto">${it.title ? highlight(it.title) : "Imagen"} <span class="tenue">${dims}</span></span>`;
    meta = showCat ? esc(it.catName) : size(it.size);
  } else if (it.src === "d" && it.cat === "personas") {
    body = `<span class="texto">${highlight(it.title)}${it.detail ? ` <span class="tenue">${highlight(it.detail)}</span>` : ""}</span>`;
  } else if (it.title) {
    const { line } = firstLine(it.text);
    body = `<span class="texto"><span class="titulo">${highlight(it.title)}</span> <span class="tenue">${highlight(line)}</span></span>`;
    if (showCat) meta = esc(it.catName);
  } else {
    const { line, count } = firstLine(it.text);
    body = `<span class="texto">${highlight(line)}</span>`;
    meta = showCat ? esc(it.catName) : count > 1 ? `+${count - 1}${it.more ? "…" : ""} líneas` : "";
  }
  return `<li class="${cls}" data-i="${i}" role="option">${icon}${body}<span class="meta">${meta}</span></li>`;
}

function render() {
  if (esCaracteres(effScope)) return renderCaracteres();
  $list.classList.remove("rejilla");
  if (!view.length) {
    let msg;
    if (terms.length) msg = "Nada coincide con la búsqueda.";
    else if (effScope === "todo" || effScope === "historial") msg = "Copia algo y aparecerá aquí.";
    else if (DOC_CATS[effScope]) msg = doc.carpeta ? `No hay ${DOC_CATS[effScope].name.toLowerCase()} en DOCText.` : "Indica la carpeta de DOCText en los ajustes (Ctrl+,).";
    else msg = "Esta categoría está vacía. Guarda items aquí con Ctrl+S.";
    $list.innerHTML = `<li class="vacio">${msg}</li>`;
  } else {
    $list.innerHTML = view.map((v, i) => rowHtml(v.it, i)).join("");
    $list.children[active]?.scrollIntoView({ block: "nearest" });
  }
  const sc = scopes().find((s) => s.id === effScope);
  $ambito.innerHTML = `${sc?.icon ? `<span class="icono">${sc.icon}</span>` : ""}${esc(scopeName(effScope))}${sc?.prot ? LOCK : ""}`;
  $ambito.classList.toggle("filtrado", effScope !== "todo");
  $count.textContent = picked.length ? `${picked.length} marcados` : `${view.length}`;
  renderPreview();
  renderFooter();
}

function togglePreview() {
  $preview.hidden = !$preview.hidden;
  renderPreview();
}

async function renderPreview() {
  if ($preview.hidden || editing) return;
  const it = activeItem();
  if (!it) { $preview.innerHTML = ""; return; }

  if (ficha && ficha.key === it.key) return renderFicha(it);

  const info = [];
  if (it.src === "d") info.push(DOC_CATS[it.cat].name, "solo lectura (se cambia en DOCText)");
  else if (it.src === "b") info.push(it.catName || "Biblioteca, sin categoría");
  if (it.kind === "image") info.push(it.width ? `${it.width}×${it.height}` : "imagen", size(it.size));
  else if (it.src !== "d") {
    info.push(`${((it.text || "").length + it.more).toLocaleString("es")} caracteres`);
    if (it.kind === "html") info.push("con formato");
  }
  if (it.pinned) info.push("fijado");
  const head = `<div class="info">${info.map(esc).join(", ")}</div>` + (it.title && it.cat !== "personas" ? `<div class="pv-titulo">${esc(it.title)}</div>` : "");

  if (it.src === "d" && it.cat === "personas") {
    $preview.innerHTML = head + `<div class="cuerpo">${esc(it.fields.map((f) => `${f[0]}: ${f[1]}`).join("\n"))}</div><div class="info">Tab: elegir campos para pegar</div>`;
    return;
  }
  const simple = it.kind !== "image" && !it.more;
  if (simple) {
    $preview.innerHTML = head + `<div class="cuerpo">${esc(it.text || "")}</div>`;
    return;
  }
  $preview.innerHTML = head + (it.thumb ? `<img src="${it.thumb}" alt="">` : `<div class="cuerpo">${esc(it.text || "")}</div>`);
  let full = fullCache.get(it.key);
  if (!full) {
    full = await call("item_full", { key: it.key });
    if (full) fullCache.set(it.key, full);
    if (fullCache.size > 20) fullCache.delete(fullCache.keys().next().value);
  }
  if (!full || activeItem()?.key !== it.key || ficha || editing) return;
  $preview.innerHTML = head + (full.image ? `<img src="${full.image}" alt="Vista previa de la imagen">` : `<div class="cuerpo">${esc(full.text || "")}</div>`);
}

const HINTS = {
  normal: [["Enter", "pegar"], ["Espacio", "marcar"], ["Ctrl S", "guardar"], ["Ctrl K", "órdenes"], ["Mayús Espacio", "vista previa"]],
  persona: [["Enter", "pegar nombre"], ["Tab", "ficha"], ["Espacio", "marcar"]],
  marcados: [["Ctrl Enter", "líneas"], ["Alt Enter", "seguido"], ["Alt Mayús Enter", "formulario"], ["Ctrl K", "órdenes"]],
  ficha: [["Espacio", "marcar campo"], ["Enter", "pegar"], ["Alt Mayús Enter", "formulario"], ["Esc", "volver"]],
  editor: [["Ctrl Enter", "guardar"], ["Esc", "cancelar"]],
  caracter: [["Enter", "pegar"], ["Mayús Enter", "copiar"], ["Espacio", "marcar"], ["Ctrl P", "favorito"]],
  emoji: [["Enter", "pegar"], ["Mayús Enter", "copiar"], ["Tab", "tono"], ["Ctrl P", "favorito"]],
  caracteres_marcados: [["Enter", "pegar marcados"], ["Mayús Enter", "copiar"], ["Esc", "desmarcar"]],
};

function renderFooter() {
  if (!$ajustes.hidden) {
    $state.innerHTML = "";
    $hint.innerHTML = "<kbd>Esc</kbd> volver";
    return;
  }
  const parts = [];
  if (flashMsg) parts.push(`<span class="aviso">${esc(flashMsg)}</span>`);
  else {
    const n = status.actualizacion, msg = status.actualizando;
    if (msg && (msg.startsWith("Descargando") || msg.startsWith("Reiniciando") || msg.startsWith("No se pudo actualizar"))) {
      parts.push(`<span class="${msg.startsWith("No") ? "mal" : "nueva"}">${esc(msg)}</span>`);
    } else if (n) {
      parts.push(`<span class="nueva">Versión ${esc(n.version)} disponible</span> <button type="button" class="actualizar" data-accion="actualizar">Actualizar y reiniciar</button>`);
    }
    if (lastError) parts.push(`<span class="mal">${esc(String(lastError))}</span>`);
    if (status.capture_error) parts.push(`<span class="mal">Captura: ${esc(status.capture_error)}</span>`);
    if (status.atajo_error) parts.push(`<span class="mal">${esc(status.atajo_error)}</span>`);
    if (status.bandeja) parts.push(`<span class="mal">${esc(status.bandeja)}</span>`);
    if (status.portal === "pendiente") parts.push("Pegado: esperando permiso");
    else if (status.portal !== "ok") parts.push(`<span class="mal">Pegado: ${esc(status.portal)}</span>  <kbd>Ctrl R</kbd> reintentar`);
    if (!status.layer_shell) parts.push(`<span class="mal">Sin layer-shell</span>`);
  }
  $state.innerHTML = parts.join("   ");
  const it = activeItem();
  const set = editing ? "editor" : ficha ? "ficha"
    : it?.src === "c" ? (picked.length ? "caracteres_marcados" : it.tonos ? "emoji" : "caracter")
    : picked.length ? "marcados" : it?.cat === "personas" ? "persona" : "normal";
  const hints = parts.length && set === "normal" ? HINTS.normal.slice(0, 3) : HINTS[set];
  $hint.innerHTML = hints.map(([k, a]) => `<kbd>${k}</kbd> ${a}`).join("   ");
}

/* ---------- Acciones sobre items ---------- */

const activeItem = () => view[active]?.it;

/** Cuántas filas caben en la lista (para RePág y AvPág). */
function filasVisibles() {
  const fila = $list.querySelector("li[data-i]")?.offsetHeight || 34;
  return Math.max(1, Math.floor($list.clientHeight / fila) - 1);
}

function move(delta, extend) {
  navegando = true;
  if (!view.length) return;
  const key = activeItem().key;
  if (extend) {
    if (anchor === null) anchor = key;
    if (!picked.includes(key)) picked.push(key);
  } else anchor = null;
  active = Math.max(0, Math.min(view.length - 1, active + delta));
  if (extend && !picked.includes(activeItem().key)) picked.push(activeItem().key);
  render();
}

function toggleMark() {
  const it = activeItem();
  if (!it) return;
  const i = picked.indexOf(it.key);
  if (i >= 0) picked.splice(i, 1); else picked.push(it.key);
  anchor = null;
  render();
}

function reset() {
  picked = [];
  anchor = null;
  ficha = null;
  $q.value = "";
  active = 0;
  filter();
  render();
}

async function paste(mode, refs) {
  const it = activeItem();
  if (!refs) {
    if (!it) return;
    const multi = ["lineas", "seguido", "parrafos", "form"].includes(mode);
    refs = (multi && picked.length ? picked : [it.key]).map((key) => ({ key }));
  }
  lastError = null;
  try {
    await call("paste", { refs, mode, hoy: today() });
    reset();
  } catch (e) {
    lastError = e; // la ventana ya está oculta: se verá al volver a abrirla
    renderFooter();
  }
}

// Enter normal: con formato salvo que los ajustes digan lo contrario.
function pasteMain(invert) {
  const plain = Boolean(settings?.sin_formato_por_defecto) !== Boolean(invert);
  const it = activeItem();
  paste(plain && it?.kind !== "image" ? "plano" : "uno");
}

async function run(cmd, args) {
  try {
    await call(cmd, args);
    return true;
  } catch (e) {
    flash(String(e));
    return false;
  }
}

async function togglePin() {
  const it = activeItem();
  if (!it) return;
  if (it.src === "d") return flash("Este item se cambia en DOCText.");
  if (await run("pin", { key: it.key })) flash(it.pinned ? "Soltado." : it.src === "h" ? "Guardado en la biblioteca y fijado." : "Fijado.");
}

async function deleteActive() {
  // Con items marcados, Supr borra todos los marcados; si no, el activo.
  const keys = picked.length ? [...picked] : activeItem() ? [activeItem().key] : [];
  const items = keys.map((k) => all.find((i) => i.key === k)).filter(Boolean);
  if (!items.length) return;
  // Ni los de DOCText ni los fijados se borran con Supr.
  const borrables = items.filter((it) => it.src !== "d" && !it.pinned);
  const saltados = items.length - borrables.length;
  if (!borrables.length) {
    if (items.length === 1 && items[0].src === "d") return flash("Este item se borra en DOCText.");
    if (items.length === 1) return flash("Está fijado: suéltalo con Ctrl P si quieres borrarlo.");
    return flash("Los marcados son fijados o de DOCText: no se borran con Supr.");
  }
  const protegidas = [...new Set(borrables.map(catOf).filter((c) => c?.protegida).map((c) => c.nombre))];
  const firma = borrables.map((it) => it.key).join("|");
  if (protegidas.length && !(confirmDel?.key === firma && Date.now() < confirmDel.until)) {
    confirmDel = { key: firma, until: Date.now() + 3000 };
    return flash(`${protegidas.map((n) => `«${n}»`).join(", ")} ${protegidas.length > 1 ? "están protegidas" : "está protegida"}: pulsa Supr otra vez para borrar.`);
  }
  confirmDel = null;
  // Respuesta inmediata en la lista; Rust confirma con sus eventos.
  const fuera = new Set(borrables.map((it) => it.key));
  hist = hist.filter((h) => !fuera.has(`h:${h.id}`));
  lib.items = lib.items.filter((b) => !fuera.has(`b:${b.id}`));
  picked = picked.filter((k) => !fuera.has(k));
  if (!picked.length) anchor = null;
  rebuild();
  render();
  if (borrables.length > 1 || saltados) {
    const extra = saltados === 1 ? " (1 fijado o de DOCText no se ha tocado)" : saltados ? ` (${saltados} fijados o de DOCText no se han tocado)` : "";
    flash(`Borrados ${borrables.length}${extra}.`);
  }
  run("delete_many", { keys: [...fuera] });
}

/* Ctrl+↑/↓: solo donde el orden es manual. */
function reorderActive(dir) {
  const it = activeItem();
  if (!it || terms.length) return flash("Para reordenar, borra la búsqueda.");
  let field, list;
  if ((effScope === "sin" || effScope.startsWith("cat:")) && it.src === "b") {
    field = "orden";
    list = view.map((v) => v.it);
  } else if (effScope === "todo" && it.src === "b" && it.pinned) {
    field = "orden_fijado";
    list = view.map((v) => v.it).filter((x) => x.src === "b" && x.pinned);
  } else {
    return flash("Se reordena dentro de una categoría (Ctrl+Tab) o entre los fijados.");
  }
  const i = list.findIndex((x) => x.key === it.key);
  const j = i + dir;
  if (j < 0 || j >= list.length) return;
  const far = list[j + dir];
  const value = far ? (list[j][field] + far[field]) / 2 : list[j][field] + dir;
  const src = lib.items.find((b) => `b:${b.id}` === it.key);
  if (src) src[field] = value;
  rebuild();
  render();
  run("reorder", { id: it.id, campo: field, valor: value });
}

/* ---------- Ámbitos ---------- */

function setScope(id) {
  scope = id;
  if (PREFIX[$q.value[0]]) $q.value = $q.value.slice(1);
  active = 0;
  ficha = null;
  filter();
  render();
}

function cycleScope(dir) {
  const list = scopes();
  const i = Math.max(0, list.findIndex((s) => s.id === effScope));
  setScope(list[(i + dir + list.length) % list.length].id);
}

/* ---------- Ficha de persona ---------- */

function openFicha() {
  const it = activeItem();
  if (!it || it.cat !== "personas" || it.src !== "d") return false;
  ficha = { key: it.key, idx: 0, picked: [], hadPreview: !$preview.hidden };
  $preview.hidden = false;
  render();
  return true;
}

function closeFicha() {
  if (!ficha) return;
  $preview.hidden = !ficha.hadPreview;
  ficha = null;
  render();
}

function renderFicha(it) {
  const rows = it.fields.map(([k, v], i) => {
    const n = ficha.picked.indexOf(i);
    return `<li class="${i === ficha.idx ? "activo" : ""} ${n >= 0 ? "marcado" : ""}" data-f="${i}">` +
      `<span class="orden">${n >= 0 ? n + 1 : ""}</span><span class="campo-k">${esc(k)}</span><span class="campo-v">${esc(v)}</span></li>`;
  }).join("");
  $preview.innerHTML = `<div class="pv-titulo">${esc(it.title)}</div><ul class="ficha">${rows}</ul>`;
}

function fichaPaste(mode) {
  const it = activeItem();
  const idx = ficha.picked.length ? ficha.picked : [ficha.idx];
  const refs = idx.map((i) => ({ text: it.fields[i][1] }));
  paste(mode === "uno" && refs.length > 1 ? "lineas" : mode, refs);
}

function fichaKey(e) {
  const it = activeItem();
  const k = e.key;
  if (k === "ArrowDown" || k === "ArrowUp") {
    ficha.idx = Math.max(0, Math.min(it.fields.length - 1, ficha.idx + (k === "ArrowDown" ? 1 : -1)));
  } else if (k === " " || (e.ctrlKey && e.code === "Space")) {
    const n = ficha.picked.indexOf(ficha.idx);
    if (n >= 0) ficha.picked.splice(n, 1); else ficha.picked.push(ficha.idx);
  } else if (k === "Enter") {
    if (e.altKey && e.shiftKey) fichaPaste("form");
    else if (e.ctrlKey && e.shiftKey) fichaPaste("parrafos");
    else if (e.altKey) fichaPaste("seguido");
    else if (e.ctrlKey) fichaPaste("lineas");
    else fichaPaste("uno");
    return;
  } else if (k === "Escape" || k === "Tab") {
    if (k === "Escape" && ficha.picked.length) ficha.picked = [];
    else return closeFicha();
  } else return;
  renderFicha(it);
  renderFooter();
}

/* ---------- Editor ---------- */

function openEditor() {
  const it = activeItem();
  if (!it) return;
  if (it.src === "d") return flash("Este item se cambia en DOCText.");
  if (it.src === "h" && it.kind === "image") return flash("Las imágenes del historial no se editan; guárdala con Ctrl+S para ponerle título.");
  editing = it.key;
  ficha = null;
  $preview.dataset.antes = $preview.hidden ? "" : "1";
  $preview.hidden = false;
  const titulo = it.src === "b"
    ? `<label class="ed-campo"><span>Título</span><input id="ed-titulo" type="text" value="${esc(it.title || "")}" placeholder="Opcional, para encontrarlo antes"></label>` : "";
  const texto = it.kind === "image" ? "" : `<textarea id="ed-texto" spellcheck="false"></textarea>`;
  const aviso = it.kind === "html" ? `<div class="info">Si cambias el texto, se guarda sin formato.</div>` : "";
  $preview.innerHTML = `<div class="editor">${titulo}${texto}${aviso}</div>`;
  const $t = $("ed-texto");
  if ($t) {
    $t.value = it.text || "";
    if (it.more) call("item_full", { key: it.key }).then((f) => { if (f?.text && editing === it.key) $t.value = f.text; });
  }
  ($("ed-titulo") || $t)?.focus();
  renderFooter();
}

function closeEditor() {
  editing = null;
  $preview.hidden = !$preview.dataset.antes;
  $q.focus();
  render();
}

async function saveEditor() {
  const it = all.find((x) => x.key === editing);
  if (!it) return closeEditor();
  const $t = $("ed-texto"), $ti = $("ed-titulo");
  const texto = $t && $t.value !== it.text ? $t.value : null;
  const ok = await run("edit", { key: it.key, texto, titulo: $ti ? $ti.value : null });
  if (ok) { fullCache.delete(it.key); flash("Guardado."); }
  closeEditor();
}

/* ---------- Menús: contextual, ámbitos y categorías ---------- */

function showMenu(x, y, html) {
  $menu.innerHTML = html;
  $menu.hidden = false;
  const r = $menu.getBoundingClientRect();
  $menu.style.left = `${Math.max(4, Math.min(x, innerWidth - r.width - 4))}px`;
  $menu.style.top = `${Math.max(4, Math.min(y, innerHeight - r.height - 4))}px`;
}

function buttons(list) {
  let n = 0;
  return list.map((e) => e === "-" ? "<hr>" :
    `<button type="button" role="menuitem" data-n="${n++}" class="${e.danger ? "peligro" : ""} ${e.current ? "actual" : ""}">` +
    `<span>${e.icon ? `<span class="icono">${e.icon}</span>` : ""}${esc(e.label)}</span><kbd>${e.key || ""}</kbd></button>`).join("");
}

function paintMenu() {
  $menu.querySelectorAll("button").forEach((b) => b.classList.toggle("activo", Number(b.dataset.n) === menuActive));
  $menu.querySelector("button.activo")?.scrollIntoView({ block: "nearest" });
}

function closeMenu() {
  if ($menu.hidden) return false;
  $menu.hidden = true;
  $menu.classList.remove("paleta");
  menuMode = null;
  $q.focus();
  return true;
}

function runMenu(n) {
  const item = menuItems[n];
  closeMenu();
  item?.run();
}

function menuFor(it) {
  const marked = picked.includes(it.key);
  const m = [{ label: it.cat === "personas" ? "Pegar nombre" : "Pegar", key: "Enter", run: () => pasteMain(false) }];
  if (it.kind !== "image" && it.src !== "d") m.push({ label: "Pegar sin formato", key: "Mayús Enter", run: () => paste("plano") });
  if (it.cat === "personas") m.push({ label: "Elegir campos…", key: "Tab", run: openFicha });
  m.push("-");
  m.push({ label: marked ? "Desmarcar" : "Marcar", key: "Ctrl Espacio", run: toggleMark });
  if (it.src !== "d") {
    m.push({ label: it.pinned ? "Soltar" : "Fijar", key: "Ctrl P", run: togglePin });
    m.push({ label: "Guardar en categoría…", key: "Ctrl S", run: () => openPicker() });
    m.push({ label: "Editar", key: "Ctrl E", run: openEditor });
  }
  if (it.kind !== "image") m.push({ label: "Traducir", key: "Ctrl T", run: () => translateActive() });
  m.push({ label: "Órdenes…", key: "Ctrl K", run: openPalette });
  if (picked.length) {
    m.push("-");
    m.push({ label: "Pegar marcados en líneas", key: "Ctrl Enter", run: () => paste("lineas") });
    m.push({ label: "Pegar marcados seguidos", key: "Alt Enter", run: () => paste("seguido") });
    m.push({ label: "Pegar marcados en párrafos", key: "Ctrl Mayús Enter", run: () => paste("parrafos") });
    m.push({ label: "Rellenar formulario", key: "Alt Mayús Enter", run: () => paste("form") });
    m.push({ label: "Desmarcar todos", key: "Esc", run: () => { picked = []; anchor = null; render(); } });
  }
  if (it.src !== "d") {
    m.push("-");
    m.push({ label: picked.length > 1 ? `Borrar ${picked.length} marcados` : "Borrar", key: "Supr", run: deleteActive, danger: true });
  }
  return m;
}

function openMenu(x, y) {
  const it = activeItem();
  if (!it) return;
  const entries = it.src === "c" ? menuCaracter(it) : menuFor(it);
  menuMode = "menu";
  menuItems = entries.filter((e) => e !== "-");
  menuActive = 0;
  showMenu(x, y, buttons(entries));
  paintMenu();
}

function openScopes() {
  const list = scopes();
  menuMode = "scopes";
  menuItems = list.map((s) => ({ label: s.name, icon: s.icon, current: s.id === effScope, run: () => setScope(s.id) }));
  menuActive = Math.max(0, list.findIndex((s) => s.id === effScope));
  const r = $ambito.getBoundingClientRect();
  showMenu(r.left, r.bottom + 2, buttons(menuItems));
  paintMenu();
}

/* Ctrl+S: elegir o crear categoría escribiendo. */
function openPicker() {
  const it = activeItem();
  if (!it) return;
  pickerKeys = (picked.length ? picked : [it.key]).filter((k) => !k.startsWith("d:"));
  if (!pickerKeys.length) return flash("Los items de DOCText se organizan en DOCText.");
  menuMode = "picker";
  const n = pickerKeys.length;
  showMenu(Math.max(4, (innerWidth - 300) / 2), 60,
    `<div class="picker-titulo">Guardar ${n > 1 ? `${n} items` : ""} en…</div><input id="picker-q" type="text" placeholder="Categoría (escribe para crear una)" autocomplete="off" spellcheck="false"><div id="picker-lista"></div>`);
  $("picker-q").addEventListener("input", paintPicker);
  paintPicker();
  $("picker-q").focus();
}

function paintPicker() {
  const q = $("picker-q").value.trim();
  const fq = fold(q);
  const opts = lib.cats.filter((c) => !fq || fold(c.nombre).includes(fq))
    .map((c) => ({ label: c.nombre, run: () => saveTo(c.id, null) }));
  if (q && !lib.cats.some((c) => fold(c.nombre) === fq)) opts.push({ label: `Crear «${q}»`, run: () => saveTo(null, q) });
  if (!q) opts.push({ label: "Sin categoría", run: () => saveTo(null, null) });
  menuItems = opts;
  menuActive = 0;
  $("picker-lista").innerHTML = buttons(opts);
  paintMenu();
}

async function saveTo(categoria, nueva) {
  if (await run("save_to", { keys: pickerKeys, categoria, nueva })) {
    picked = [];
    flash(`Guardado en ${nueva || catName(categoria) || "la biblioteca, sin categoría"}.`);
  }
}

$menu.addEventListener("mousedown", (e) => { if (!e.target.closest("input")) e.preventDefault(); });
$menu.addEventListener("mousemove", (e) => {
  const b = e.target.closest("button");
  if (b && Number(b.dataset.n) !== menuActive) { menuActive = Number(b.dataset.n); paintMenu(); }
});
$menu.addEventListener("click", (e) => {
  const b = e.target.closest("button");
  if (b) runMenu(Number(b.dataset.n));
});
$ambito.addEventListener("mousedown", (e) => e.preventDefault());
$ambito.addEventListener("click", () => (menuMode === "scopes" ? closeMenu() : openScopes()));

/* Listas desplegables: en Linux se abren en una ventana aparte que quita el foco
   a la principal. Mientras están abiertas, Rust no oculta la ventana. */
let retenido = false;
function retenerVentana(si) {
  if (retenido === si) return;
  retenido = si;
  call("retener", { si }).catch(() => {});
}
document.addEventListener("pointerdown", (e) => { if (e.target.closest("select")) retenerVentana(true); }, true);
document.addEventListener("keydown", (e) => {
  if (e.target.closest?.("select") && (e.key === " " || e.key === "Enter" || (e.altKey && e.key === "ArrowDown"))) retenerVentana(true);
}, true);
document.addEventListener("change", (e) => { if (e.target.closest("select")) setTimeout(() => retenerVentana(false), 300); }, true);
document.addEventListener("focusout", (e) => { if (e.target.closest?.("select")) setTimeout(() => retenerVentana(false), 300); }, true);
// Si la lista se cierra sin elegir (Esc o clic fuera), el foco vuelve a la ventana.
window.addEventListener("focus", () => { if (retenido) setTimeout(() => retenerVentana(false), 300); });

document.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  const li = e.target.closest("#list li[data-i]");
  if (!li) return;
  active = Number(li.dataset.i);
  render();
  openMenu(e.clientX, e.clientY);
});

document.addEventListener("mousedown", (e) => {
  if (!$menu.hidden && !e.target.closest("#menu") && !e.target.closest("#ambito")) closeMenu();
}, true);

/* ---------- Órdenes (Ctrl+K) ---------- */

const DESTINOS = { pegar: "pegar", sustituir: "sustituir", nuevo: "guardar como nuevo", preguntar: "preguntar" };
let paletteItems = [];

async function openPalette() {
  closeMenu();
  const it = activeItem();
  const custom = ((await call("custom_orders")) || []).map((o) => ({
    id: `propia:${o.archivo}`, grupo: "Propia", nombre: Ordenes.customName(o.archivo, o.codigo), codigo: o.codigo, custom: true,
  }));
  const exportar = ["md", "csv", "json", "txt"].map((f) => ({
    id: `exportar:${f}`, grupo: "Exportar", exportar: f,
    nombre: `Exportar ${picked.length ? `${picked.length} marcados` : `«${scopeName(effScope)}»`} a ${{ md: "Markdown", csv: "CSV", json: "JSON", txt: "texto" }[f]}`,
  }));
  const traducir = T.LANGS.map((l) => ({ id: `traducir:${l}`, grupo: "Traducir", nombre: `Traducir ${al(l)}`, traducir: l }));
  paletteItems = [...traducir, ...Ordenes.builtins(settings || {}), ...custom, ...exportar];
  menuMode = "palette";
  const dest = settings?.destino_orden || "pegar";
  const sobre = picked.length ? `${picked.length} marcados` : it ? (it.title || firstLine(it.text).line || "Imagen").slice(0, 40) : "sin item";
  showMenu(Math.max(4, (innerWidth - 420) / 2), 50,
    `<div class="picker-titulo">Órdenes sobre «${esc(sobre)}»<br><kbd>Enter</kbd> ${DESTINOS[dest]}` +
    [["pegar", "Mayús", "pegar"], ["sustituir", "Ctrl", "sustituir"], ["nuevo", "Alt", "nuevo"]]
      .filter(([d]) => d !== dest).map(([, k, a]) => `   <kbd>${k} Enter</kbd> ${a}`).join("") + `</div>` +
    `<input id="palette-q" type="text" placeholder="Buscar orden" autocomplete="off" spellcheck="false"><div id="palette-lista"></div>`);
  $menu.classList.add("paleta");
  $("palette-q").addEventListener("input", paintPalette);
  paintPalette();
  $("palette-q").focus();
}

function paintPalette() {
  const terms2 = fold($("palette-q").value.trim()).split(/\s+/).filter(Boolean);
  const list = paletteItems
    .map((o) => {
      const hay = fold(`${o.nombre} ${o.grupo}`);
      let total = 1;
      for (const t of terms2) {
        const sc = score(hay, t);
        if (!sc) return { o, s: 0 };
        total += sc;
      }
      return { o, s: total };
    })
    .filter((x) => x.s > 0);
  if (terms2.length) list.sort((a, b) => b.s - a.s);
  menuItems = list.map(({ o }) => ({ label: o.nombre, key: o.grupo, order: o }));
  menuActive = 0;
  $("palette-lista").innerHTML = menuItems.length ? buttons(menuItems) : `<div class="picker-titulo">Ninguna orden coincide.</div>`;
  paintMenu();
}

function runPalette(n, override) {
  const entry = menuItems[n];
  closeMenu();
  if (!entry) return;
  const o = entry.order;
  if (o.exportar) return exportItems(o.exportar);
  if (o.traducir) return translateActive(o.traducir);
  applyOrder(o, override || settings?.destino_orden || "pegar");
}

/* Textos completos de los items sobre los que actúa la orden. */
async function orderInput() {
  const keys = picked.length ? [...picked] : activeItem() ? [activeItem().key] : [];
  const items = keys.map((k) => all.find((i) => i.key === k)).filter((i) => i && i.kind !== "image");
  const texts = [];
  for (const it of items) {
    if (it.src === "d") texts.push(it.cat === "snippets" ? it.text : it.insert);
    else if (it.more) texts.push((await call("item_full", { key: it.key }))?.text ?? it.text);
    else texts.push(it.text || "");
  }
  return { items, texts };
}

function runCustom(codigo, texto, ctx) {
  return new Promise((resolve, reject) => {
    const src = codigo.replace(/export\s+default/, "self.__orden =") +
      `\nself.onmessage = async (e) => { try { const o = self.__orden; const f = typeof o === "function" ? o : o.run;` +
      ` const r = await f(e.data.texto, e.data.ctx); self.postMessage({ ok: true, r }); } catch (err) { self.postMessage({ ok: false, e: String(err && err.message || err) }); } };`;
    const url = URL.createObjectURL(new Blob([src], { type: "text/javascript" }));
    const w = new Worker(url);
    const end = () => { clearTimeout(timer); w.terminate(); URL.revokeObjectURL(url); };
    const timer = setTimeout(() => { end(); reject(new Error("La orden tardó más de 3 segundos.")); }, 3000);
    w.onmessage = (e) => { end(); e.data.ok ? resolve(e.data.r) : reject(new Error(e.data.e)); };
    w.onerror = (e) => { end(); reject(new Error(e.message || "Error en la orden")); };
    w.postMessage({ texto, ctx });
  });
}

async function applyOrder(o, dest) {
  const input = o.sinItem ? { items: [], texts: [] } : await orderInput();
  if (!o.sinItem && !input.texts.length) return flash("Las órdenes trabajan con texto: elige un item de texto.");
  const texto = input.texts.join("\n");
  const ctx = { items: input.texts, ahora: new Date(), ajustes: settings, hoy: today() };
  let result;
  try {
    result = o.custom ? await runCustom(o.codigo, texto, { items: input.texts, hoy: today(), ahora: new Date().toISOString() }) : o.run(texto, ctx);
  } catch (e) {
    return flash(String(e.message || e));
  }
  if (result == null || result === "") return flash("La orden no ha devuelto nada.");
  if (result.info) return flash(result.info);
  const out = typeof result === "object" ? { text: String(result.text ?? ""), html: result.html } : { text: String(result) };
  if (dest === "preguntar") return askDestination(out, input, o.sinItem);
  deliver(out, dest, input, o.sinItem);
}

function askDestination(out, input, sinItem) {
  const opts = [{ label: "Pegar", key: "P", run: () => deliver(out, "pegar", input, sinItem) }];
  if (!sinItem && input.items.length === 1 && input.items[0].src !== "d" && !out.html) {
    opts.push({ label: "Sustituir el item", key: "S", run: () => deliver(out, "sustituir", input, sinItem) });
  }
  opts.push({ label: "Guardar como item nuevo", key: "N", run: () => deliver(out, "nuevo", input, sinItem) });
  menuMode = "destino";
  menuItems = opts;
  menuActive = 0;
  const preview = out.text.length > 80 ? `${out.text.slice(0, 80)}…` : out.text;
  showMenu(Math.max(4, (innerWidth - 300) / 2), 60, `<div class="picker-titulo">${esc(preview)}</div>${buttons(opts)}`);
  paintMenu();
}

async function deliver(out, dest, input, sinItem) {
  if (dest === "sustituir") {
    const it = input.items[0];
    if (!sinItem && input.items.length === 1 && it.src !== "d" && !out.html) {
      if (await run("edit", { key: it.key, texto: out.text, titulo: it.src === "b" ? it.title ?? null : null })) flash("Sustituido.");
      return;
    }
    if (sinItem) dest = "pegar";
    else {
      flash(it?.src === "d" ? "Lo de DOCText no se cambia aquí: guardado como item nuevo." : "Con varios items, el resultado se guarda como item nuevo.");
      dest = "nuevo";
    }
  }
  if (dest === "nuevo") {
    if (await run("add_item", { texto: out.text, html: out.html ?? null })) {
      if (!flashMsg) flash("Guardado como item nuevo.");
    }
    return;
  }
  paste("uno", [out.html ? { html: out.html, text: out.text } : { text: out.text }]);
}

/* ---------- Traducción (Ctrl+T) ---------- */

const T = Traduccion;
const traductor = new T.Traductor("bergamot/translator-worker.js", (par, tipo) => call("translation_file", { par, tipo }));
let transStatus = new Map();   // par → { instalado, descarga }
let downloading = null;        // par que se está descargando
let downloadPct = 0;
const transErrors = new Map();  // idioma → último error de descarga (se ve en los ajustes)
const langOf = (par) => (par.startsWith("en") ? par.slice(2) : par.slice(0, 2));

async function refreshTransStatus() {
  const list = (await call("translation_status")) || [];
  transStatus = new Map(list.map((p) => [p.par, p]));
  if (!$ajustes.hidden) renderLangs();
}

const mb = (bytes) => Math.max(1, Math.round(bytes / 1048576));
const al = (lang) => `al ${T.NAMES[lang]}`;

/** Descarga los pares que falten, de uno en uno, con el progreso en el pie. */
async function downloadPairs(pairs) {
  for (const par of pairs) {
    if (transStatus.get(par)?.instalado) continue;
    downloading = par;
    downloadPct = 0;
    transErrors.delete(langOf(par));
    if (!$ajustes.hidden) renderLangs();
    flash(`Descargando ${T.NAMES[par.slice(0, 2)]} → ${T.NAMES[par.slice(2)]}…`);
    try {
      await call("translation_download", { par });
    } catch (e) {
      downloading = null;
      transErrors.set(langOf(par), String(e));
      flash("No se pudo descargar el modelo. El motivo está en Ajustes → Traducción.", 10000);
      await refreshTransStatus();
      return false;
    }
  }
  downloading = null;
  await refreshTransStatus();
  return true;
}

async function translateActive(toLang) {
  const input = await orderInput();
  if (!input.texts.length) return flash("Elige un item de texto para traducir.");
  const texto = input.texts.join("\n");
  const from = T.detect(texto, settings?.idioma_destino === "es" ? "en" : "es");
  const to = toLang || (from === settings?.idioma_destino ? settings?.idioma_alternativo : settings?.idioma_destino) || "es";
  if (from === to) return flash(`El texto ya parece estar en ${T.NAMES[to]}.`);
  const pairs = T.route(from, to);
  if (!transStatus.size) await refreshTransStatus();
  const missing = pairs.filter((p) => !transStatus.get(p)?.instalado);
  if (missing.length) return offerDownload(missing, () => translateActive(toLang));

  flash(`Traduciendo del ${T.NAMES[from]} ${al(to)}…`);
  let out;
  try {
    out = await traductor.translate(pairs, texto);
  } catch (e) {
    return flash(`No se pudo traducir: ${e.message || e}`);
  }
  flash(`Traducido del ${T.NAMES[from]} ${al(to)}.`);
  const dest = settings?.destino_orden || "pegar";
  if (dest === "preguntar") return askDestination({ text: out }, input, false);
  deliver({ text: out }, dest, input, false);
}

function offerDownload(missing, then) {
  const total = missing.reduce((n, p) => n + (transStatus.get(p)?.descarga || 0), 0);
  const langs = [...new Set(missing.flatMap((p) => [p.slice(0, 2), p.slice(2)]).filter((l) => l !== "en"))].map((l) => T.NAMES[l]);
  menuMode = "destino";
  menuItems = [
    { label: `Descargar ${langs.join(" y ")} (${mb(total)} MB) y traducir`, key: "Enter", run: async () => { if (await downloadPairs(missing)) then(); } },
    { label: "Cancelar", key: "Esc", run: () => {} },
  ];
  menuActive = 0;
  showMenu(Math.max(4, (innerWidth - 340) / 2), 60,
    `<div class="picker-titulo">Para traducir hace falta el modelo de ${langs.join(" y ")}. Se descarga una sola vez de Mozilla.</div>${buttons(menuItems)}`);
  paintMenu();
}

function renderLangs() {
  const $l = $("idiomas");
  if (!$l) return;
  $l.innerHTML = T.LANGS.filter((l) => l !== "en").map((l) => {
    const pairs = T.pairsFor(l);
    const ok = pairs.every((p) => transStatus.get(p)?.instalado);
    const size = pairs.reduce((n, p) => n + (transStatus.get(p)?.descarga || 0), 0);
    const busy = pairs.includes(downloading);
    const estado = busy ? `Descargando… ${downloadPct} %` : ok ? "Instalado" : `${mb(size)} MB`;
    const err = transErrors.get(l);
    const boton = busy ? "" : ok ? `<button type="button" data-borrar="${l}">Borrar</button>` : `<button type="button" data-descargar="${l}">${err ? "Reintentar" : "Descargar"}</button>`;
    const fila = `<li><span>${T.NAMES[l][0].toUpperCase()}${T.NAMES[l].slice(1)} ⇄ inglés</span><span class="tenue">${estado}</span>${boton}</li>`;
    return err && !busy ? `${fila}<li class="idioma-error">${esc(err)}</li>` : fila;
  }).join("");
}

$("idiomas").addEventListener("click", async (e) => {
  const d = e.target.dataset;
  if (d.descargar) {
    const p = downloadPairs(T.pairsFor(d.descargar));
    renderLangs();
    await p;
  } else if (d.borrar) {
    for (const par of T.pairsFor(d.borrar)) await run("translation_remove", { par });
    traductor.reset();
    await refreshTransStatus();
  }
});

listen("traduccion-progreso", (p) => {
  const pct = p.total ? Math.floor((p.hecho / p.total) * 100) : 0;
  if (pct === downloadPct && pct) return;
  downloadPct = pct;
  if (!$ajustes.hidden) renderLangs();
  flash(`Descargando ${T.NAMES[p.par.slice(0, 2)]} → ${T.NAMES[p.par.slice(2)]}: ${pct} %`);
});

/* ---------- Exportar ---------- */

async function exportItems(fmt) {
  const items = picked.length ? picked.map((k) => all.find((i) => i.key === k)).filter(Boolean) : view.map((v) => v.it);
  const rows = [];
  for (const it of items) {
    if (it.kind === "image") continue;
    let texto = it.src === "d" ? (it.cat === "snippets" ? it.text : it.insert) : it.text || "";
    if (it.more) texto = (await call("item_full", { key: it.key }))?.text ?? texto;
    const grupo = it.src === "h" ? "Historial" : it.catName || "Sin categoría";
    rows.push({ grupo, titulo: it.title || "", texto, tipo: it.kind, fijado: Boolean(it.pinned) });
  }
  if (!rows.length) return flash("No hay texto que exportar.");
  const omitidas = items.length - rows.length;
  let contenido;
  if (fmt === "json") contenido = JSON.stringify(rows, null, 2);
  else if (fmt === "csv") contenido = Ordenes.toCsv([["categoria", "titulo", "texto", "tipo", "fijado"], ...rows.map((r) => [r.grupo, r.titulo, r.texto, r.tipo, r.fijado ? "sí" : ""])], settings?.csv_separador || ";");
  else if (fmt === "txt") contenido = rows.map((r) => r.texto).join("\n\n");
  else {
    const out = [];
    let grupo = null;
    for (const r of rows) {
      if (r.grupo !== grupo) { grupo = r.grupo; out.push(`${out.length ? "\n" : ""}# ${grupo}\n`); }
      if (r.titulo) out.push(`## ${r.titulo}\n\n${r.texto}\n`);
      else if (!r.texto.includes("\n")) out.push(`- ${r.texto}`);
      else out.push(`---\n\n${r.texto}\n`);
    }
    contenido = out.join("\n") + "\n";
  }
  const nombre = `DOClipboard ${picked.length ? "marcados" : scopeName(effScope)} ${today()}.${fmt}`;
  try {
    const ruta = await call("export_file", { nombre, contenido });
    flash(`Exportado${omitidas ? ` (sin ${omitidas} imágenes)` : ""}: ${ruta}`);
  } catch (e) {
    flash(String(e));
  }
}

function paintDatePreview() {
  const fmts = $form.elements.formatos_fecha.value.split("\n").map((f) => f.trim()).filter(Boolean);
  $("fechas-vista").innerHTML = fmts.map((f) => `<li><code>${esc(f)}</code><span>${esc(Ordenes.formatDate(f))}</span></li>`).join("");
}

/* ---------- Ajustes ---------- */

function applyTheme() {
  const tema = settings?.tema || "sistema";
  if (tema === "sistema") delete document.documentElement.dataset.tema;
  else document.documentElement.dataset.tema = tema;
  // Color de letra de los clips activos y marcados. Sin color propio, manda el
  // de la hoja de estilos, que cambia con el tema.
  document.body.classList.toggle("colorear", Boolean(settings?.colorear_seleccion));
  const raiz = document.documentElement.style;
  if (settings?.color_seleccion) raiz.setProperty("--texto-seleccion", settings.color_seleccion);
  else raiz.removeProperty("--texto-seleccion");
}

const COLORES = [["Turquesa", "#1abc9c"], ["Verde", "#2ecc71"], ["Amarillo", "#f6b93b"], ["Naranja", "#f67400"], ["Rojo", "#ed5565"], ["Violeta", "#9b59b6"]];

function paintColor() {
  const f = $form.elements;
  const actual = settings.color_seleccion || "";
  f.color_seleccion.value = actual;
  f.color_seleccion.placeholder = getComputedStyle(document.documentElement).getPropertyValue("--marca").trim();
  $("paleta-color").innerHTML = COLORES.map(([n, c]) =>
    `<button type="button" data-color="${c}" style="background:${c}" title="${n}" aria-label="${n}" aria-pressed="${c === actual}"></button>`).join("");
  $("color-defecto").disabled = !actual;
  $("campo-color").hidden = !settings.colorear_seleccion;
}

$("campo-color").addEventListener("click", (e) => {
  const b = e.target.closest("button");
  if (!b) return;
  const color = b.dataset.color || "";
  $form.elements.color_seleccion.value = color;
  // Al guardar se repinta la paleta: el foco vuelve al color elegido.
  saveSettings().then(() => (color ? $("paleta-color").querySelector(`[data-color="${color}"]`) : $form.elements.color_seleccion)?.focus());
});

const TEXT_FIELDS = ["max_items", "focus_delay_ms", "step_delay_ms", "carpeta_doctext", "carpeta_doctext_linux", "carpeta_doctext_windows", "atajo", "atajo_emojis", "atajo_simbolos"];

function fillSettings() {
  if (!settings) return;
  paintWindowSize();
  paintUpdate();
  for (const k of TEXT_FIELDS) $form.elements[k].value = settings[k] ?? "";
  $form.elements.sin_formato_por_defecto.checked = Boolean(settings.sin_formato_por_defecto);
  $form.elements.fijados_con_fondo.checked = Boolean(settings.fijados_con_fondo);
  $form.elements.colorear_seleccion.checked = Boolean(settings.colorear_seleccion);
  paintColor();
  $form.elements.destino_orden.value = settings.destino_orden || "pegar";
  $form.elements.csv_separador.value = settings.csv_separador || ";";
  $form.elements.formatos_fecha.value = (settings.formatos_fecha || []).join("\n");
  $form.elements.idioma_destino.value = settings.idioma_destino || "es";
  $form.elements.idioma_alternativo.value = settings.idioma_alternativo || "en";
  $form.elements.tono_piel.value = String(settings.tono_piel || 0);
  $form.elements.liberar_memoria.value = String(settings.liberar_memoria || 0);
  refreshTransStatus();
  paintDatePreview();
  for (const r of $form.querySelectorAll('input[name="tema"]')) r.checked = r.value === settings.tema;
  $("estado-doctext").textContent = doc.estado || "";
  renderLibraryInfo();
  renderCats();
  paintDrives();
  refreshLegacy();
}

function renderLibraryInfo() {
  $("carpeta-actual").textContent = lib.carpeta || "";
  if (portable) {
    $("biblioteca-nota").textContent = "En la copia portable, junto a los demás datos. De DOCText se leen etiquetas, snippets y personas.";
  }
  const local = !doc.carpeta || !(lib.carpeta || "").startsWith(doc.carpeta);
  if (!portable) $("biblioteca-nota").textContent = local
    ? "Solo en este equipo. Indica la carpeta de DOCText para tenerla en todos tus equipos."
    : "Dentro de .doctext, así que viaja con DOCText a tus otros equipos.";
  const avisos = [...(lib.avisos || [])];
  if (lib.importado) avisos.unshift(lib.importado);
  $("biblioteca-avisos").innerHTML = avisos.map((a) => `<li>${esc(a)}</li>`).join("");
}

async function refreshLegacy() {
  let ruta = null;
  try { ruta = await call("legacy_status"); } catch { /* sin backend */ }
  $("antigua").hidden = !ruta;
  if (ruta) $("antigua-nota").textContent = `Biblioteca de la versión 0.5 en ${ruta}. Añade lo que se guardara allí después de la importación (por ejemplo, desde otro equipo aún sin actualizar).`;
}

$("importar-antigua").addEventListener("click", async () => {
  try {
    const n = await call("legacy_import");
    flash(n ? `Importados ${n} items de la versión anterior.` : "No faltaba nada.");
  } catch (e) { flash(String(e)); }
});

function renderCats() {
  const counts = new Map();
  lib.items.forEach((i) => counts.set(i.cat, (counts.get(i.cat) || 0) + 1));
  $("cats").innerHTML = lib.cats.map((c) =>
    `<li data-cat="${esc(c.id)}"${c.conflicto ? ' class="cat-conflicto"' : ""}><input class="cat-nombre" type="text" value="${esc(c.nombre)}" aria-label="Nombre de la categoría">` +
    `<span class="tenue">${counts.get(c.id) || 0}</span>` +
    `<label class="cat-prot"><input type="checkbox" ${c.protegida ? "checked" : ""}> Protegida</label>` +
    `<button type="button" class="cat-borrar">Borrar</button>` +
    (c.conflicto ? `<p class="cat-aviso">Parece una copia en conflicto de «${esc(catName(c.conflicto) || c.conflicto)}». <button type="button" class="cat-combinar">Combinar con ella</button></p>` : "") +
    `</li>`).join("") +
    `<li class="cat-nueva"><input id="cat-nueva" type="text" placeholder="Nueva categoría" aria-label="Nueva categoría"><button type="button" id="cat-crear">Añadir</button></li>`;
}

$("cats").addEventListener("change", (e) => {
  const li = e.target.closest("li[data-cat]");
  if (!li) return;
  run("category_update", {
    id: li.dataset.cat,
    nombre: li.querySelector(".cat-nombre").value,
    protegida: li.querySelector(".cat-prot input").checked,
  });
});

$("cats").addEventListener("click", async (e) => {
  if (e.target.id === "cat-crear") {
    const $n = $("cat-nueva");
    if ($n.value.trim() && await run("category_create", { nombre: $n.value })) $n.value = "";
    return;
  }
  const m = e.target.closest(".cat-combinar");
  if (m) {
    if (await run("category_merge", { id: m.closest("li").dataset.cat })) flash("Combinada: los items que faltaban están en la original.");
    return;
  }
  const b = e.target.closest(".cat-borrar");
  if (!b) return;
  const li = b.closest("li");
  const prot = li.querySelector(".cat-prot input").checked;
  if (b.dataset.confirmar !== "1") {
    b.dataset.confirmar = "1";
    b.textContent = prot ? "Protegida: ¿borrar?" : "¿Seguro?";
    setTimeout(() => { if (b.isConnected) { b.dataset.confirmar = ""; b.textContent = "Borrar"; } }, 3000);
    return;
  }
  run("category_delete", { id: li.dataset.cat });
});

$("cats").addEventListener("keydown", (e) => {
  if (e.key === "Enter" && e.target.id === "cat-nueva") { e.preventDefault(); $("cat-crear").click(); }
});

function openSettings() {
  closeMenu();
  ficha = null;
  $ajustes.hidden = false;
  $list.hidden = true;
  $preview.dataset.estaba = $preview.hidden ? "" : "1";
  $preview.hidden = true;
  $gear.setAttribute("aria-pressed", "true");
  $guardado.textContent = "";
  fillSettings();
  $form.elements.max_items.focus();
  renderFooter();
}

function closeSettings() {
  $ajustes.hidden = true;
  $list.hidden = false;
  $preview.hidden = !$preview.dataset.estaba;
  $gear.setAttribute("aria-pressed", "false");
  $q.focus();
  render();
}

async function saveSettings(e) {
  if (e?.target?.closest("#cats") || e?.target?.closest("#idiomas") || e?.target?.closest("#portable")) return; // se guardan aparte
  const f = $form.elements;
  const next = {
    ...settings,
    max_items: Number(f.max_items.value) || settings.max_items,
    focus_delay_ms: Number(f.focus_delay_ms.value),
    step_delay_ms: Number(f.step_delay_ms.value),
    tema: $form.querySelector('input[name="tema"]:checked')?.value || "sistema",
    sin_formato_por_defecto: f.sin_formato_por_defecto.checked,
    fijados_con_fondo: f.fijados_con_fondo.checked,
    colorear_seleccion: f.colorear_seleccion.checked,
    color_seleccion: f.color_seleccion.value,
    carpeta_doctext: f.carpeta_doctext.value,
    carpeta_doctext_linux: f.carpeta_doctext_linux.value,
    carpeta_doctext_windows: f.carpeta_doctext_windows.value,
    atajo: f.atajo.value,
    atajo_emojis: f.atajo_emojis.value,
    atajo_simbolos: f.atajo_simbolos.value,
    tono_piel: Number(f.tono_piel.value) || 0,
    liberar_memoria: Number(f.liberar_memoria.value) || 0,
    destino_orden: f.destino_orden.value,
    csv_separador: f.csv_separador.value,
    formatos_fecha: f.formatos_fecha.value.split("\n"),
    idioma_destino: f.idioma_destino.value,
    idioma_alternativo: f.idioma_alternativo.value,
  };
  try {
    settings = (await call("save_settings", { settings: next })) || next;
    applyTheme();
    fillSettings();
    $guardado.textContent = "Guardado.";
  } catch (err) {
    $guardado.textContent = `No se pudo guardar: ${err}`;
  }
}

$form.addEventListener("change", saveSettings);

/* ---- Copia portable ---- */
let portable = null; // carpeta de datos, si se está usando una copia portable

async function paintDrives() {
  if (portable) return;
  const u = (await call("portable_unidades").catch(() => null)) || [];
  $("portable-unidades").innerHTML = u.map((d) => `<button type="button" data-ruta="${esc(d.ruta)}">${esc(d.nombre)}</button>`).join("");
}

$("portable-unidades").addEventListener("click", (e) => {
  const b = e.target.closest("button");
  if (!b) return;
  e.preventDefault();
  $("portable-destino").value = b.dataset.ruta;
  $("portable-crear").focus();
});

$("portable-crear").addEventListener("click", async () => {
  const b = $("portable-crear"), estado = $("portable-estado");
  b.disabled = true;
  estado.textContent = "Creando la copia…";
  try {
    estado.textContent = await call("portable_crear", { destino: $("portable-destino").value, historial: $("portable-historial").checked });
  } catch (err) { estado.textContent = String(err); }
  b.disabled = false;
});

/* ---- Tamaño de la ventana ----
   Se arrastra cualquier borde o esquina. Como la ventana está centrada, la
   distancia del puntero al centro no cambia al redimensionar: el nuevo ancho
   es el doble de esa distancia. Mientras se arrastra solo se cambia; al
   soltar se guarda. */
function paintWindowSize() {
  if (settings) $("tamano-ventana").textContent = `${settings.ventana_ancho} × ${settings.ventana_alto}`;
}

(() => {
  // Mientras se arrastra, la ventana no cambia: un marco discontinuo enseña
  // el tamaño nuevo y al soltar se aplica (centrada). Así las coordenadas del
  // ratón no dependen de cómo informe cada compositor (KWin, sway, X11,
  // Windows) mientras la ventana se mueve; con la ventana quieta todos coinciden.
  let borde = null, ancho0 = 0, alto0 = 0, objetivo = null;
  const marco = document.createElement("div");
  marco.id = "marco-tamano";
  marco.hidden = true;
  marco.innerHTML = "<span></span>";
  document.body.append(marco);
  const MIN = [480, 300];
  const medir = (e) => ({
    ancho: Math.max(MIN[0], Math.round(/[ew]/.test(borde) ? 2 * Math.abs(e.clientX - ancho0 / 2) : ancho0)),
    alto: Math.max(MIN[1], Math.round(/[ns]/.test(borde) ? 2 * Math.abs(e.clientY - alto0 / 2) : alto0)),
  });
  const pintar = () => {
    const w = Math.min(objetivo.ancho, innerWidth), h = Math.min(objetivo.alto, innerHeight);
    Object.assign(marco.style, { width: `${w}px`, height: `${h}px`, left: `${(innerWidth - w) / 2}px`, top: `${(innerHeight - h) / 2}px` });
    marco.firstChild.textContent = `${objetivo.ancho} × ${objetivo.alto}`;
  };
  document.querySelectorAll("#bordes > div").forEach((el) => {
    el.addEventListener("pointerdown", (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      borde = el.dataset.b;
      ancho0 = innerWidth;
      alto0 = innerHeight;
      objetivo = { ancho: ancho0, alto: alto0 };
      try { el.setPointerCapture(e.pointerId); } catch {}
      document.body.classList.add("redimensionando");
      document.body.style.cursor = getComputedStyle(el).cursor;
      marco.hidden = false;
      pintar();
    });
  });
  document.addEventListener("pointermove", (e) => {
    if (!borde) return;
    objetivo = medir(e);
    pintar();
  }, true);
  const soltar = async (e, cancelar) => {
    if (!borde) return;
    if (!cancelar) objetivo = medir(e);
    borde = null;
    marco.hidden = true;
    document.body.classList.remove("redimensionando");
    document.body.style.cursor = "";
    if (cancelar || (objetivo.ancho === ancho0 && objetivo.alto === alto0)) return;
    try {
      settings = await call("ventana_tamano", { ...objetivo, guardar: true });
      paintWindowSize();
    } catch {}
  };
  document.addEventListener("pointerup", (e) => soltar(e, false), true);
  document.addEventListener("pointercancel", (e) => soltar(e, true), true);
  // Esc mientras se arrastra: se queda como estaba.
  document.addEventListener("keydown", (e) => { if (borde && e.key === "Escape") { e.stopPropagation(); e.preventDefault(); soltar(e, true); } }, true);
})();

$("tamano-defecto").addEventListener("click", async () => {
  try {
    settings = await call("ventana_tamano", { ancho: null, alto: null, guardar: true });
    paintWindowSize();
    $guardado.textContent = "Guardado.";
  } catch (err) {
    $guardado.textContent = `No se pudo guardar: ${err}`;
  }
});
$form.elements.formatos_fecha.addEventListener("input", paintDatePreview);
$form.addEventListener("submit", (e) => e.preventDefault());
$gear.addEventListener("mousedown", (e) => e.preventDefault());
$gear.addEventListener("click", () => ($ajustes.hidden ? openSettings() : closeSettings()));

/* ---------- Emojis (:) y símbolos (;) ----------
   Se buscan en sus propios datos (caracteres.js y datos/). Se ven en
   cuadrícula, con una ficha del seleccionado abajo. Favoritos y recientes
   van en .doctext/doclipboard/caracteres.json (compartido entre equipos; no con DOCText). */

let car = { favoritos: { emojis: [], simbolos: [] }, recientes: { emojis: [], simbolos: [] } };
let carLeido = false;
let carGuardar = null;

function normalizarCar(d) {
  const lista = (v) => (Array.isArray(v) ? v.filter((c) => typeof c === "string" && c) : []);
  return {
    favoritos: { emojis: lista(d?.favoritos?.emojis), simbolos: lista(d?.favoritos?.simbolos) },
    recientes: { emojis: lista(d?.recientes?.emojis), simbolos: lista(d?.recientes?.simbolos) },
  };
}

async function leerCar() {
  carLeido = true;
  try { car = normalizarCar(await call("caracteres")); } catch {}
  if (esCaracteres(effScope)) { filter(); render(); }
}

// Al volver a la ventana se relee (puede haber cambiado en otro equipo).
window.addEventListener("focus", () => { carLeido = false; });

function guardarCar() {
  return call("caracteres_guardar", { datos: car }).catch((e) => flash(`No se pudieron guardar favoritos y recientes: ${e}`));
}

function filterCaracteres() {
  const tipo = effScope;
  if (!carLeido) leerCar();
  if (!Caracteres.cargados[tipo]) {
    view = [];
    Caracteres.cargar(tipo).then(() => { if (effScope === tipo) { filter(); render(); } })
      .catch((e) => flash(e.message));
    return;
  }
  const tono = settings?.tono_piel || 0;
  const res = Caracteres.buscar(tipo, queryText, { favoritos: car.favoritos[tipo], recientes: car.recientes[tipo] });
  view = res.map((e) => {
    const ch = tipo === "emojis" && e.tonos ? Caracteres.conTono(e, tono) : e.ch;
    return { it: { key: `c:${ch}`, src: "c", tipo, ch, base: e.ch, nombre: e.nombre, seccion: e.seccion, bloque: e.bloque, tonos: e.tonos, cat: e.cat } };
  });
  active = Math.min(active, Math.max(view.length - 1, 0));
}

function celdaHtml(it, i) {
  const n = picked.indexOf(it.key);
  const v = Caracteres.vista(it);
  const cls = ["celda", it.tipo, i === active ? "activo" : "", n >= 0 ? "marcado" : "", v.etiqueta ? "invisible" : ""].join(" ");
  return `<li class="${cls}" data-i="${i}" role="option" title="${esc(it.nombre)}">${esc(v.etiqueta ? v.texto : it.tipo === "emojis" ? it.ch : v.texto)}${n >= 0 ? `<span class="orden">${n + 1}</span>` : ""}</li>`;
}

function carInfoHtml() {
  const it = activeItem();
  if (!it) return "";
  const fav = car.favoritos[it.tipo].includes(it.ch);
  const v = Caracteres.vista(it);
  return `<li id="carinfo" class="carinfo ${it.tipo}"><span class="grande">${esc(v.texto)}</span>` +
    `<span class="texto"><span class="titulo">${esc(it.nombre)}</span> <span class="tenue">${esc(Caracteres.codigo(it.ch))}${it.bloque ? ` · ${esc(it.bloque)}` : ""}</span></span>` +
    `${fav ? '<span class="meta">★ favorito</span>' : ""}</li>`;
}

function renderCaracteres() {
  $list.classList.add("rejilla");
  if (!view.length) {
    const msg = !Caracteres.cargados[effScope] ? "Cargando…" : "Nada coincide con la búsqueda.";
    $list.innerHTML = `<li class="vacio">${msg}</li>`;
  } else {
    let html = "", seccion = null;
    view.forEach((v, i) => {
      if (v.it.seccion !== seccion) {
        seccion = v.it.seccion;
        // «Resultados» solo se rotula si hay algo antes (atajo, código).
        if (seccion && !(seccion === "Resultados" && i === 0)) html += `<li class="seccion">${esc(seccion)}</li>`;
      }
      html += celdaHtml(v.it, i);
    });
    $list.innerHTML = html + carInfoHtml();
    $list.querySelector("li.activo")?.scrollIntoView({ block: "nearest" });
  }
  const sc = CHAR_SCOPES[effScope];
  $ambito.innerHTML = `<span class="icono">${sc.icon}</span>${esc(sc.name)}`;
  $ambito.classList.add("filtrado");
  $count.textContent = picked.length ? `${picked.length} marcados` : `${view.length}`;
  $preview.hidden = true;
  renderFooter();
}

/** Cambia la celda activa sin volver a pintar toda la cuadrícula. */
function activarCelda(i) {
  if (!view.length) return;
  i = Math.max(0, Math.min(view.length - 1, i));
  $list.querySelector("li.activo")?.classList.remove("activo");
  active = i;
  const li = $list.querySelector(`li[data-i="${i}"]`);
  li?.classList.add("activo");
  li?.scrollIntoView({ block: "nearest" });
  const info = $("carinfo");
  if (info) info.outerHTML = carInfoHtml();
  renderFooter();
}

/** La celda de la fila de arriba o de abajo más cercana en horizontal. */
function celdaVertical(dir) {
  const celdas = $list.querySelectorAll("li[data-i]");
  const cur = celdas[active];
  if (!cur) return active;
  const r = cur.getBoundingClientRect();
  const x = r.left + r.width / 2;
  let filaTop = null, mejor = null, dist = Infinity;
  for (let j = active + dir; j >= 0 && j < celdas.length; j += dir) {
    const q = celdas[j].getBoundingClientRect();
    const otraFila = dir > 0 ? q.top > r.top + 2 : q.top < r.top - 2;
    if (!otraFila) continue;
    if (filaTop === null) filaTop = q.top;
    if (Math.abs(q.top - filaTop) > 2) break;
    const d = Math.abs(q.left + q.width / 2 - x);
    if (d < dist) { dist = d; mejor = j; }
  }
  return mejor ?? active;
}

function caracteresAPegar() {
  const it = activeItem();
  if (!it) return [];
  if (!picked.length) return [it.ch];
  return picked.map((k) => k.slice(2));
}

async function pegarCaracteres(soloCopiar) {
  const chars = caracteresAPegar();
  if (!chars.length) return;
  const tipo = effScope;
  car.recientes[tipo] = Caracteres.anotar(car.recientes[tipo], chars);
  await guardarCar();
  paste(soloCopiar ? "copiar" : "uno", [{ text: chars.join("") }]);
}

function favoritoCaracter() {
  const it = activeItem();
  if (!it) return;
  const fav = car.favoritos[it.tipo];
  const i = fav.indexOf(it.ch);
  if (i >= 0) fav.splice(i, 1); else fav.push(it.ch);
  flash(i >= 0 ? "Quitado de favoritos." : "Añadido a favoritos.");
  guardarCar();
  filter();
  render();
}

/** Supr: en Favoritos o Recientes, lo quita de ahí. */
function quitarCaracter() {
  const it = activeItem();
  if (!it) return;
  const de = it.seccion === "Favoritos" ? "favoritos" : it.seccion === "Recientes" ? "recientes" : null;
  if (!de) return flash("Supr quita de Favoritos o de Recientes.");
  car[de][it.tipo] = car[de][it.tipo].filter((c) => c !== it.ch);
  guardarCar();
  filter();
  render();
}

/** Tab en un emoji con tonos: elegir el tono. */
function tonosCaracter() {
  const it = activeItem();
  if (!it?.tonos) return false;
  const base = Caracteres.cargados.emojis?.porCaracter.get(it.base);
  const variantes = [base?.ch || it.base, ...it.tonos];
  const nombres = ["Sin tono", "Claro", "Claro medio", "Medio", "Oscuro medio", "Oscuro"];
  menuMode = "menu";
  menuItems = variantes.map((ch, n) => ({
    label: `${ch}  ${nombres[n]}`, current: n === (settings?.tono_piel || 0),
    run: () => { picked = []; view[active].it = { ...it, ch, key: `c:${ch}` }; pegarCaracteres(false); },
  }));
  menuActive = settings?.tono_piel || 0;
  const li = $list.querySelector("li.activo");
  const r = li?.getBoundingClientRect() || { left: 40, bottom: 80 };
  showMenu(r.left, r.bottom, buttons(menuItems));
  paintMenu();
  return true;
}

function menuCaracter(it) {
  const fav = car.favoritos[it.tipo].includes(it.ch);
  const m = [
    { label: picked.length ? `Pegar ${picked.length} marcados` : "Pegar", key: "Enter", run: () => pegarCaracteres(false) },
    { label: "Copiar", key: "Mayús Enter", run: () => pegarCaracteres(true) },
  ];
  if (it.tonos) m.push({ label: "Elegir tono…", key: "Tab", run: tonosCaracter });
  m.push("-");
  m.push({ label: picked.includes(it.key) ? "Desmarcar" : "Marcar", key: "Espacio", run: toggleMark });
  m.push({ label: fav ? "Quitar de favoritos" : "Añadir a favoritos", key: "Ctrl P", run: favoritoCaracter });
  if (it.seccion === "Recientes" || it.seccion === "Favoritos") m.push({ label: `Quitar de ${it.seccion}`, key: "Supr", run: quitarCaracter });
  return m;
}

/** Teclas en la cuadrícula. Devuelve true si la tecla era suya. */
function teclaCaracteres(e) {
  const k = e.key, ctrl = e.ctrlKey, alt = e.altKey, shift = e.shiftKey;
  const libre = navegando || !queryText; // sin texto que editar, las flechas laterales mueven
  const hecho = () => { e.preventDefault(); return true; };
  if (k === "ArrowRight" && libre && !ctrl) { navegando = true; activarCelda(active + 1); return hecho(); }
  if (k === "ArrowLeft" && libre && !ctrl) { navegando = true; activarCelda(active - 1); return hecho(); }
  if ((k === "ArrowDown" || k === "ArrowUp") && !ctrl) {
    navegando = true;
    activarCelda(celdaVertical(k === "ArrowDown" ? 1 : -1));
    return hecho();
  }
  if (k === "PageDown" || k === "PageUp") {
    navegando = true;
    let i = active;
    for (let n = 0; n < 4; n++) { $list.querySelector("li.activo")?.classList.remove("activo"); active = i; i = celdaVertical(k === "PageDown" ? 1 : -1); }
    activarCelda(i);
    return hecho();
  }
  if (ctrl && (k === "Home" || k === "End")) { activarCelda(k === "End" ? view.length - 1 : 0); return hecho(); }
  if ((ctrl && e.code === "Space") || (k === " " && !ctrl && !alt && libre)) { toggleMark(); return hecho(); }
  if (k === "Enter") { pegarCaracteres(shift); return hecho(); }
  if (k === "Tab" && !ctrl) { tonosCaracter(); return hecho(); }
  if (ctrl && e.code === "KeyP") { favoritoCaracter(); return hecho(); }
  if (k === "Delete" && ($q.selectionStart === $q.value.length || shift)) { quitarCaracter(); return hecho(); }
  if (ctrl && ["KeyS", "KeyE", "KeyT", "KeyK"].includes(e.code)) {
    flash("Eso no se aplica a emojis y símbolos.");
    return hecho();
  }
  return false;
}

listen("modo", (m) => abrirModo(m));

function abrirModo(m) {
  if (!m) return;
  closeMenu();
  if (!$ajustes.hidden) closeSettings();
  scope = "todo";
  picked = [];
  $q.value = m;
  navegando = false;
  active = 0;
  carLeido = false;
  filter();
  render();
  $q.focus();
}

/* ---------- Teclado ---------- */

document.addEventListener("keydown", (e) => {
  const k = e.key;
  const ctrl = e.ctrlKey, alt = e.altKey, shift = e.shiftKey;

  // Menús abiertos.
  if (!$menu.hidden) {
    const nav = k === "ArrowDown" || k === "ArrowUp" || k === "Enter" || k === "Escape" || k === "Tab";
    if ((menuMode === "picker" || menuMode === "palette") && !nav) return; // se escribe en el buscador
    e.preventDefault();
    if (k === "Escape" || k === "ContextMenu" || (shift && k === "F10")) { closeMenu(); return; }
    if (!menuItems.length) return;
    if (menuMode === "destino" && /^[psn]$/i.test(k)) {
      const n = menuItems.findIndex((m) => m.key.toLowerCase() === k.toLowerCase());
      if (n >= 0) runMenu(n);
      return;
    }
    if (k === "ArrowDown" || (k === "Tab" && !shift)) { menuActive = (menuActive + 1) % menuItems.length; paintMenu(); }
    else if (k === "ArrowUp" || (k === "Tab" && shift)) { menuActive = (menuActive - 1 + menuItems.length) % menuItems.length; paintMenu(); }
    else if (k === "Enter" && menuMode === "palette") runPalette(menuActive, ctrl ? "sustituir" : alt ? "nuevo" : shift ? "pegar" : null);
    else if (k === "Enter" || (k === " " && menuMode !== "picker")) runMenu(menuActive);
    return;
  }

  if (ctrl && k === ",") {
    e.preventDefault();
    $ajustes.hidden ? openSettings() : closeSettings();
    return;
  }

  if (!$ajustes.hidden) {
    if (k === "Escape") { e.preventDefault(); closeSettings(); }
    else if (ctrl && e.code === "KeyQ") { e.preventDefault(); call("quit"); }
    return;
  }

  if (editing) {
    if (k === "Escape") { e.preventDefault(); closeEditor(); }
    else if ((ctrl && k === "Enter") || (ctrl && e.code === "KeyS")) { e.preventDefault(); saveEditor(); }
    return;
  }

  if (ficha) {
    e.preventDefault();
    fichaKey(e);
    return;
  }

  if (k === "ContextMenu" || (shift && k === "F10")) {
    e.preventDefault();
    const li = $list.querySelector(`li[data-i="${active}"]`);
    if (li) {
      const r = li.getBoundingClientRect();
      openMenu(r.left + 40, r.bottom);
    }
    return;
  }

  if (ctrl && k === "Tab") { e.preventDefault(); cycleScope(shift ? -1 : 1); return; }

  if (esCaracteres(effScope) && teclaCaracteres(e)) return;

  if (k === "ArrowDown" || k === "ArrowUp") {
    e.preventDefault();
    if (ctrl) reorderActive(k === "ArrowDown" ? 1 : -1);
    else move(k === "ArrowDown" ? 1 : -1, shift);
  } else if (k === "PageDown" || k === "PageUp") {
    // Una página de lo que se ve.
    e.preventDefault();
    move((k === "PageDown" ? 1 : -1) * filasVisibles(), shift);
  } else if ((k === "Home" || k === "End") && (ctrl || navegando || !$q.value)) {
    // Inicio y Fin van al primero y al último; mientras se escribe, mueven el
    // cursor del buscador (Ctrl Inicio y Ctrl Fin van siempre a la lista).
    e.preventDefault();
    move(k === "End" ? view.length : -view.length, shift);
  } else if (k === " " && shift && !ctrl && !alt && (navegando || !$q.value)) {
    // Como en DOCFiles: Espacio marca y Mayús Espacio enseña. En una persona, Tab abre la ficha y esto, la vista previa.
    e.preventDefault();
    if (!e.repeat) togglePreview();
  } else if ((ctrl && e.code === "Space") || (k === " " && !ctrl && !alt && (navegando || !$q.value))) {
    // Espacio marca si no se está escribiendo una búsqueda (o tras moverse con las flechas).
    e.preventDefault();
    toggleMark();
  } else if (k === "Enter") {
    e.preventDefault();
    if (alt && shift) paste("form");
    else if (ctrl && shift) paste("parrafos");
    else if (alt) paste("seguido");
    else if (ctrl) paste("lineas");
    else pasteMain(shift);
  } else if (k === "Tab") {
    e.preventDefault();
    if (!openFicha()) togglePreview();
  } else if (ctrl && e.code === "KeyP") {
    e.preventDefault();
    togglePin();
  } else if (ctrl && e.code === "KeyS") {
    e.preventDefault();
    openPicker();
  } else if (ctrl && e.code === "KeyK") {
    e.preventDefault();
    openPalette();
  } else if (ctrl && e.code === "KeyT") {
    e.preventDefault();
    translateActive();
  } else if (ctrl && e.code === "KeyE") {
    e.preventDefault();
    openEditor();
  } else if (ctrl && e.code === "KeyQ") {
    e.preventDefault();
    call("quit");
  } else if (ctrl && e.code === "KeyR") {
    e.preventDefault();
    status.portal = "pendiente";
    renderFooter();
    call("connect_portal").catch(() => {});
  } else if (k === "Delete" && ($q.selectionStart === $q.value.length || shift)) {
    e.preventDefault();
    deleteActive();
  } else if (k === "Escape") {
    e.preventDefault();
    if (picked.length) { picked = []; anchor = null; render(); }
    else if ($q.value) { $q.value = ""; active = 0; filter(); render(); }
    else if (scope !== "todo") setScope("todo");
    else call("hide");
  }
});

$q.addEventListener("input", () => { navegando = false; active = 0; ficha = null; filter(); render(); });

/* ---------- Ratón ---------- */

$list.addEventListener("mousedown", (e) => {
  const li = e.target.closest("li[data-i]");
  if (!li) return;
  e.preventDefault(); // no quitar el foco al buscador
  active = Number(li.dataset.i);
  ficha = null;
  navegando = true;
  if (e.ctrlKey) toggleMark(); else render();
});

$list.addEventListener("dblclick", (e) => {
  if (!e.target.closest("li[data-i]")) return;
  if (esCaracteres(effScope)) pegarCaracteres(false); else pasteMain(false);
});

$preview.addEventListener("mousedown", (e) => {
  const li = e.target.closest("li[data-f]");
  if (!li || !ficha) return;
  e.preventDefault();
  ficha.idx = Number(li.dataset.f);
  if (e.ctrlKey) {
    const n = ficha.picked.indexOf(ficha.idx);
    if (n >= 0) ficha.picked.splice(n, 1); else ficha.picked.push(ficha.idx);
  }
  renderFicha(activeItem());
});

$preview.addEventListener("dblclick", (e) => {
  if (e.target.closest("li[data-f]") && ficha) fichaPaste("uno");
});

/* ---------- Eventos del núcleo ---------- */

listen("clip", (clip) => {
  hist = hist.filter((h) => h.id !== clip.id);
  const at = hist.findIndex((h) => h.used <= clip.used);
  hist.splice(at < 0 ? hist.length : at, 0, clip);
  fullCache.delete(`h:${clip.id}`);
  rebuild();
  render();
});

listen("removed", (ids) => {
  const gone = new Set(ids);
  hist = hist.filter((h) => !gone.has(h.id));
  rebuild();
  render();
});

listen("biblioteca", (snap) => {
  lib = snap;
  [...fullCache.keys()].filter((k) => k.startsWith("b:")).forEach((k) => fullCache.delete(k));
  rebuild();
  render();
  if (!$ajustes.hidden) { renderCats(); renderLibraryInfo(); }
});

listen("abrir-ajustes", () => openSettings());

listen("ajustes", (s) => {
  // Ajustes compartidos cambiados en otro equipo.
  settings = s;
  applyTheme();
  if (!$ajustes.hidden) fillSettings();
});

listen("doctext", (snap) => {
  doc = snap;
  rebuild();
  render();
  if (!$ajustes.hidden) { $("estado-doctext").textContent = doc.estado; renderLibraryInfo(); }
});

listen("status", (s) => { status = s; renderFooter(); paintUpdate(); });

/* ---------- Actualizaciones ----------
   Rust mira al arrancar si hay una compilación nueva; aquí solo se avisa y
   se actualiza cuando se pide. */
let versionInstalada = "";

function fechaCorta(iso) {
  const d = iso ? new Date(iso) : null;
  return d && !isNaN(d) ? d.toLocaleDateString("es-ES", { day: "numeric", month: "long", year: "numeric" }) : "";
}

/** Las notas de la versión (Markdown sencillo de CHANGELOG.md) como HTML. */
function notasHtml(md) {
  let html = "", lista = false;
  const cerrar = () => { if (lista) { html += "</ul>"; lista = false; } };
  for (const linea of String(md || "").split("\n")) {
    const t = linea.trim();
    const inline = (x) => esc(x).replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>").replace(/`(.+?)`/g, "<code>$1</code>");
    if (/^#{1,6}\s/.test(t)) { cerrar(); html += `<h4>${inline(t.replace(/^#+\s*/, ""))}</h4>`; }
    else if (/^[-*]\s/.test(t)) { if (!lista) { html += "<ul>"; lista = true; } html += `<li>${inline(t.slice(2))}</li>`; }
    else if (t) { cerrar(); html += `<p>${inline(t)}</p>`; }
  }
  cerrar();
  return html;
}

function paintUpdate() {
  const n = status?.actualizacion, msg = status?.actualizando;
  const detalle = n ? [`Versión ${n.version} disponible`, fechaCorta(n.fecha), size(n.tamano)].filter(Boolean).join(" · ") + "." : "";
  $("estado-actualizacion").textContent = msg || detalle;
  $("actualizar-ajustes").hidden = !n || Boolean(msg?.startsWith("Descargando"));
  const notas = $("notas-version");
  notas.hidden = !n?.notas;
  notas.innerHTML = n?.notas ? `<p class="tenue">Novedades de la ${esc(n.version)} (instalada: ${esc(versionInstalada.split(" ")[0])}):</p>` + notasHtml(n.notas) : "";
}
const pedirActualizacion = () => call("actualizar").catch((e) => flash(String(e)));
document.querySelector("footer").addEventListener("mousedown", (e) => { if (e.target.closest("button")) e.preventDefault(); });
document.querySelector("footer").addEventListener("click", (e) => {
  if (e.target.closest('[data-accion="actualizar"]')) pedirActualizacion();
});
$("actualizar-ajustes").addEventListener("click", pedirActualizacion);
$("ver-versiones").addEventListener("click", () => call("abrir_versiones", { url: status?.actualizacion?.pagina || null }).catch((e) => flash(String(e))));
$("buscar-actualizacion").addEventListener("click", () => {
  $("estado-actualizacion").textContent = "Comprobando…";
  call("buscar_actualizaciones");
});

listen("shown", () => {
  closeMenu();
  if (editing) closeEditor();
  if (ficha) closeFicha();
  if (!$ajustes.hidden) closeSettings();
  $q.focus();
  $q.select();
});

window.addEventListener("focus", () => { if ($ajustes.hidden && !editing) $q.focus(); });

(async () => {
  const ini = await call("initial");
  versionInstalada = ini?.version || "";
  if (ini) {
    hist = ini.historial;
    lib = ini.biblioteca;
    doc = ini.doctext;
    status = ini.status;
    settings = ini.settings;
    $("version").textContent = `DOClipboard ${ini.version}`;
    document.querySelectorAll(".solo-windows").forEach((el) => (el.hidden = ini.plataforma !== "windows"));
    document.querySelectorAll(".solo-linux").forEach((el) => (el.hidden = ini.plataforma !== "linux"));
    portable = ini.portable || null;
    document.querySelectorAll(".solo-portable").forEach((el) => (el.hidden = !portable));
    document.querySelectorAll(".solo-instalado").forEach((el) => (el.hidden = Boolean(portable)));
    $("portable-carpeta").textContent = portable || "";
    for (const so of ["linux", "windows"]) $form.elements[`carpeta_doctext_${so}`].classList.toggle("inactiva", so !== ini.plataforma);
  }
  applyTheme();
  rebuild();
  render();
  if (ini?.modo) abrirModo(ini.modo);
  $q.focus();
  // Si la interfaz se había cerrado para liberar memoria, ya se puede mostrar.
  call("lista");
})();
