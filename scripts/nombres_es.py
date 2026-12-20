"""Nombres en español de los caracteres de DejaVu Sans Mono.

Orden de preferencia (lo usa generar-caracteres.py):
1. scripts/nombres-simbolos-es.tsv, traducidos a mano;
2. el nombre de CLDR en español;
3. las reglas de este módulo, por familias: letras (latinas, griegas,
   cirílicas, árabes, armenias, georgianas, lao, tailandesas), diacríticos
   combinables, letras modificadoras, índices, letras matemáticas, piezas de
   dibujo de cajas y signos sueltos de cada escritura.

Las reglas traducen con una gramática mínima: un sustantivo (con su género)
y sus adjetivos detrás, concordando («LEFT HOOK» → «gancho izquierdo»).

`traducir(nombre_unicode)` devuelve el nombre en español, o None.
"""
import re

ESCRITURAS = {
    "LATIN": "latina", "GREEK": "griega", "CYRILLIC": "cirílica", "ARABIC": "árabe", "ARMENIAN": "armenia",
    "GEORGIAN": "georgiana", "LAO": "lao", "THAI": "tailandesa",
}
ESCRITURA_SUELTA = {
    "LATIN": "latín", "GREEK": "griego", "CYRILLIC": "cirílico", "ARABIC": "árabe", "ARMENIAN": "armenio",
    "GEORGIAN": "georgiano", "LAO": "lao", "THAI": "tailandés", "ARABIC-INDIC": "arábigo-índico",
    "EXTENDED ARABIC-INDIC": "arábigo-índico extendido",
}

# Nombres de letras que se escriben de otra forma en español.
LETRAS = {
    "ALPHA": "alfa", "EPSILON": "épsilon", "LAMDA": "lambda", "OMICRON": "ómicron", "UPSILON": "ípsilon",
    "PHI": "fi", "CHI": "ji", "SHARP S": "eszett (ß)", "LONG S": "s larga", "KRA": "kra", "ENG": "eng",
    "ETH": "eth", "THORN": "thorn", "EZH": "ezh", "ESH": "esh", "SCHWA": "schwa", "YOGH": "yogh",
    "WYNN": "wynn", "AE": "ae", "OE": "oe", "IJ": "ij", "DZ": "dz", "LJ": "lj", "NJ": "nj", "OU": "ou",
    "HWAIR": "hwair", "ALEF": "álef", "FINAL SIGMA": "sigma final", "GLOTTAL STOP": "oclusiva glotal",
    "BYELORUSSIAN-UKRAINIAN I": "i bielorrusa-ucraniana", "UKRAINIAN IE": "ie ucraniana",
    "SOFT SIGN": "signo blando", "HARD SIGN": "signo duro", "SHORT I": "i corta", "SHORT U": "u corta",
}

