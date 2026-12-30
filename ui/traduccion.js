// DOClipboard — traducción sin conexión: detección de idioma, rutas entre
// idiomas (pasando por el inglés) y puente con el motor Bergamot.
"use strict";

(function (root) {
  const LANGS = ["es", "en", "fr", "de", "it", "pt", "ca"];
  const NAMES = { es: "español", en: "inglés", fr: "francés", de: "alemán", it: "italiano", pt: "portugués", ca: "catalán" };

  // Palabras muy frecuentes de cada idioma (las que más distinguen).
  const STOP = {
    es: "el la los las de del que y en un una por con para es se no al lo como más pero sus le ya este esta porque cuando muy sin sobre también hasta hay donde desde todo nos durante uno ni otros ese eso ante ellos esto antes algunos qué unos yo otro él tanto esa estos mucho nada muchos poco ella estas algo nosotros mi tu usted",
    en: "the of and to in is that it for on was with as be at by this have from or an are not but which you all were they we his her their there been has had would will can if what about when who so",
    fr: "le la les de des et est un une du en que qui dans pour pas sur au avec ce il elle ne se sont par plus aux vous nous mais ou cette sa son ses leur été être comme",
    de: "der die und das ist nicht ein eine zu den von mit sich des auf für im dem auch es an als wie bei aus nach wird werden sind wir ihr sie ich oder aber noch",
    it: "il di che e la per un una non sono del della è in con le gli si da ma come anche nel alla dei delle questo questa più loro essere ci",
    pt: "de que o a e do da em um para é com não uma os no se na por mais as dos como mas foi ao ele das tem à seu sua ou ser quando muito nos já também só pelo pela até isso",
    ca: "de la i que el a les en del per un una és amb no els al com més però dels aquest aquesta són també hi ha fer molt seu seva quan pel als ens jo",
  };
  const STOPSETS = Object.fromEntries(Object.entries(STOP).map(([l, w]) => [l, new Set(w.split(" "))]));

  /** Idioma más probable del texto entre los admitidos; `fallback` si no hay pistas. */
  function detect(text, fallback = "es") {
    const t = String(text || "").toLowerCase();
    const words = t.match(/[\p{L}·']+/gu) || [];
    const score = Object.fromEntries(LANGS.map((l) => [l, 0]));
    for (const w of words) for (const l of LANGS) if (STOPSETS[l].has(w)) score[l] += 1;
    // Letras y grafías propias de cada idioma.
    const add = (l, re, n) => { score[l] += (t.match(re) || []).length * n; };
    add("es", /[ñ¿¡]/g, 3);
    add("es", /ción\b|ciones\b/g, 2);
    add("ca", /l·l|\bny|ció\b|cions\b|\b(?:els|amb|però|us)\b/g, 2);
    add("pt", /[ãõ]|ção\b|ções\b/g, 3);
    add("fr", /[êâîûœ]|ç(?=[aou])|\b(?:qu'|c'est|n'est|j'ai)|tion\b/g, 2);
    add("de", /[äöüß]/g, 3);
    add("it", /\b(?:gli|della|delle|perché)\b/g, 1);
    let best = fallback, max = 0;
    for (const l of LANGS) if (score[l] > max) { max = score[l]; best = l; }
    return best;
  }

  /** Pares de modelos para ir de `from` a `to` (por el inglés si hace falta). */
  function route(from, to) {
    if (from === to) return [];
    if (from === "en" || to === "en") return [from + to];
    return [from + "en", "en" + to];
  }

  /** Pares que necesita un idioma (ida y vuelta con el inglés). */
  const pairsFor = (lang) => (lang === "en" ? [] : [lang + "en", "en" + lang]);

  /**
   * Motor Bergamot en un worker. `getFile(par, tipo)` devuelve un ArrayBuffer
   * ("model", "lex" o "vocab"). El worker se cierra tras 5 min sin uso.
   */
  class Traductor {
    constructor(workerUrl, getFile) {
      this.workerUrl = workerUrl;
      this.getFile = getFile;
      this.reset();
    }

    reset() {
      if (this.worker) this.worker.terminate();
      this.worker = null;
      this.ready = null;
      this.loaded = new Set();
      this.pending = new Map();
      this.seq = 0;
    }

    call(name, ...args) {
      return new Promise((resolve, reject) => {
        const id = ++this.seq;
        this.pending.set(id, { resolve, reject });
        this.worker.postMessage({ id, name, args });
      });
    }

    init() {
      if (!this.ready) {
        this.worker = new Worker(this.workerUrl);
        this.worker.onmessage = ({ data }) => {
          const p = this.pending.get(data.id);
          if (!p) return;
          this.pending.delete(data.id);
          if (data.error) p.reject(new Error(data.error.message));
          else p.resolve(data.result);
        };
        this.worker.onerror = (e) => {
          const err = new Error(e.message || "El motor de traducción ha fallado.");
          this.pending.forEach((p) => p.reject(err));
          this.reset();
        };
        this.ready = this.call("initialize", { cacheSize: 0, useNativeIntGemm: false });
      }
      return this.ready;
    }

    async load(par) {
      if (this.loaded.has(par)) return;
      const [model, lex, vocab] = await Promise.all(["model", "lex", "vocab"].map((k) => this.getFile(par, k)));
      await this.call("loadTranslationModel", { from: par.slice(0, 2), to: par.slice(2) }, { model, shortlist: lex, vocabs: [vocab, vocab] });
      this.loaded.add(par);
    }

    /** Traduce conservando los saltos de línea (cada párrafo por separado). */
    async translate(pairs, text) {
      clearTimeout(this.idle);
      try {
        const out = await this.traducirLineas(pairs, text);
        this.idle = setTimeout(() => this.reset(), 5 * 60 * 1000);
        return out;
      } catch (e) {
        // Tras un fallo se cierra ya: no se queda el motor ocupando memoria.
        this.reset();
        throw e;
      }
    }

    async traducirLineas(pairs, text) {
      await this.init();
      for (const p of pairs) await this.load(p);
      const lines = String(text).replace(/\r/g, "").split("\n");
      const idx = [], texts = [];
      lines.forEach((l, i) => { if (l.trim()) { idx.push(i); texts.push({ text: l.trim(), html: false }); } });
      if (!texts.length) return text;
      const res = await this.call("translate", { models: pairs.map((p) => ({ from: p.slice(0, 2), to: p.slice(2) })), texts });
      const out = lines.slice();
      res.forEach((r, k) => {
        const lead = lines[idx[k]].match(/^\s*/)[0];
        out[idx[k]] = lead + r.target.text;
      });
      return out.join("\n");
    }
  }

  const api = { LANGS, NAMES, detect, route, pairsFor, Traductor };
  if (typeof module !== "undefined" && module.exports) module.exports = api;
  else root.Traduccion = api;
})(typeof window !== "undefined" ? window : globalThis);
