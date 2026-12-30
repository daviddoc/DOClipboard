// Búsqueda de emojis y símbolos (caracteres.js) con los datos de ui/datos/.
const fs = require("fs");
const path = require("path");
const vm = require("vm");
const assert = require("assert");

const ui = path.join(__dirname, "..", "ui");
// Un navegador mínimo: caracteres.js carga los datos con <script>.
const ctx = { window: {}, console };
ctx.document = {
  head: { append: (s) => { vm.runInContext(fs.readFileSync(path.join(ui, s.src), "utf8"), ctx); s.onload(); } },
  createElement: () => ({}),
};
vm.createContext(ctx);
for (const f of ["busqueda.js", "caracteres.js"]) vm.runInContext(fs.readFileSync(path.join(ui, f), "utf8"), ctx);
vm.runInContext("globalThis.Caracteres = Caracteres;", ctx);
const C = ctx.Caracteres;

(async () => {
  await C.cargar("simbolos");
  await C.cargar("emojis");
  const primeros = (tipo, q, n = 5) => C.buscar(tipo, q).slice(0, n).map((e) => e.ch).join("");

  // Todos los de DejaVu Sans Mono fuera del ASCII.
  assert.equal(C.cargados.simbolos.lista.length, 3226);
  assert.ok(C.cargados.simbolos.porCaracter.has("─") && C.cargados.simbolos.porCaracter.has("▒"));
  // Atajos y códigos.
  assert.equal(primeros("simbolos", "->", 1), "→");
  assert.equal(primeros("simbolos", "...", 1), "…");
  assert.equal(primeros("simbolos", "U+2192", 1), "→");
  assert.equal(primeros("simbolos", "2014", 1), "—");
  assert.equal(C.porCodigo("zz"), null);
  // En español.
  assert.ok(primeros("simbolos", "euro").includes("€"));
  assert.ok(primeros("simbolos", "interrogacion").includes("¿"));
  assert.ok(C.buscar("simbolos", "esquina doble").some((e) => e.ch === "╔"));
  assert.ok(primeros("simbolos", "raya").includes("—"));
  // Nombres en español, también los que no tiene CLDR; nada en inglés.
  const nombre = (ch) => C.cargados.simbolos.porCaracter.get(ch).nombre;
  assert.equal(nombre("─"), "caja: línea horizontal fina");
  assert.equal(nombre("▒"), "sombreado medio");
  assert.equal(nombre("ñ"), "letra latina minúscula n con tilde");
  assert.ok(C.cargados.simbolos.lista.every((e) => !/[A-Z]{4,}/.test(e.nombre.replace(/APL|ECU|PEAD|PEBD|BOM/g, ""))));
  assert.ok(primeros("simbolos", "letra griega alfa").includes("α"));
  assert.ok(primeros("simbolos", "caballo ajedrez").includes("♞"));
  assert.equal(C.buscar("simbolos", "rightwards arrow").length, 0);
  // Sin texto: favoritos, recientes, frecuentes y todo.
  const vacio = C.buscar("simbolos", "", { favoritos: ["✓"], recientes: ["→"] });
  assert.deepEqual([vacio[0].seccion, vacio[0].ch, vacio[1].seccion], ["Favoritos", "✓", "Recientes"]);
  assert.equal(vacio[2].seccion, "Tipografía española");
  // Invisibles y diacríticos.
  assert.deepEqual(C.vista(C.cargados.simbolos.porCaracter.get("\u00A0")), { texto: "NBSP", etiqueta: true });
  assert.equal(C.vista(C.cargados.simbolos.porCaracter.get("\u0301")).texto, "◌\u0301");

  // Emojis en español, con tonos.
  assert.ok(primeros("emojis", "corazon", 10).includes("❤️"));
  assert.ok(primeros("emojis", "pulgar").includes("👍"));
  assert.ok(primeros("emojis", "thumbsup").includes("👍"));
  const pulgar = C.cargados.emojis.porCaracter.get("👍");
  assert.equal(pulgar.tonos.length, 5);
  assert.equal(C.conTono(pulgar, 3), "👍🏽");
  // Un reciente con tono conserva su nombre.
  assert.equal(C.buscar("emojis", "", { recientes: ["👍🏽"] })[0].nombre, "pulgar hacia arriba");
  // Recientes: lo último delante, sin repetir, como mucho 32.
  assert.deepEqual(C.anotar(["a", "b", "c"], ["c", "d"]), ["d", "c", "a", "b"]);
  assert.equal(C.anotar(Array.from({ length: 40 }, (_, i) => String(i)), ["x"]).length, 32);
  console.log("caracteres: ok");
})().catch((e) => { console.error(e); process.exit(1); });
