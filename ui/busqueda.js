// Búsqueda difusa común al escritorio (ui/app.js) y a Android (panel.js).
// En Android se copia al compilar (android/app/build.gradle): no editar la copia.

const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
const foldChar = (c) => c.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase().charAt(0) || c;
const fold = (s) => Array.from(s, foldChar).join("");

/** Puntuación de `needle` (ya normalizada con fold) dentro de `hay`; 0 si no aparece. */
function score(hay, needle) {
  const exact = hay.indexOf(needle);
  if (exact >= 0) {
    const wordStart = exact === 0 || /[\s\-_/.,:;([@#]/.test(hay[exact - 1]);
    return 100 + needle.length * 4 + (wordStart ? 20 : 0) + (exact === 0 ? 10 : 0) - Math.min(exact, 50) / 10;
  }
  let s = 0, run = 0, from = 0, first = -1;
  for (const ch of needle) {
    const i = hay.indexOf(ch, from);
    if (i < 0) return 0;
    if (first < 0) first = i;
    run = i === from ? run + 1 : 0;
    const wordStart = i === 0 || /[\s\-_/.,:;([@#]/.test(hay[i - 1]);
    s += 1 + run * 2 + (wordStart ? 3 : 0);
    from = i + 1;
  }
  // Letras demasiado dispersas no cuentan como coincidencia.
  if (from - first > needle.length * 3 + 3) return 0;
  return s;
}
