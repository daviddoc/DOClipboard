// Panel de DOClipboard para Android: el mismo en la app (modo «app») y en el
// teclado (modo «teclado»). Habla con Android a través de window.android
// (Puente.java) y con el núcleo en Rust con android.llamar(orden, json).
// La búsqueda difusa (fold, score, esc) es la del escritorio: busqueda.js.
"use strict";

const params = new URLSearchParams(location.search);
const MODO = params.get("modo") === "teclado" ? "teclado" : "app";
document.documentElement.dataset.modo = MODO;
document.documentElement.dataset.tema = params.get("tema") || (matchMedia("(prefers-color-scheme: light)").matches ? "claro" : "oscuro");

const A = window.android;
const $ = (id) => document.getElementById(id);

const DOC_CATS = { etiquetas: { name: "Etiquetas", icon: "#" }, snippets: { name: "Snippets", icon: "/" }, personas: { name: "Personas", icon: "@" } };
const PREFIX = { "#": "etiquetas", "/": "snippets", "@": "personas", ":": "emojis", ";": "simbolos" };
// Emojis y símbolos (caracteres.js, compartido con el escritorio).
const CHAR_SCOPES = { emojis: { name: "Emojis", icon: ":" }, simbolos: { name: "Símbolos", icon: ";" } };
const esCaracteres = (sc) => sc in CHAR_SCOPES;
let queryText = "";
// Iconos con el trazo de los de DOCText (24×24, línea de 2, puntas redondas).
const ico = (d) => `<svg class="ico" viewBox="0 0 24 24" aria-hidden="true">${d}</svg>`;
const ICO = {
  pin: '<path d="M12 17v5"/><path d="M9 10.8a2 2 0 0 1-1.1 1.8l-1.8.9A2 2 0 0 0 5 15.2V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.8a2 2 0 0 0-1.1-1.8l-1.8-.9a2 2 0 0 1-1.1-1.8V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/>',
  ocultar: '<path d="M6 9l6 6 6-6"/>',
  borrar: '<path d="M10 5a2 2 0 0 0-1.3.5l-6.3 5.7a1 1 0 0 0 0 1.5l6.3 5.8A2 2 0 0 0 10 19h10a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2z"/><path d="M12 9l6 6M18 9l-6 6"/>',
  usar: '<path d="M9 10l-5 5 5 5"/><path d="M20 4v7a4 4 0 0 1-4 4H4"/>',
};
const PIN = `<svg class="ico pin" viewBox="0 0 24 24" aria-label="Fijado">${ICO.pin}</svg>`;
const ALTURAS = [[46, "Media"], [60, "Alta"], [75, "Muy alta"], [92, "Hasta arriba"]];
const USADOS = 8;

let lib = { items: [], cats: [] };
let doc = { items: [], estado: "", carpeta: "" };
let all = [];
let view = [];
let terms = [];
let scope = "todo";
let effScope = "todo";
let query = "";
let hoja = null;          // { tipo: "ficha" | "texto", it, marcados: [], texto }
let numeros = false;      // teclado reducido: números y signos

/* ---------- Núcleo y datos ---------- */

function nucleo(orden, args) {
  const r = JSON.parse(A.llamar(orden, args ? JSON.stringify(args) : ""));
  if (r.error) throw new Error(r.error);
  return r.ok;
}

function cargar(orden) {
  try {
    const d = nucleo(orden);
    lib = d.biblioteca;
    doc = d.doctext;
  } catch (e) {
    aviso(e.message);
  }
  leerFavoritos();
  rebuild();
  render();
}

const catName = (id) => lib.cats.find((c) => c.id === id)?.nombre || "Sin categoría";

function rebuild() {
  all = [
    ...lib.items.map((i) => ({ ...i, key: `b:${i.id}`, src: "b", catName: catName(i.cat) })),
    ...doc.items.map((d) => ({
      key: d.key, src: "d", kind: d.cat, cat: d.cat, catName: DOC_CATS[d.cat].name,
      title: d.title, text: d.text, insert: d.insert, detail: d.detail, fields: d.fields,
    })),
  ];
}

/* ---------- Items más usados (en este dispositivo) ---------- */

function leerUsos() {
  try { return JSON.parse(localStorage.getItem("usos") || "{}"); } catch { return {}; }
}

