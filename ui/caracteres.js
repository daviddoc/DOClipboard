// Emojis y símbolos: datos, búsqueda y atajos. Lo usan el escritorio
// (app.js) y Android (panel.js); necesita fold y score de busqueda.js.
//
// Los datos (datos/emojis.js y datos/simbolos.js, generados por
// scripts/generar-caracteres.py) se cargan la primera vez que hacen falta.
"use strict";

const Caracteres = (() => {
  const TIPOS = {
    emojis: { archivo: "datos/emojis.js", variable: "DOC_EMOJIS", prefijo: ":" },
    simbolos: { archivo: "datos/simbolos.js", variable: "DOC_SIMBOLOS", prefijo: ";" },
  };
  const MAX_RECIENTES = 32;

  // Lo que más se usa, arriba cuando aún no se ha escrito nada.
  const FRECUENTES = [
    ["Tipografía española", "«»“”‘’—–…¿¡ºª·‰§¶†‡•°"],
    ["Flechas", "→←↑↓↔↕⇒⇐⇔↗↘↙↖⇧⇩⟵⟶"],
    ["Matemáticas", "±×÷≤≥≠≈≡∞√∑∏∫∂∆∇∈∉⊂⊃∩∪∧∨¬∀∃∅∝∴∵"],
    ["Índices y fracciones", "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻₀₁₂₃₄₅₆₇₈₉½⅓⅔¼¾⅛"],
    ["Marcas", "✓✔✗✘★☆♥♦♣♠☐☑☒※"],
    ["Monedas", "€£¥¢$₿₽₹"],
    ["Viñetas y formas", "•◦▪▫■□▲△▶▷▼▽◀◁◆◇○●◎◯"],
    ["Rayas y bloques", "─│┌┐└┘├┤┬┴┼═║╔╗╚╝╠╣╦╩╬━┃▀▄█▌▐░▒▓"],
    ["Teclas", "⌘⌥⇧⌃⏎⌫⌦⇥⎋␣"],
    ["Griego", "αβγδεζηθλμπρστφχψωΔΣΦΨΩ"],
  ];

  // Atajos ASCII: «;->» da →.
  const ALIAS = {
    "->": "→", "<-": "←", "<->": "↔", "=>": "⇒", "<=": "≤", ">=": "≥", "<=>": "⇔", "!=": "≠", "=/=": "≠",
    "+-": "±", "-+": "∓", "...": "…", "--": "—", "---": "—", "-": "–", "~=": "≈", "==": "≡", "x": "×",
    "*": "×", "/": "÷", "inf": "∞", "deg": "°", "o": "º", "a": "ª", "<<": "«", ">>": "»", "1/2": "½",
    "1/4": "¼", "3/4": "¾", "1/3": "⅓", "2/3": "⅔", "^2": "²", "^3": "³", "(c)": "©", "(r)": "®", "tm": "™",
    "euro": "€", "e": "€", "v": "✓", "ok": "✓", "no": "✗", "?": "¿", "!": "¡", "|": "│", "sqrt": "√",
    "pi": "π", "mu": "µ", "sum": "∑", "nbsp": "\u00A0",
  };

  // Lo que no se ve: se enseña con una etiqueta.
  const INVISIBLES = {
    "\u00A0": "NBSP", "\u00AD": "SHY", "\u2000": "ENQ", "\u2001": "EMQ", "\u2002": "ENSP", "\u2003": "EMSP",
    "\u2004": "3/EM", "\u2005": "4/EM", "\u2006": "6/EM", "\u2007": "FIG", "\u2008": "PUNC", "\u2009": "THIN",
    "\u200A": "HAIR", "\u200B": "ZWSP", "\u200C": "ZWNJ", "\u200D": "ZWJ", "\u200E": "LRM", "\u200F": "RLM",
    "\u2028": "LSEP", "\u2029": "PSEP", "\u202F": "NNBSP", "\u205F": "MMSP", "\u2060": "WJ", "\u2061": "f()",
    "\u2062": "×", "\u2063": ",", "\u2064": "+", "\uFEFF": "BOM", "\u202A": "LRE", "\u202B": "RLE",
    "\u202C": "PDF", "\u202D": "LRO", "\u202E": "RLO", "\u2066": "LRI", "\u2067": "RLI", "\u2068": "FSI",
    "\u2069": "PDI", "\u206A": "ISS", "\u206B": "ASS", "\u206C": "IAFS", "\u206D": "AAFS", "\u206E": "NADS",
    "\u206F": "NODS", "\u3000": "IDSP", "\u180E": "MVS", "\u034F": "CGJ",
  };

  const datos = {};       // tipo → { lista: [...], porCaracter: Map, nombresSeccion: [...] }
  const cargando = {};

  /** Carga los datos de un tipo (una sola vez). */
  function cargar(tipo, base = "") {
    if (datos[tipo]) return Promise.resolve(datos[tipo]);
    if (cargando[tipo]) return cargando[tipo];
    const t = TIPOS[tipo];
    cargando[tipo] = new Promise((ok, mal) => {
      const s = document.createElement("script");
      s.src = base + t.archivo;
      s.onload = () => {
        const d = window[t.variable];
        const secciones = d.grupos || d.bloques;
        const lista = d.lista.map(([ch, nombre, claves, seccion, extra]) => ({
          ch, nombre, seccion: secciones[seccion] || "", bloque: secciones[seccion] || "",
          tonos: tipo === "emojis" && Array.isArray(extra) ? extra : null,
          cat: tipo === "simbolos" ? extra : "So",
          hay: fold(`${nombre} ${claves} ${secciones[seccion] || ""}`),
        }));
        const porCaracter = new Map(lista.map((e) => [e.ch, e]));
        // Un emoji con tono (en favoritos o recientes) se reconoce por su base.
        for (const e of lista) for (const t of e.tonos || []) porCaracter.set(t, { ...e, ch: t, tonos: null });
        datos[tipo] = { lista, porCaracter, secciones };
        ok(datos[tipo]);
      };
      s.onerror = () => { delete cargando[tipo]; mal(new Error(`No se pudo cargar ${t.archivo}`)); };
      document.head.append(s);
    });
    return cargando[tipo];
  }

  const codigo = (ch) => "U+" + Array.from(ch).filter((c) => c !== "\uFE0F").map((c) => c.codePointAt(0).toString(16).toUpperCase().padStart(4, "0")).join(" ");

  /** El emoji con el tono elegido (0 = amarillo). */
  const conTono = (e, tono) => (e.tonos && tono > 0 ? e.tonos[tono - 1] : e.ch);

  /** Cómo se enseña: los invisibles con etiqueta, los diacríticos sobre ◌. */
  function vista(e) {
    if (INVISIBLES[e.ch]) return { texto: INVISIBLES[e.ch], etiqueta: true };
    if (e.cat === "Mn" || e.cat === "Me") return { texto: "◌" + e.ch, etiqueta: false };
    return { texto: e.ch, etiqueta: false };
  }

  /** Un carácter suelto por su código: «U+2192», «2192», «u2192». */
  function porCodigo(texto) {
    const m = /^(?:u\+?|0x)?([0-9a-f]{4,6})$/i.exec(texto.trim());
    if (!m) return null;
    const cp = parseInt(m[1], 16);
    if (cp > 0x10ffff || (cp >= 0xd800 && cp <= 0xdfff)) return null;
    return String.fromCodePoint(cp);
  }

  function entrada(tipo, ch, seccion) {
    const d = datos[tipo];
    const e = d?.porCaracter.get(ch);
    if (e) return seccion ? { ...e, seccion } : e;
    // Fuera de la lista (por código o alias): se enseña igual.
    return { ch, nombre: codigo(ch), seccion: seccion || "", tonos: null, cat: "So", hay: "" };
  }

  /**
   * Resultados de una búsqueda. Sin texto: favoritos, recientes, (en
   * símbolos) los frecuentes y después todo por bloques o grupos.
   * Devuelve [{ ch, nombre, seccion, tonos, cat }], cada uno con la sección
   * en la que va.
   */
  function buscar(tipo, texto, { favoritos = [], recientes = [] } = {}) {
    const d = datos[tipo];
    if (!d) return [];
    const q = texto.trim();
    if (!q) {
      const out = [];
      favoritos.forEach((ch) => out.push(entrada(tipo, ch, "Favoritos")));
      recientes.forEach((ch) => out.push(entrada(tipo, ch, "Recientes")));
      if (tipo === "simbolos") {
        for (const [nombre, chars] of FRECUENTES) {
          for (const ch of Array.from(chars)) if (d.porCaracter.has(ch)) out.push(entrada(tipo, ch, nombre));
        }
      }
      out.push(...d.lista);
      return out;
    }
    const out = [];
    const vistos = new Set();
    const poner = (e, seccion) => { if (!vistos.has(e.ch)) { vistos.add(e.ch); out.push(seccion ? { ...e, seccion } : e); } };
    // Alias y código exactos, primero.
    if (tipo === "simbolos") {
      if (ALIAS[q] || ALIAS[q.toLowerCase()]) poner(entrada(tipo, ALIAS[q] || ALIAS[q.toLowerCase()]), "Atajo");
      const c = porCodigo(q);
      if (c) poner(entrada(tipo, c), "Por código");
      if (Array.from(q).length === 1 && d.porCaracter.has(q)) poner(d.porCaracter.get(q), "El carácter");
    }
    const terms = fold(q).split(/\s+/).filter(Boolean);
    const fav = new Set(favoritos), rec = new Set(recientes);
    const puntuados = [];
    for (const e of d.lista) {
      let total = 0;
      for (const t of terms) {
        const s = score(e.hay, t);
        if (!s) { total = 0; break; }
        total += s;
      }
      // El nombre visible pesa más que las palabras clave; favoritos y recientes, más.
      if (total) puntuados.push([e, total + (fold(e.nombre).includes(terms[0]) ? 6 : 0) + (fav.has(e.ch) ? 8 : rec.has(e.ch) ? 4 : 0)]);
    }
    puntuados.sort((a, b) => b[1] - a[1]);
    for (const [e] of puntuados.slice(0, 600)) poner(e, "Resultados");
    return out;
  }

  /** Recientes al usar `chars` (lo último, delante; sin repetir). */
  function anotar(recientes, chars) {
    const nuevos = [...chars].reverse();
    return [...nuevos, ...recientes.filter((c) => !nuevos.includes(c))].slice(0, MAX_RECIENTES);
  }

  return { TIPOS, cargar, buscar, anotar, codigo, conTono, vista, porCodigo, ALIAS, cargados: datos };
})();
