// DOClipboard — órdenes para transformar texto, tablas y fechas.
// Sin dependencias: se usa en la interfaz y se prueba con Node.
"use strict";

(function (root) {
  /* ---------- Fechas ---------- */

  const DIAS = ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"];
  const MESES = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
  const p2 = (n) => String(n).padStart(2, "0");

  /**
   * Formatea una fecha. Fichas:
   * YYYY 2026 · YY 26 · MMMM diciembre · MMM dic · MM 12 · M 12
   * dddd jueves · ddd jue · DD 05 · D 5 · HH 09 · H 9 · hh 09 (12 h) · h 9 · mm · ss
   * El texto entre corchetes se copia tal cual: [de] → de.
   */
  function formatDate(fmt, d = new Date()) {
    const h12 = d.getHours() % 12 || 12;
    const map = {
      YYYY: d.getFullYear(), YY: p2(d.getFullYear() % 100),
      MMMM: MESES[d.getMonth()], MMM: MESES[d.getMonth()].slice(0, 3), MM: p2(d.getMonth() + 1), M: d.getMonth() + 1,
      dddd: DIAS[d.getDay()], ddd: DIAS[d.getDay()].slice(0, 3), DD: p2(d.getDate()), D: d.getDate(),
      HH: p2(d.getHours()), H: d.getHours(), hh: p2(h12), h: h12, mm: p2(d.getMinutes()), ss: p2(d.getSeconds()),
    };
    return fmt.replace(/\[([^\]]*)\]|YYYY|YY|MMMM|MMM|MM|M|dddd|ddd|DD|D|HH|H|hh|h|mm|ss/g,
      (tok, literal) => (literal !== undefined ? literal : String(map[tok])));
  }

  /* ---------- Texto ---------- */

  const MENORES = new Set(["a", "al", "con", "de", "del", "e", "el", "en", "la", "las", "lo", "los", "o", "para", "por", "u", "un", "una", "y"]);

  function tipoTitulo(t) {
    let first = true;
    return t.toLocaleLowerCase("es").replace(/[\p{L}\p{N}]+/gu, (w) => {
      const keep = !first && MENORES.has(w);
      first = false;
      return keep ? w : w.charAt(0).toLocaleUpperCase("es") + w.slice(1);
    }).replace(/\n/g, () => { first = true; return "\n"; });
  }

  function tipoOracion(t) {
    return t.toLocaleLowerCase("es").replace(/(^|[.!?…]\s+|\n\s*)([¡¿"«(]*)(\p{L})/gu, (m, pre, sig, l) => pre + sig + l.toLocaleUpperCase("es"));
  }

  function invertir(t) {
    return Array.from(t, (c) => {
      const up = c.toLocaleUpperCase("es");
      return c === up ? c.toLocaleLowerCase("es") : up;
    }).join("");
  }

  function limpiarEspacios(t) {
    return t.replace(/\r/g, "").split("\n").map((l) => l.replace(/[ \t\u00a0]+/g, " ").trim()).join("\n")
      .replace(/\n{3,}/g, "\n\n").trim();
  }

  const lines = (t) => t.replace(/\r/g, "").split("\n");

  /* ---------- Tablas ---------- */

  function splitMd(line) {
    let t = line.trim();
    if (t.startsWith("|")) t = t.slice(1);
    if (t.endsWith("|") && !t.endsWith("\\|")) t = t.slice(0, -1);
    const cells = [];
    let cur = "";
    for (let i = 0; i < t.length; i++) {
      if (t[i] === "\\" && t[i + 1] === "|") { cur += "|"; i++; }
      else if (t[i] === "|") { cells.push(cur); cur = ""; }
      else cur += t[i];
    }
    cells.push(cur);
    return cells.map((c) => c.trim().replace(/<br\s*\/?>/gi, "\n"));
  }

  function parseCsv(text, sep) {
    const rows = [];
    let row = [], cell = "", q = false;
    for (let i = 0; i < text.length; i++) {
      const c = text[i];
      if (q) {
        if (c === '"') { if (text[i + 1] === '"') { cell += '"'; i++; } else q = false; }
        else cell += c;
      } else if (c === '"' && cell === "") q = true;
      else if (c === sep) { row.push(cell); cell = ""; }
      else if (c === "\n") { row.push(cell); rows.push(row); row = []; cell = ""; }
      else if (c !== "\r") cell += c;
    }
    if (cell !== "" || row.length) { row.push(cell); rows.push(row); }
    return rows.filter((r) => r.some((c) => c.trim() !== ""));
  }

  /** Reconoce una tabla en Markdown, con tabuladores (Excel) o CSV. Devuelve filas o null. */
  function parseTable(text) {
    const src = String(text || "").replace(/\r/g, "").replace(/^\n+|\n+$/g, "");
    const ls = src.split("\n").filter((l) => l.trim() !== "");
    if (!ls.length) return null;
    const sep = /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/;
    let rows;
    if (ls.length >= 2 && ls[0].includes("|") && sep.test(ls[1])) {
      rows = [splitMd(ls[0]), ...ls.slice(2).filter((l) => l.includes("|")).map(splitMd)];
    } else if (ls.some((l) => l.includes("\t"))) {
      rows = parseCsv(src, "\t");
    } else {
      const first = ls[0];
      const count = (ch) => first.split(ch).length - 1;
      const d = count(";") > count(",") ? ";" : ",";
      if (!count(d)) return null;
      rows = parseCsv(src, d);
    }
    const width = Math.max(...rows.map((r) => r.length));
    if (width < 2 && rows.length < 2) return null;
    return rows.map((r) => r.concat(Array(width - r.length).fill("")));
  }

  const cellLen = (s) => Array.from(s).length;

  function toMarkdown(rows) {
    const esc = (c) => c.replace(/\|/g, "\\|").replace(/\n/g, "<br>");
    const r = rows.map((row) => row.map(esc));
    const w = r[0].map((_, i) => Math.max(3, ...r.map((row) => cellLen(row[i]))));
    const fmt = (row) => "| " + row.map((c, i) => c + " ".repeat(w[i] - cellLen(c))).join(" | ") + " |";
    return [fmt(r[0]), "| " + w.map((n) => "-".repeat(n)).join(" | ") + " |", ...r.slice(1).map(fmt)].join("\n");
  }

  function toCsv(rows, sep) {
    const q = (c) => (c.includes(sep) || /["\n\r]/.test(c) ? `"${c.replace(/"/g, '""')}"` : c);
    return rows.map((r) => r.map(q).join(sep)).join("\n");
  }

  function toTsv(rows) {
    return rows.map((r) => r.map((c) => c.replace(/[\t\n]+/g, " ")).join("\t")).join("\n");
  }

  function toHtml(rows) {
    const e = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c])).replace(/\n/g, "<br>");
    const head = `<tr>${rows[0].map((c) => `<th>${e(c)}</th>`).join("")}</tr>`;
    const body = rows.slice(1).map((r) => `<tr>${r.map((c) => `<td>${e(c)}</td>`).join("")}</tr>`).join("");
    return `<table border="1" cellspacing="0" cellpadding="4"><thead>${head}</thead><tbody>${body}</tbody></table>`;
  }

  /* ---------- Catálogo ---------- */

  const NO_TABLE = "No parece una tabla (Markdown, CSV o copiada de Excel).";

  function table(fn) {
    return (text, ctx) => {
      const rows = parseTable(text);
      if (!rows) throw new Error(NO_TABLE);
      return fn(rows, ctx);
    };
  }

  /**
   * Cada orden: { id, nombre, grupo, run(texto, ctx) } → texto | { text, html } | { info }.
   * ctx: { items: [textos], ajustes, ahora: Date }.
   * `sinItem`: no necesita un item (fechas).
   */
  function builtins(ajustes = {}) {
    const sep = ajustes.csv_separador || ";";
    const fechas = (ajustes.formatos_fecha || []).map((f, i) => ({
      id: `fecha:${i}`, grupo: "Fecha", sinItem: true, formato: f,
      nombre: `Insertar fecha: ${formatDate(f)}`,
      run: (_t, ctx) => formatDate(f, ctx.ahora || new Date()),
    }));
    return [
      { id: "mayusculas", grupo: "Texto", nombre: "MAYÚSCULAS", run: (t) => t.toLocaleUpperCase("es") },
      { id: "minusculas", grupo: "Texto", nombre: "minúsculas", run: (t) => t.toLocaleLowerCase("es") },
      { id: "titulo", grupo: "Texto", nombre: "Tipo Título", run: tipoTitulo },
      { id: "oracion", grupo: "Texto", nombre: "Tipo oración", run: tipoOracion },
      { id: "invertir", grupo: "Texto", nombre: "iNVERTIR mAYÚSCULAS", run: invertir },
      { id: "limpiar", grupo: "Texto", nombre: "Limpiar espacios", run: limpiarEspacios },
      { id: "unir", grupo: "Líneas", nombre: "Unir líneas en una", run: (t) => t.split(/\s*\n\s*/).filter(Boolean).join(" ") },
      { id: "duplicadas", grupo: "Líneas", nombre: "Quitar líneas repetidas", run: (t) => [...new Set(lines(t))].join("\n") },
      { id: "ordenar", grupo: "Líneas", nombre: "Ordenar líneas", run: (t) => lines(t).sort((a, b) => a.localeCompare(b, "es", { sensitivity: "base", numeric: true })).join("\n") },
      { id: "enumerar", grupo: "Líneas", nombre: "Enumerar líneas", run: (t) => lines(t).filter((l) => l.trim()).map((l, i) => `${i + 1}. ${l}`).join("\n") },
      { id: "tabulador", grupo: "Líneas", nombre: "Unir con tabulador (celdas de Excel)", run: (t, ctx) => (ctx.items && ctx.items.length > 1 ? ctx.items : lines(t)).join("\t") },
      { id: "sinformato", grupo: "Texto", nombre: "Quitar formato", run: (t) => t },
      { id: "contar", grupo: "Texto", nombre: "Contar palabras y caracteres", run: (t) => {
        const words = (t.match(/[\p{L}\p{N}]+(?:['’-][\p{L}\p{N}]+)*/gu) || []).length;
        return { info: `${words.toLocaleString("es")} palabras, ${Array.from(t).length.toLocaleString("es")} caracteres, ${lines(t).length} líneas.` };
      } },
      { id: "url-cod", grupo: "Texto", nombre: "Codificar para URL", run: (t) => encodeURIComponent(t) },
      { id: "url-dec", grupo: "Texto", nombre: "Decodificar URL", run: (t) => { try { return decodeURIComponent(t); } catch { throw new Error("No es un texto codificado para URL."); } } },
      { id: "tabla-md", grupo: "Tabla", nombre: "Tabla → Markdown", run: table((r) => toMarkdown(r)) },
      { id: "tabla-csv", grupo: "Tabla", nombre: `Tabla → CSV (${sep === "\t" ? "tabulador" : sep})`, run: table((r) => toCsv(r, sep)) },
      { id: "tabla-excel", grupo: "Tabla", nombre: "Tabla → Excel (celdas)", run: table((r) => toTsv(r)) },
      { id: "tabla-html", grupo: "Tabla", nombre: "Tabla → con formato (Word, correo)", run: table((r) => ({ text: toTsv(r), html: toHtml(r) })) },
      ...fechas,
    ];
  }

  /** Nombre de una orden propia: `nombre: "…"` en el código o, si no, el del archivo. */
  function customName(archivo, codigo) {
    const m = /nombre\s*:\s*(["'`])([^"'`]+)\1/.exec(codigo);
    return m ? m[2] : archivo.replace(/\.js$/i, "").replace(/[-_]+/g, " ");
  }

  const api = { formatDate, parseTable, toMarkdown, toCsv, toTsv, toHtml, tipoTitulo, tipoOracion, limpiarEspacios, builtins, customName };
  if (typeof module !== "undefined" && module.exports) module.exports = api;
  else root.Ordenes = api;
})(typeof window !== "undefined" ? window : globalThis);