function anotarUso(key) {
  const u = leerUsos();
  u[key] = { n: (u[key]?.n || 0) + 1, t: Date.now() };
  // Solo los 200 más recientes.
  const claves = Object.keys(u).sort((a, b) => u[b].t - u[a].t);
  for (const k of claves.slice(200)) delete u[k];
  try { localStorage.setItem("usos", JSON.stringify(u)); } catch { /* sin espacio: no pasa nada */ }
}

const volverSolo = () => localStorage.getItem("volverSolo") !== "no";

/* ---------- Búsqueda ---------- */

function inScope(it, sc) {
  if (sc === "todo") return true;
  if (sc === "sin") return it.src === "b" && !it.cat;
  if (sc.startsWith("cat:")) return it.src === "b" && it.cat === sc.slice(4);
  return it.src === "d" && it.cat === sc;
}

function hayOf(it) {
  if (it._hay === undefined) {
    const parts = [it.title, it.kind === "image" ? "imagen" : it.text, it.detail, it.catName];
    if (it.fields) parts.push(...it.fields.map((f) => f[1]));
    it._hay = fold(parts.filter(Boolean).join("\n"));
  }
  return it._hay;
}

function parseQuery() {
  let text = query;
  effScope = scope;
  if (query.startsWith(" ")) text = query.trimStart();
  else if (PREFIX[query[0]]) { effScope = PREFIX[query[0]]; text = query.slice(1); }
  queryText = text;
  terms = fold(text.trim()).split(/\s+/).filter(Boolean);
}

function filter() {
  parseQuery();
  if (esCaracteres(effScope)) return filtrarCaracteres();
  const pool = all.filter((it) => inScope(it, effScope));
  const usos = leerUsos();
  view = [];
  if (!terms.length) {
    const libOrder = (a, b) => {
      const ia = lib.cats.findIndex((c) => c.id === a.cat), ib = lib.cats.findIndex((c) => c.id === b.cat);
      return (ia < 0 ? 1e9 : ia) - (ib < 0 ? 1e9 : ib) || a.orden - b.orden;
    };
    if (effScope === "todo") {
      const usados = pool.filter((i) => usos[i.key]).sort((a, b) => usos[b.key].t - usos[a.key].t).slice(0, USADOS);
      const ya = new Set(usados.map((i) => i.key));
      const fijados = pool.filter((i) => i.pinned && !ya.has(i.key)).sort((a, b) => a.orden_fijado - b.orden_fijado);
      fijados.forEach((i) => ya.add(i.key));
      const resto = pool.filter((i) => !ya.has(i.key));
      seccion("Más usados", usados);
      seccion("Fijados", fijados);
      seccion("Biblioteca", resto.filter((i) => i.src === "b").sort(libOrder));
      for (const c of Object.keys(DOC_CATS)) seccion(DOC_CATS[c].name, resto.filter((i) => i.src === "d" && i.cat === c));
    } else {
      const list = effScope === "sin" || effScope.startsWith("cat:") ? pool.sort((a, b) => a.orden - b.orden) : pool;
      list.forEach((it) => view.push({ it }));
    }
    return;
  }
  const scored = [];
  for (const it of pool) {
    const hay = hayOf(it);
    let total = 0;
    for (const t of terms) {
      const s = score(hay, t);
      if (!s) { total = 0; break; }
      total += s;
    }
    if (total) scored.push({ it, s: total + (it.pinned ? 5 : 0) + Math.min(usos[it.key]?.n || 0, 10) });
  }
  scored.sort((a, b) => b.s - a.s);
  view = scored;
}