# Sustantivos: (traducción, género). Los de varias palabras se buscan primero.
NOMBRES = {
    "ACUTE ACCENT": ("acento agudo", "m"), "GRAVE ACCENT": ("acento grave", "m"), "ACUTE": ("acento agudo", "m"),
    "GRAVE": ("acento grave", "m"), "CIRCUMFLEX ACCENT": ("circunflejo", "m"), "CIRCUMFLEX": ("circunflejo", "m"),
    "TILDE": ("tilde", "f"), "DIAERESIS": ("diéresis", "f"), "RING": ("anillo", "m"), "CEDILLA": ("cedilla", "f"),
    "OGONEK": ("ogonek", "m"), "CARON": ("carón", "m"), "BREVE": ("breve", "m"), "MACRON": ("macrón", "m"),
    "DOT": ("punto", "m"), "DOTS": ("puntos", "m"), "STROKE": ("barra", "f"), "HOOK": ("gancho", "m"),
    "HORN": ("cuerno", "m"), "TAIL": ("cola", "f"), "CURL": ("rizo", "m"), "BELT": ("cinturón", "m"),
    "SWASH TAIL": ("cola con floritura", "f"), "TOPBAR": ("barra superior", "f"), "BAR": ("barra", "f"),
    "DESCENDER": ("descendente", "m"), "LINE": ("línea", "f"), "OVERLINE": ("sobrerrayado", "m"),
    "LOW LINE": ("subrayado", "m"), "ACCENT": ("acento", "m"), "TONE BAR": ("barra de tono", "f"),
    "TONE": ("tono", "m"), "PRIME": ("prima", "f"), "APOSTROPHE": ("apóstrofo", "m"), "COMMA": ("coma", "f"),
    "COLON": ("dos puntos", "m"), "SEMICOLON": ("punto y coma", "m"), "FULL STOP": ("punto", "m"),
    "QUESTION MARK": ("signo de interrogación", "m"), "EXCLAMATION MARK": ("signo de exclamación", "m"),
    "EMPHASIS MARK": ("signo de énfasis", "m"), "ABBREVIATION MARK": ("signo de abreviatura", "m"),
    "HYPHEN": ("guion", "m"), "ELLIPSIS": ("puntos suspensivos", "m"), "PERCENT SIGN": ("signo de porcentaje", "m"),
    "PER MILLE SIGN": ("signo de por mil", "m"), "PER TEN THOUSAND SIGN": ("signo de por diez mil", "m"),
    "DECIMAL SEPARATOR": ("separador decimal", "m"), "THOUSANDS SEPARATOR": ("separador de millares", "m"),
    "DATE SEPARATOR": ("separador de fecha", "m"), "STAR": ("estrella", "f"), "CUBE ROOT": ("raíz cúbica", "f"),
    "FOURTH ROOT": ("raíz cuarta", "f"), "TRIANGULAR COLON": ("dos puntos triangulares", "m"),
    "EQUALS SIGN": ("signo igual", "m"), "PLUS SIGN": ("signo más", "m"), "MINUS SIGN": ("signo menos", "m"),
    "ARROWHEAD": ("punta de flecha", "f"), "ARROW": ("flecha", "f"), "TACK": ("tachuela", "f"),
    "BRIDGE": ("puente", "m"), "SQUARE": ("cuadrado", "m"), "SEAGULL": ("gaviota", "f"), "ZIGZAG": ("zigzag", "m"),
    "ASTERISK": ("asterisco", "m"), "X": ("x", "f"), "VOWEL SIGN": ("signo vocálico", "m"),
    "SEMIVOWEL SIGN": ("signo semivocálico", "m"), "SIGN": ("signo", "m"), "MARK": ("signo", "m"),
    "DIGIT": ("dígito", "m"), "LETTER": ("letra", "f"), "SYMBOL": ("símbolo", "m"), "LIGATURE": ("ligadura", "f"),
    "DIGRAPH": ("dígrafo", "m"), "QUOTATION MARK": ("comilla", "f"), "QUESTION": ("interrogación", "f"),
    "EXCLAMATION": ("exclamación", "f"), "INFINITY": ("infinito", "m"), "CANDRABINDU": ("candrabindu", "m"),
    "TITLO": ("titlo", "m"), "PALATALIZATION": ("palatalización", "f"), "KORONIS": ("koronis", "f"),
    "PERISPOMENI": ("perispómeni", "f"), "YPOGEGRAMMENI": ("ypogegrammeni", "f"),
    "PSILI PNEUMATA": ("psili pneumata", "f"), "DASIA PNEUMATA": ("dasia pneumata", "f"),
    "GRAPHEME JOINER": ("unión de grafemas", "f"), "LEFT HALF RING": ("medio anillo izquierdo", "m"),
    "RIGHT HALF RING": ("medio anillo derecho", "m"), "HALF RING": ("medio anillo", "m"), "SHELF": ("estante", "m"),
    "LEG": ("pata", "f"), "FISHHOOK": ("anzuelo", "m"), "CLICK": ("clic", "m"), "STOP": ("oclusiva", "f"),
    "STRESS": ("acento", "m"), "LENGTH MARK": ("signo de alargamiento", "m"), "STEM": ("tallo", "m"),
    "HAMZA": ("hamza", "f"), "MADDA": ("madda", "f"), "SHADDA": ("shadda", "f"), "SUKUN": ("sukun", "m"),
    "FATHA": ("fatha", "f"), "DAMMA": ("damma", "f"), "KASRA": ("kasra", "f"), "FATHATAN": ("fathatan", "f"),
    "DAMMATAN": ("dammatan", "f"), "KASRATAN": ("kasratan", "f"), "TATWEEL": ("tatweel", "m"),
    "CANCELLATION MARK": ("signo de cancelación", "m"), "REPETITION MARK": ("signo de repetición", "m"),
    "NIGGAHITA": ("niggahita", "m"), "INVERTED BREVE": ("breve invertido", "m"),
    "INVERTED DOUBLE ARCH": ("doble arco invertido", "m"), "ALMOST EQUAL TO": ("casi igual", "m"),
    "COMMA ABOVE": ("coma encima", "f"), "HOOK SYMBOL": ("símbolo con gancho", "m"),
    "STROKE SYMBOL": ("símbolo con barra", "m"), "NUMERAL SIGN": ("signo numeral", "m"),
}

