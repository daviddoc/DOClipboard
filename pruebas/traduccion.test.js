const T = require("../ui/traduccion.js");
const assert = require("assert");
const casos = {
  es: ["Os recordamos que el plazo de inscripción termina el viernes.", "¿Puedes enviarme el acta de la reunión?", "Hola"],
  en: ["We remind you that the registration period ends on Friday.", "Could you send me the minutes of the meeting?"],
  fr: ["Nous vous rappelons que la période d'inscription se termine vendredi.", "C'est une bonne idée pour les élèves."],
  de: ["Wir erinnern Sie daran, dass die Anmeldefrist am Freitag endet.", "Die Schüler sind sehr müde."],
  it: ["Vi ricordiamo che il periodo di iscrizione termina venerdì.", "Questo è il libro della scuola."],
  pt: ["Lembramos que o período de inscrição termina na sexta-feira.", "A formação dos professores não é só isso."],
  ca: ["Us recordem que el termini d'inscripció acaba divendres.", "Els alumnes són molt bons i també fan els deures amb molt d'interès."],
};
for (const [lang, frases] of Object.entries(casos)) {
  for (const f of frases) assert.equal(T.detect(f), lang, `${lang}: ${f} → ${T.detect(f)}`);
}
assert.deepEqual(T.route("es", "en"), ["esen"]);
assert.deepEqual(T.route("en", "fr"), ["enfr"]);
assert.deepEqual(T.route("fr", "es"), ["fren", "enes"]);
assert.deepEqual(T.route("es", "es"), []);
assert.deepEqual(T.pairsFor("ca"), ["caen", "enca"]);
console.log("ok: todas las pruebas de traducción pasan");