function seccion(nombre, items) {
  if (!items.length) return;
  view.push({ sep: nombre });
  items.forEach((it) => view.push({ it }));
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

function firstLine(text) {
  const lines = (text || "").split("\n");
  const hitLine = terms.length ? lines.find((l) => fold(l).includes(terms[0])) : null;
  return (hitLine || lines.find((l) => l.trim()) || "").trim().slice(0, 200);
}

function rowHtml(v, i) {
  if (v.sep) return `<li class="seccion">${esc(v.sep)}</li>`;
  const it = v.it;
  // Una sola columna a la izquierda: el icono de DOCText o, si está fijado, el pin.
  const icon = it.src === "d" ? DOC_CATS[it.cat].icon : it.pinned ? PIN : "";
  let l1, l2 = "", lead = "", tail = "";
  if (it.kind === "image") {
    lead = it.thumb ? `<img class="mini" src="${it.thumb}" alt="">` : "";
    l1 = it.title ? highlight(it.title) : "Imagen";
    l2 = esc(it.catName);
  } else if (it.src === "d" && it.cat === "personas") {
    l1 = highlight(it.title || "");
    l2 = it.detail ? highlight(it.detail) : "";
    tail = `<button class="mas" type="button" data-campos="${i}">Campos</button>`;
  } else if (it.title) {
    l1 = `<span class="titulo">${highlight(it.title)}</span>`;
    l2 = highlight(firstLine(it.text));
  } else {
    l1 = highlight(firstLine(it.text));
    l2 = it.src === "b" ? esc(it.catName) : "";
  }
  return `<li class="item" data-i="${i}" role="option">` +
    `<span class="icono" aria-hidden="true">${icon}</span>${lead}` +
    `<span class="cuerpo"><span class="linea1">${l1}</span>${l2 ? `<span class="linea2">${l2}</span>` : ""}</span>` +
    `${tail}</li>`;
}

function render() {
  filter();
  renderAmbitos();
  $("qfalso").textContent = query;
  $("limpiar").hidden = !query;
  const $l = $("lista");
  if (esCaracteres(effScope)) return pintarCaracteres($l);
  $l.classList.remove("rejilla");
  if (!all.length) {
    $l.innerHTML = MODO === "app"
      ? `<li class="vacio">Aún no hay datos.<br>Importa tus etiquetas, snippets, personas y categorías.<br><button type="button" data-accion="ajustes">Importar datos</button></li>`
      : `<li class="vacio">Aún no hay datos. Abre la app DOClipboard para importarlos.</li>`;
    return;
  }
  if (!view.length) {
    $l.innerHTML = `<li class="vacio">Nada coincide con «${esc(query.trim())}».</li>`;
    return;
  }
  $l.innerHTML = view.map(rowHtml).join("");
  $l.scrollTop = 0;
}

function renderAmbitos() {
  const out = [{ id: "todo", name: "Todo" }];
  for (const [id, c] of Object.entries(CHAR_SCOPES)) out.push({ id, name: c.name, icon: c.icon });
  for (const c of lib.cats) out.push({ id: `cat:${c.id}`, name: c.nombre });
  if (lib.items.some((i) => !i.cat)) out.push({ id: "sin", name: "Sin categoría" });
  for (const [id, c] of Object.entries(DOC_CATS)) {
    if (doc.items.some((d) => d.cat === id)) out.push({ id, name: c.name, icon: c.icon });
  }
  $("ambitos").innerHTML = out.map((s) =>
    `<button class="ambito" type="button" data-ambito="${esc(s.id)}" aria-pressed="${s.id === effScope}">${s.icon ? `<b>${s.icon}</b>` : ""}${esc(s.name)}</button>`).join("");
  $("ambitos").querySelector('[aria-pressed="true"]')?.scrollIntoView({ inline: "nearest", block: "nearest" });
}

/* ---------- Usar un item ---------- */

function hoy() {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

function contenido(it) {
  return nucleo("contenido", { key: it.key, hoy: hoy() });
}

function usar(it) {
  if (it.kind === "image") return aviso("Las imágenes aún no se pueden pegar desde el móvil.");
  let c;
  try { c = contenido(it); } catch (e) { return aviso(e.message); }
  anotarUso(it.key);
  entregar(c.texto, c.html);
}

function entregar(texto, html) {
  if (MODO === "teclado") {
    A.insertar(texto);
    if (volverSolo()) A.volver();
  } else {
    A.copiar(texto, html || "");
    aviso("Copiado");
  }
}

/* ---------- Hoja: ficha de persona o texto completo ---------- */

function abrirFicha(it) {
  hoja = { tipo: "ficha", it, marcados: [] };
  pintarHoja();
}

function abrirTexto(it) {
  if (it.kind === "image") return aviso("Las imágenes aún no se pueden pegar desde el móvil.");
  let c;
  try { c = contenido(it); } catch (e) { return aviso(e.message); }
  hoja = { tipo: "texto", it, texto: c.texto, html: c.html };
  pintarHoja();
}

function cerrarHoja() {
  hoja = null;
  $("hoja").hidden = true;
}

function pintarHoja() {
  const h = hoja;
  $("hoja").hidden = false;
  $("hoja-nombre").textContent = h.tipo === "tonos" ? h.it.nombre : h.it.title || (h.it.kind === "image" ? "Imagen" : firstLine(h.it.text));
  $("hoja-detalle").textContent = h.tipo === "tonos" ? "Elige el tono" : h.tipo === "ficha" ? (h.it.detail || "") : h.it.catName || "";
  const verbo = MODO === "teclado" ? "Escribir" : "Copiar";
  if (h.tipo === "ficha") {
    $("hoja-ayuda").hidden = false;
    $("hoja-ayuda").textContent = MODO === "teclado"
      ? "Toca los campos en el orden en que quieras pegarlos. «Formulario» escribe uno, pasa al campo siguiente y sigue."
      : "Toca los campos en el orden en que quieras copiarlos.";
    $("hoja-texto").hidden = true;
    $("campos").hidden = false;
    $("campos").innerHTML = h.it.fields.map(([campo, valor], i) => {
      const n = h.marcados.indexOf(i);
      return `<li data-campo="${i}" class="${n >= 0 ? "marcado" : ""}"><span class="num">${n >= 0 ? n + 1 : ""}</span>` +
        `<span class="campo">${esc(campo)}</span><span class="valor">${esc(valor)}</span></li>`;
    }).join("");
    const nada = h.marcados.length === 0;
    $("hoja-acciones").innerHTML =
      `<button type="button" data-hoja="nombre">${verbo} «@»</button>` +
      `<button type="button" class="principal" data-hoja="lineas" ${nada ? "disabled" : ""}>${verbo}${h.marcados.length > 1 ? ` (${h.marcados.length})` : ""}</button>` +
      (MODO === "teclado" ? `<button type="button" data-hoja="formulario" ${nada ? "disabled" : ""}>Formulario</button>` : "");
  } else if (h.tipo === "tonos") {
    $("hoja-ayuda").hidden = true;
    $("campos").hidden = true;
    $("hoja-texto").hidden = true;
    $("hoja-acciones").innerHTML = h.variantes.map((ch, i) =>
      `<button type="button" class="tono" data-hoja="tono:${i}" aria-label="${["Sin tono", "Claro", "Claro medio", "Medio", "Oscuro medio", "Oscuro"][i]}">${ch}</button>`).join("");
  } else {
    $("hoja-ayuda").hidden = true;
    $("campos").hidden = true;
    $("hoja-texto").hidden = false;
    $("hoja-texto").textContent = h.texto;
    $("hoja-acciones").innerHTML = `<button type="button" class="principal" data-hoja="todo">${verbo}</button>`;
  }
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function accionHoja(accion) {
  const h = hoja;
  if (!h) return;
  if (accion.startsWith("tono:")) {
    const ch = h.variantes[+accion.slice(5)];
    cerrarHoja();
    return usarCaracter({ ...h.it, ch });
  }
  if (accion === "todo") {
    anotarUso(h.it.key);
    cerrarHoja();
    return entregar(h.texto, h.html);
  }
  if (accion === "nombre") {
    cerrarHoja();
    return usar(h.it);
  }
  const valores = h.marcados.map((i) => h.it.fields[i][1]);
  if (!valores.length) return;
  anotarUso(h.it.key);
  cerrarHoja();
  if (accion === "lineas") return entregar(valores.join("\n"));
  // Formulario: escribir, campo siguiente, escribir… Cada campo tiene su conexión:
  // hay que esperar a que la app de destino pase el foco.
  for (let k = 0; k < valores.length; k++) {
    A.insertar(valores[k]);
    if (k < valores.length - 1) {
      await sleep(120);
      A.siguiente();
      await sleep(350);
    }
  }
  if (volverSolo()) A.volver();
}

/* ---------- Teclado reducido (modo teclado) ---------- */

const LETRAS = ["qwertyuiop", "asdfghjklñ", "▾zxcvbnm⌫"];
const SIGNOS = ["1234567890", "-_.,:;()'\"", "▾!?¿¡%+=&⌫"];

function pintarTeclas() {
  const filas = (numeros ? SIGNOS : LETRAS).map((f) =>
    `<div class="fila-teclas">${Array.from(f).map((k) => {
      if (k === "▾") return `<button class="tecla media" type="button" data-tecla="ocultar" aria-label="Ocultar el teclado">${ico(ICO.ocultar)}</button>`;
      if (k === "⌫") return `<button class="tecla media" type="button" data-tecla="borrar" aria-label="Borrar">${ico(ICO.borrar)}</button>`;
      return `<button class="tecla" type="button" data-tecla="${esc(k)}">${esc(k)}</button>`;
    }).join("")}</div>`).join("");
  $("teclas").innerHTML = filas +
    `<div class="fila-teclas">` +
    `<button class="tecla media" type="button" data-tecla="cambiar">${numeros ? "abc" : "123"}</button>` +
    `<button class="tecla prefijo" type="button" data-tecla="#">#</button>` +
    `<button class="tecla prefijo" type="button" data-tecla="/">/</button>` +
    `<button class="tecla prefijo" type="button" data-tecla="@">@</button>` +
    `<button class="tecla ancha" type="button" data-tecla=" " aria-label="Espacio">espacio</button>` +
    `<button class="tecla media" type="button" data-tecla="usar" aria-label="Usar el primero">${ico(ICO.usar)}</button>` +
    `</div>`;
}

function mostrarTeclas(si) {
  $("teclas").hidden = !si;
  $("caja").classList.toggle("escribiendo", si);
  $("panel").classList.toggle("con-teclas", si);
  if (si) pintarTeclas();
}

function tecla(k) {
  if (k === "ocultar") return mostrarTeclas(false);
  if (k === "cambiar") { numeros = !numeros; return pintarTeclas(); }
  if (k === "borrar") query = Array.from(query).slice(0, -1).join("");
  else if (k === "usar") { const v = view.find((x) => x.it); if (v) usar(v.it); return; }
  else query += k;
  render();
}

/* ---------- Ajustes (modo app) ---------- */

function abrirAjustes() {
  $("ajustes").hidden = false;
  pintarAjustes();
}

function pintarAjustes() {
  if ($("ajustes").hidden) return;
  let e = {};
  try { e = JSON.parse(A.estado()); } catch { /* sin estado */ }
  $("version").textContent = e.version ? `Versión ${e.version}` : "";
  const origen = e.carpeta ? `Carpeta: ${e.carpeta}` : e.archivos ? `${e.archivos} archivos elegidos` : "Sin datos elegidos todavía.";
  const items = lib.items.length;
  const cuenta = `${lib.cats.length} categorías y ${items} ${items === 1 ? "item" : "items"} en la biblioteca.`;
  const cuando = e.ultima ? `Actualizado: ${new Date(e.ultima).toLocaleString("es-ES", { dateStyle: "short", timeStyle: "short" })}` : "";
  $("datos-estado").textContent = [origen, cuenta, `DOCText: ${doc.estado || "sin datos."}`, cuando].filter(Boolean).join("\n");
  $("teclado-estado").innerHTML = e.tecladoActivo
    ? `<span class="ok">Teclado activado.</span>${e.tecladoActual ? " Es el teclado que se está usando." : ""}`
    : "El teclado DOClipboard aún no está activado.";
  $("b-activar").textContent = e.tecladoActivo ? "Ajustes de teclados" : "Activar el teclado DOClipboard";
  $("o-volver").checked = volverSolo();
  $("o-tono").value = localStorage.getItem("tono") || "0";
  pintarAlturas();
}

/* ---------- Altura del teclado ---------- */

const alturaActual = () => { try { return A.altura(); } catch { return 60; } };

function pintarAlturas() {
  const h = alturaActual();
  $("alturas").innerHTML = ALTURAS.map(([v, n]) =>
    `<button type="button" data-altura="${v}" aria-pressed="${v === h}">${n}</button>`).join("");
}

function siguienteAltura() {
  const h = alturaActual();
  const i = ALTURAS.findIndex(([v]) => v === h);
  const [v, n] = ALTURAS[(i + 1) % ALTURAS.length];
  A.ponerAltura(v);
  aviso(`Altura: ${n.toLowerCase()}`, 1200);
}

/* ---------- Actualizaciones (modo app) ---------- */

let nuevaVersion = null, descargando = false;

const megas = (b) => `${(b / 1048576).toFixed(1).replace(".", ",")} MB`;
const fechaCorta = (iso) => { const d = new Date(iso); return isNaN(d) ? "" : d.toLocaleDateString("es-ES", { day: "numeric", month: "long", year: "numeric" }); };

/** Las notas de la versión (Markdown sencillo de CHANGELOG.md) como HTML. */
function notasHtml(md) {
  let html = "", lista = false;
  const cerrar = () => { if (lista) { html += "</ul>"; lista = false; } };
  const inline = (x) => esc(x).replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>").replace(/`(.+?)`/g, "<code>$1</code>");
  for (const linea of String(md || "").split("\n")) {
    const t = linea.trim();
    if (/^#{1,6}\s/.test(t)) { cerrar(); html += `<h3>${inline(t.replace(/^#+\s*/, ""))}</h3>`; }
    else if (/^[-*]\s/.test(t)) { if (!lista) { html += "<ul>"; lista = true; } html += `<li>${inline(t.slice(2))}</li>`; }
    else if (t) { cerrar(); html += `<p>${inline(t)}</p>`; }
  }
  cerrar();
  return html;
}

function pintarActualizacion() {
  const n = nuevaVersion;
  $("actualizacion").hidden = !n || MODO !== "app";
  $("actualizacion").classList.remove("fallo");
  $("b-descargar").hidden = false;
  $("b-descargar").textContent = "Descargar";
  if (n) $("actualizacion-texto").textContent = `Versión ${n.version} disponible (${megas(n.tamano)})`;
  $("actualizacion-estado").textContent = n
    ? `Versión ${n.version} disponible · ${fechaCorta(n.fecha)} · ${megas(n.tamano)} (instalada: ${n.instalada}).` : "";
  $("notas-version").hidden = !n?.notas;
  $("notas-version").innerHTML = n?.notas ? notasHtml(n.notas) : "";
}

$("b-descargar").addEventListener("click", () => {
  if (!nuevaVersion || descargando) return;
  A.descargarActualizacion();
});
// Tocar el aviso (fuera del botón) lleva a Ajustes, donde están las novedades.
$("actualizacion-texto").addEventListener("click", () => abrirAjustes());
$("b-buscar-act").addEventListener("click", () => {
  $("actualizacion-estado").textContent = "Comprobando…";
  A.buscarActualizacion(true);
});
$("b-navegador").addEventListener("click", () => A.actualizacionEnNavegador());

/* ---------- Aviso ---------- */

let avisoTimer = null;
function aviso(texto, ms = 2600) {
  if (!texto) return;
  const el = $("aviso");
  el.textContent = texto;
  el.classList.add("visible");
  clearTimeout(avisoTimer);
  avisoTimer = setTimeout(() => el.classList.remove("visible"), ms);
}

/* ---------- Emojis y símbolos ----------
   Favoritos: los de .doctext/doclipboard/caracteres.json (se editan en el escritorio).
   Recientes: los de este dispositivo. Tocar escribe (o copia, en la app);
   pulsación larga: el tono de un emoji o el nombre de un símbolo. */

let carFavoritos = { emojis: [], simbolos: [] };

function leerFavoritos() {
  try {
    const d = nucleo("caracteres") || {};
    for (const t of Object.keys(CHAR_SCOPES)) {
      carFavoritos[t] = Array.isArray(d.favoritos?.[t]) ? d.favoritos[t].filter((c) => typeof c === "string") : [];
    }
  } catch { /* sin datos todavía */ }
}

function leerRecientes() {
  try { return JSON.parse(localStorage.getItem("car-recientes") || "{}"); } catch { return {}; }
}

function filtrarCaracteres() {
  const tipo = effScope;
  if (!Caracteres.cargados[tipo]) {
    view = [];
    Caracteres.cargar(tipo).then(() => { if (effScope === tipo) render(); }).catch((e) => aviso(e.message));
    return;
  }
  const tono = Number(localStorage.getItem("tono") || 0);
  const res = Caracteres.buscar(tipo, queryText, { favoritos: carFavoritos[tipo], recientes: leerRecientes()[tipo] || [] });
  view = res.map((e) => ({ it: { tipo, ch: tipo === "emojis" && e.tonos ? Caracteres.conTono(e, tono) : e.ch, base: e.ch, nombre: e.nombre, seccion: e.seccion, tonos: e.tonos, cat: e.cat } }));
}

function pintarCaracteres($l) {
  $l.classList.add("rejilla");
  if (!view.length) {
    $l.innerHTML = `<li class="vacio">${Caracteres.cargados[effScope] ? `Nada coincide con «${esc(queryText.trim())}».` : "Cargando…"}</li>`;
    return;
  }
  let html = "", seccion = null;
  view.forEach(({ it }, i) => {
    if (it.seccion !== seccion) {
      seccion = it.seccion;
      if (seccion && !(seccion === "Resultados" && i === 0)) html += `<li class="seccion">${esc(seccion)}</li>`;
    }
    const v = Caracteres.vista(it);
    html += `<li class="celda ${it.tipo}${v.etiqueta ? " invisible" : ""}" data-i="${i}" role="option" aria-label="${esc(it.nombre)}">${esc(it.tipo === "emojis" ? it.ch : v.texto)}</li>`;
  });
  $l.innerHTML = html;
  $l.scrollTop = 0;
}

function usarCaracter(it) {
  const r = leerRecientes();
  r[it.tipo] = Caracteres.anotar(r[it.tipo] || [], [it.ch]);
  try { localStorage.setItem("car-recientes", JSON.stringify(r)); } catch { /* sin espacio */ }
  if (MODO === "teclado") {
    A.insertar(it.ch);
    if (volverSolo()) A.volver();
  } else {
    A.copiar(it.ch, "");
    aviso(`Copiado ${it.ch}`);
  }
}

function verCaracter(it) {
  if (it.tonos) {
    const base = Caracteres.cargados.emojis?.porCaracter.get(it.base)?.ch || it.base;
    hoja = { tipo: "tonos", it, variantes: [base, ...it.tonos] };
    return pintarHoja();
  }
  aviso(`${it.nombre} · ${Caracteres.codigo(it.ch)}`, 4000);
}

/* ---------- Eventos ---------- */

$("lista").addEventListener("click", (e) => {
  if (e.target.closest('[data-accion="ajustes"]')) return abrirAjustes();
  const celda = e.target.closest("li.celda");
  if (celda) return usarCaracter(view[+celda.dataset.i].it);
  const campos = e.target.closest("[data-campos]");
  if (campos) return abrirFicha(view[+campos.dataset.campos].it);
  const li = e.target.closest("li.item");
  if (li) usar(view[+li.dataset.i].it);
});

// Pulsación larga: ficha de la persona o texto completo.
$("lista").addEventListener("contextmenu", (e) => {
  const celda = e.target.closest("li.celda");
  if (celda) { e.preventDefault(); return verCaracter(view[+celda.dataset.i].it); }
  const li = e.target.closest("li.item");
  if (!li) return;
  e.preventDefault();
  const it = view[+li.dataset.i].it;
  if (it.src === "d" && it.cat === "personas") abrirFicha(it);
  else abrirTexto(it);
});

$("ambitos").addEventListener("click", (e) => {
  const b = e.target.closest("[data-ambito]");
  if (!b) return;
  scope = b.dataset.ambito;
  if (PREFIX[query[0]]) query = query.slice(1);
  render();
});

$("campos").addEventListener("click", (e) => {
  const li = e.target.closest("[data-campo]");
  if (!li || !hoja) return;
  const i = +li.dataset.campo;
  const n = hoja.marcados.indexOf(i);
  if (n >= 0) hoja.marcados.splice(n, 1);
  else hoja.marcados.push(i);
  pintarHoja();
});

$("hoja-acciones").addEventListener("click", (e) => {
  const b = e.target.closest("[data-hoja]");
  if (b && !b.disabled) accionHoja(b.dataset.hoja);
});

$("hoja-cerrar").addEventListener("click", cerrarHoja);
$("ajustes-cerrar").addEventListener("click", () => { $("ajustes").hidden = true; });
$("engranaje").addEventListener("click", abrirAjustes);
$("volver").addEventListener("click", () => A.volver());
$("altura").addEventListener("click", siguienteAltura);
$("alturas").addEventListener("click", (e) => {
  const b = e.target.closest("[data-altura]");
  if (!b) return;
  A.ponerAltura(+b.dataset.altura);
  pintarAlturas();
});
$("limpiar").addEventListener("click", (e) => { e.preventDefault(); query = ""; if (MODO === "app") $("q").value = ""; render(); });

$("q").addEventListener("input", () => { query = $("q").value; render(); });
$("q").addEventListener("keydown", (e) => {
  if (e.key !== "Enter") return;
  e.preventDefault();
  const v = view.find((x) => x.it);
  if (v) usar(v.it);
});

$("caja").addEventListener("click", (e) => {
  if (MODO !== "teclado" || e.target.closest("#limpiar")) return;
  e.preventDefault();
  mostrarTeclas(true);
});

// pointerdown: respuesta inmediata, sin esperar al «click».
$("teclas").addEventListener("pointerdown", (e) => {
  const b = e.target.closest("[data-tecla]");
  if (!b) return;
  e.preventDefault();
  tecla(b.dataset.tecla);
});

$("teclas").addEventListener("contextmenu", (e) => {
  e.preventDefault();
  if (e.target.closest('[data-tecla="borrar"]')) { query = ""; render(); }
});

$("b-carpeta").addEventListener("click", () => A.elegirCarpeta());
$("b-archivos").addEventListener("click", () => A.elegirArchivos());
$("b-actualizar").addEventListener("click", () => { aviso("Actualizando…"); A.actualizar(true); });
$("b-activar").addEventListener("click", () => A.activarTeclado());
$("b-elegir").addEventListener("click", () => A.elegirTeclado());
$("o-volver").addEventListener("change", (e) => localStorage.setItem("volverSolo", e.target.checked ? "si" : "no"));
$("o-tono").addEventListener("change", (e) => { localStorage.setItem("tono", e.target.value); render(); });

$("b-olvidar").addEventListener("click", (e) => {
  const b = e.currentTarget;
  if (b.dataset.confirmar !== "1") {
    b.dataset.confirmar = "1";
    b.textContent = "¿Seguro? Toca otra vez";
    setTimeout(() => { b.dataset.confirmar = ""; b.textContent = "Borrar la copia de los datos"; }, 3000);
    return;
  }
  A.olvidar();
  b.dataset.confirmar = "";
  b.textContent = "Borrar la copia de los datos";
  cargar("abrir");
  pintarAjustes();
  aviso("Copia borrada.");
});

/* ---------- Lo que llama Android ---------- */

window.panel = {
  /** La app vuelve a primer plano o el teclado se abre. */
  alAbrir() {
    if (MODO === "teclado") {
      query = "";
      scope = "todo";
      cerrarHoja();
      mostrarTeclas(false);
    }
    cargar("datos");
    pintarAjustes();
    A.actualizar(false);
    if (MODO === "app") A.buscarActualizacion(false);
  },
  /** Respuesta de A.buscarActualizacion: la versión nueva (o null) y, si se buscó a mano, un mensaje. */
  hayActualizacion(n, mensaje) {
    nuevaVersion = n;
    descargando = false;
    pintarActualizacion();
    if (mensaje) { $("actualizacion-estado").textContent = mensaje; aviso(mensaje, 3000); }
  },
  /** Progreso o error de la descarga. */
  progresoActualizacion(texto, fallo) {
    descargando = !fallo && texto.startsWith("Descargando");
    const barra = $("actualizacion");
    barra.hidden = false;
    barra.classList.toggle("fallo", fallo);
    $("actualizacion-texto").textContent = texto;
    $("b-descargar").hidden = descargando;
    $("b-descargar").textContent = fallo ? "Reintentar" : "Descargar";
    $("actualizacion-estado").textContent = texto;
  },
  /** Han terminado de copiarse los datos (aviso vacío si todo fue bien). */
  actualizado(texto) {
    if (texto) aviso(texto, 5000);
    cargar("datos");
    pintarAjustes();
  },
  /** Se han importado archivos o elegido una carpeta. */
  importado(texto) {
    aviso(texto, 4000);
    cargar("datos");
    pintarAjustes();
  },
  /** Botón Atrás: cierra lo que haya abierto. Devuelve si lo ha consumido. */
  atras() {
    if (hoja) { cerrarHoja(); return true; }
    if (!$("ajustes").hidden) { $("ajustes").hidden = true; return true; }
    if (query) { query = ""; $("q").value = ""; render(); return true; }
    return false;
  },
};

cargar("abrir");
A.actualizar(false);