# Sustantivos que van delante de lo que nombran: «DIGIT ZERO» → «dígito cero».
PREFIJOS = {"DIGIT": "dígito", "VOWEL SIGN": "signo vocálico", "SEMIVOWEL SIGN": "signo semivocálico", "TONE": "tono"}

# Adjetivos: (masculino, femenino).
ADJETIVOS = {
    "LEFT": ("izquierdo", "izquierda"), "RIGHT": ("derecho", "derecha"), "HIGH": ("alto", "alta"),
    "LOW": ("bajo", "baja"), "MID": ("medio", "media"), "MIDDLE": ("central", "central"),
    "EXTRA-HIGH": ("muy alto", "muy alta"), "EXTRA-LOW": ("muy bajo", "muy baja"), "DOTTED": ("punteado", "punteada"),
    "SMALL": ("pequeño", "pequeña"), "DOUBLE": ("doble", "doble"), "TRIPLE": ("triple", "triple"),
    "VERTICAL": ("vertical", "vertical"), "HORIZONTAL": ("horizontal", "horizontal"),
    "INVERTED": ("invertido", "invertida"), "TURNED": ("girado", "girada"), "REVERSED": ("invertido", "invertida"),
    "OPEN": ("abierto", "abierta"), "CLOSED": ("cerrado", "cerrada"), "LONG": ("largo", "larga"),
    "SHORT": ("corto", "corta"), "RAISED": ("elevado", "elevada"), "WIDE": ("ancho", "ancha"),
    "NARROW": ("estrecho", "estrecha"), "PALATAL": ("palatal", "palatal"), "RETROFLEX": ("retroflejo", "retrofleja"),
    "SQUAT": ("achaparrado", "achaparrada"), "BARRED": ("con barra", "con barra"), "SCRIPT": ("caligráfico", "caligráfica"),
    "SIDEWAYS": ("de lado", "de lado"), "DOTLESS": ("sin punto", "sin punto"),
    "CROSSED-TAIL": ("de cola cruzada", "de cola cruzada"), "LEFT-STEM": ("de tallo izquierdo", "de tallo izquierdo"),
    "TRIANGULAR": ("triangular", "triangular"), "UP": ("hacia arriba", "hacia arriba"),
    "DOWN": ("hacia abajo", "hacia abajo"), "BOLD": ("en negrita", "en negrita"), "ITALIC": ("en cursiva", "en cursiva"),
    "MONOSPACE": ("monoespaciado", "monoespaciada"), "DOUBLE-STRUCK": ("de doble trazo", "de doble trazo"),
    "SANS-SERIF": ("sin serifa", "sin serifa"), "FRAKTUR": ("fraktur", "fraktur"), "ISOLATED": ("aislado", "aislada"),
    "FINAL": ("final", "final"), "INITIAL": ("inicial", "inicial"), "MEDIAL": ("medial", "medial"),
    "GREEK": ("griego", "griega"), "CYRILLIC": ("cirílico", "cirílica"), "LATIN": ("latino", "latina"),
    "ARABIC": ("árabe", "árabe"), "VOICED": ("sonoro", "sonora"), "BILABIAL": ("bilabial", "bilabial"),
    "DENTAL": ("dental", "dental"), "LATERAL": ("lateral", "lateral"), "ALVEOLAR": ("alveolar", "alveolar"),
    "PHARYNGEAL": ("faríngeo", "faríngea"), "PERCUSSIVE": ("percusivo", "percusiva"), "GLOTTAL": ("glotal", "glotal"),
    "ARMENIAN": ("armenio", "armenia"), "LAO": ("lao", "lao"), "THAI": ("tailandés", "tailandesa"),
    "GEORGIAN": ("georgiano", "georgiana"), "FEMININE": ("femenino", "femenina"),
    "MASCULINE": ("masculino", "masculina"), "SMALL CAPITAL": ("versalita", "versalita"),
    "CAPITAL": ("mayúscula", "mayúscula"), "FARSI": ("farsi", "farsi"), "KEHEH": ("keheh", "keheh"),
    "HALF": ("media", "media"), "TOP HALF": ("mitad superior", "mitad superior"),
    "BOTTOM HALF": ("mitad inferior", "mitad inferior"), "LOWER": ("inferior", "inferior"), "UPPER": ("superior", "superior"),
}

# Al final del nombre: posición.
POSICIONES = {"ABOVE RIGHT": "encima a la derecha", "ABOVE": "encima", "BELOW": "debajo", "INSIDE": "dentro", "OVERLAY": "superpuesto"}

# Sueltas, para lo que no encaja en lo anterior.
PALABRAS = {
    "AND": "y", "WITH": "con", "TO": "a", "OF": "de", "FROM": "desde", "OR": "o", "ZERO": "cero", "ONE": "uno",
    "TWO": "dos", "THREE": "tres", "FOUR": "cuatro", "FIVE": "cinco", "SIX": "seis", "SEVEN": "siete",
    "EIGHT": "ocho", "NINE": "nueve", "PSILI": "psili", "DASIA": "dasia", "VARIA": "varia", "OXIA": "oxia",
    "TONOS": "tonos", "DIALYTIKA": "dialytika", "VRACHY": "vrachy", "LEFT PARENTHESIS": "paréntesis de apertura",
    "RIGHT PARENTHESIS": "paréntesis de cierre", "PLUS": "más", "MINUS": "menos", "EQUALS": "igual",
    "UPSILON": "ípsilon", "MAI": "mai",
}


def _adj(palabra, genero):
    a = ADJETIVOS.get(palabra)
    if a:
        return a[0 if genero == "m" else 1]
    return PALABRAS.get(palabra) or palabra.lower()


def _sintagma(txt):
    """Un sustantivo con sus adjetivos delante (en inglés) → detrás y concordando."""
    if not txt:
        return ""
    if txt in PALABRAS:
        return PALABRAS[txt]
    p, pos = txt.split(), ""
    for k, v in PREFIJOS.items():
        if txt.startswith(k + " "):
            resto = txt[len(k) + 1:]
            return f"{v} {_letra(resto, False) if resto.split()[-1] not in POSICIONES else _sintagma(resto)}"
    for k, v in POSICIONES.items():
        if txt.endswith(" " + k) or txt == k:
            pos = v
            p = txt[: -len(k)].split()
            break
    for n in range(min(4, len(p)), 0, -1):
        trozo = " ".join(p[-n:])
        if trozo in NOMBRES:
            nombre, genero = NOMBRES[trozo]
            mods, resto, i = [], p[:-n], 0
            while i < len(resto):
                dos = " ".join(resto[i:i + 2])
                if dos in ADJETIVOS:
                    mods.append(_adj(dos, genero))
                    i += 2
                else:
                    mods.append(_adj(resto[i], genero))
                    i += 1
            if pos == "superpuesto" and genero == "f":
                pos = "superpuesta"
            return " ".join([nombre, *mods, pos]).strip()
    palabras = [PALABRAS.get(w) or (ADJETIVOS[w][1] if w in ADJETIVOS else w.lower()) for w in p]
    return " ".join([*palabras, pos]).strip()


def _frase(txt):
    """«X WITH Y AND Z» → «X con Y y Z»."""
    if " WITH " in txt:
        cabeza, resto = txt.split(" WITH ", 1)
        return f"{_frase(cabeza)} con {_frase(resto)}"
    if " AND " in txt:
        return " y ".join(_sintagma(t) for t in txt.split(" AND "))
    return _sintagma(txt)


def _letra(nombre, mayuscula):
    """«TURNED A» → «a girada»; «ALEF MAKSURA» → «álef maksura»."""
    if nombre in LETRAS:
        return LETRAS[nombre]
    p = nombre.split()
    sueltas = [i for i, w in enumerate(p) if len(w) == 1]
    if sueltas:
        i = sueltas[-1]
        base = p[i] if mayuscula else p[i].lower()
        mods = p[:i] + p[i + 1:]
    elif len(p) >= 2 and " ".join(p[-2:]) in LETRAS:
        base, mods = LETRAS[" ".join(p[-2:])], p[:-2]
    elif p[-1] == "DIGRAPH":
        return "dígrafo " + " ".join(LETRAS.get(w, w.lower()) for w in p[:-1])
    elif p[0] == "TONE":
        return "tono " + _frase(" ".join(p[1:]))
    elif nombre in PALABRAS:
        return PALABRAS[nombre]
    else:
        mods = [w for w in p if w in ADJETIVOS and w not in ("FARSI", "KEHEH")]
        base = " ".join(LETRAS.get(w, w.lower()) for w in p if w not in mods)
    extra, i = [], 0
    while i < len(mods):
        dos = " ".join(mods[i:i + 2])
        if dos in ADJETIVOS:
            extra.append(_adj(dos, "f"))
            i += 2
            continue
        w = mods[i]
        extra.append(NOMBRES[w][0] if w in NOMBRES else _adj(w, "f"))
        i += 1
    return " ".join([base, *extra]).strip()


def _letra_con(txt, mayuscula):
    if " WITH " in txt:
        cabeza, resto = txt.split(" WITH ", 1)
        return f"{_letra(cabeza, mayuscula)} con {_frase(resto)}"
    return _letra(txt, mayuscula)


RE_LETRA = re.compile(r"^(?P<esc>LATIN|GREEK|CYRILLIC|ARABIC|ARMENIAN|GEORGIAN|LAO|THAI)"
                      r"(?: (?P<caso>SMALL CAPITAL|CAPITAL|SMALL))? (?P<tipo>LETTER|LIGATURE|SYMBOL)"
                      r"(?: (?P<sc>SMALL CAPITAL))? (?P<nom>.+?)"
                      r"(?: (?P<forma>ISOLATED|FINAL|INITIAL|MEDIAL) FORM)?$")

# Dibujo de cajas: la forma sale de hacia dónde van las líneas.
FORMAS_CAJA = {
    frozenset("LR"): ("línea horizontal", "f"), frozenset("UD"): ("línea vertical", "f"),
    frozenset("DR"): ("esquina superior izquierda", "f"), frozenset("DL"): ("esquina superior derecha", "f"),
    frozenset("UR"): ("esquina inferior izquierda", "f"), frozenset("UL"): ("esquina inferior derecha", "f"),
    frozenset("UDR"): ("unión en T hacia la derecha", "f"), frozenset("UDL"): ("unión en T hacia la izquierda", "f"),
    frozenset("LRD"): ("unión en T hacia abajo", "f"), frozenset("LRU"): ("unión en T hacia arriba", "f"),
    frozenset("UDLR"): ("cruce", "m"), frozenset("L"): ("media línea izquierda", "f"),
    frozenset("R"): ("media línea derecha", "f"), frozenset("U"): ("media línea superior", "f"),
    frozenset("D"): ("media línea inferior", "f"),
}
DIRS = {"UP": "U", "DOWN": "D", "LEFT": "L", "RIGHT": "R", "HORIZONTAL": "LR", "VERTICAL": "UD"}
PESOS = {"LIGHT": ("fino", "fina"), "HEAVY": ("grueso", "gruesa"), "DOUBLE": ("doble", "doble"), "SINGLE": ("simple", "simple")}
DETALLE = {"LIGHT": "fina", "HEAVY": "gruesa", "DOUBLE": "doble", "SINGLE": "simple", "UP": "arriba", "DOWN": "abajo",
           "LEFT": "izquierda", "RIGHT": "derecha", "HORIZONTAL": "horizontal", "VERTICAL": "vertical", "AND": "y"}


def _caja(resto):
    p = resto.split()
    if "DIAGONAL" in p:
        if "CROSS" in p:
            return "caja: diagonales cruzadas"
        return "caja: diagonal " + ("de arriba a la derecha a abajo a la izquierda" if "UPPER RIGHT" in resto
                                     else "de arriba a la izquierda a abajo a la derecha")
    dirs = frozenset("".join(DIRS[w] for w in p if w in DIRS))
    forma, genero = FORMAS_CAJA.get(dirs, ("pieza", "f"))
    if "ARC" in p:
        forma = forma.replace("esquina", "esquina redondeada")
    pesos = [w for w in p if w in PESOS]
    trazos = {"DOUBLE DASH": 2, "TRIPLE DASH": 3, "QUADRUPLE DASH": 4}
    discont = next((n for k, n in trazos.items() if k in resto), None)
    if discont:
        forma += f" discontinua ({discont} trazos)"
        pesos = [w for w in pesos if w != "DOUBLE"]
    i = 0 if genero == "m" else 1
    if len(set(pesos)) <= 1 and (not pesos or p.index(pesos[0]) == 0):
        return f"caja: {forma} {PESOS[pesos[0]][i] if pesos else ''}".strip()
    detalle = " ".join(DETALLE.get(w, w.lower()) for w in p if w not in ("ARC", "DASH", "TRIPLE", "QUADRUPLE"))
    return f"caja: {forma} ({detalle})"


def traducir(n):
    m = RE_LETRA.match(n)
    if m:
        esc = ESCRITURAS[m["esc"]]
        caso = {"CAPITAL": " mayúscula", "SMALL": " minúscula", "SMALL CAPITAL": " versalita"}.get(m["caso"] or "", "")
        if m["sc"]:
            caso = " versalita"
        tipo = {"LETTER": "letra", "LIGATURE": "ligadura", "SYMBOL": "símbolo"}[m["tipo"]]
        if tipo == "símbolo":
            esc = ADJETIVOS[m["esc"]][0]
        out = f"{tipo} {esc}{caso} {_letra_con(m['nom'], m['caso'] == 'CAPITAL')}"
        if m["forma"]:
            out += ", forma " + ADJETIVOS[m["forma"]][1]
        return out
    if n.startswith("BOX DRAWINGS "):
        return _caja(n[len("BOX DRAWINGS "):])
    if n.startswith("COMBINING "):
        return _frase(n[len("COMBINING "):]) + " (combinable)"
    m = re.match(r"^(?:(ARMENIAN) )?MODIFIER LETTER (?:(CAPITAL|SMALL) )?(.+)$", n)
    if m:
        resto = m[3]
        if m[2] or len(resto.split(" WITH ")[0].split()[-1]) == 1:
            txt = ("mayúscula " if m[2] == "CAPITAL" else "") + _letra_con(resto, m[2] == "CAPITAL")
        else:
            txt = _frase(resto)
        return "letra modificadora " + txt + (" (armenio)" if m[1] else "")
    m = re.match(r"^(?:LATIN )?(SUPERSCRIPT|SUBSCRIPT) (?:LATIN )?(?:(SMALL|CAPITAL) LETTER )?(.+)$", n)
    if m:
        cual = "superíndice " if m[1] == "SUPERSCRIPT" else "subíndice "
        if m[2]:
            return cual + ("mayúscula " if m[2] == "CAPITAL" else "") + _letra_con(m[3], m[2] == "CAPITAL")
        return cual + _frase(m[3])
    m = re.match(r"^MATHEMATICAL ((?:[A-Z-]+ )*?)(CAPITAL|SMALL|DIGIT) (.+)$", n)
    if m:
        estilos = m[1].split()
        if m[2] == "DIGIT":
            return " ".join(["dígito", _frase(m[3]), "matemático", *[_adj(e, "m") for e in estilos]])
        caso = "mayúscula" if m[2] == "CAPITAL" else "minúscula"
        return " ".join([_letra(m[3], m[2] == "CAPITAL"), caso, "matemática", *[_adj(e, "f") for e in estilos]])
    m = re.match(r"^(EXTENDED ARABIC-INDIC|ARABIC-INDIC|LATIN|GREEK|CYRILLIC|ARABIC|ARMENIAN|GEORGIAN|LAO|THAI) (.+)$", n)
    if m:
        forma = re.search(r" (ISOLATED|FINAL|INITIAL|MEDIAL) FORM$", m[2])
        resto = m[2][: forma.start()] if forma else m[2]
        return _frase(resto) + (", forma " + ADJETIVOS[forma[1]][1] if forma else "") + f" ({ESCRITURA_SUELTA[m[1]]})"
    return None
