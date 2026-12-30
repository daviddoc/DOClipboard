#!/usr/bin/env python3
"""Genera los datos de emojis y símbolos de DOClipboard (ui/datos/).

    python3 scripts/generar-caracteres.py <node_modules> <DejaVuSansMono.ttf>

<node_modules> es una carpeta donde se ha hecho
    npm install emojibase-data cldr-annotations-full cldr-annotations-derived-full

Salida (se suben al repositorio; no hace falta regenerarlos salvo para
actualizar Unicode o cambiar el glosario):
- ui/datos/emojis.js: emojis hasta Emoji 15.0 (los que pintan Windows 11 y
  Kubuntu), con nombre y palabras clave en español (CLDR), atajos de GitHub
  y nombre en inglés para buscar, y sus variantes de tono de piel.
- ui/datos/simbolos.js: todos los caracteres de DejaVu Sans Mono fuera del
  ASCII básico, con nombre en español (scripts/nombres-simbolos-es.tsv, CLDR
  o las reglas de scripts/nombres_es.py), palabras clave en español sacadas
  del glosario de abajo y el bloque de Unicode en español. Nada en inglés:
  la búsqueda es en español.
- ui/fuentes/DejaVuSansMono.woff2: la fuente, para ver los símbolos igual en
  todos los equipos (en Windows no suele estar instalada), y
  android/fuentes/dejavu-mono.css con la misma fuente incrustada (para Android).

Requiere fontTools y brotli (pip install fonttools brotli).
"""
import json
import sys
import unicodedata
from pathlib import Path

from fontTools import unicodedata as fud
from fontTools.ttLib import TTFont

sys.path.insert(0, str(Path(__file__).resolve().parent))
from nombres_es import traducir  # noqa: E402

RAIZ = Path(__file__).resolve().parent.parent
MAX_EMOJI = 15.0  # Segoe UI Emoji (Windows 11) llega a 15.0

# ---------------------------------------------------------------------------
# Bloques de Unicode presentes en DejaVu Sans Mono, en español.
BLOQUES = {
    "Latin-1 Supplement": "Latín-1 (suplemento)",
    "Latin Extended-A": "Latín extendido A",
    "Latin Extended-B": "Latín extendido B",
    "Latin Extended-C": "Latín extendido C",
    "Latin Extended-D": "Latín extendido D",
    "Latin Extended Additional": "Latín extendido adicional",
    "IPA Extensions": "Alfabeto fonético (AFI)",
    "Spacing Modifier Letters": "Letras modificadoras",
    "Combining Diacritical Marks": "Diacríticos combinables",
    "Greek and Coptic": "Griego y copto",
    "Greek Extended": "Griego extendido",
    "Cyrillic": "Cirílico",
    "Cyrillic Supplement": "Cirílico (suplemento)",
    "Armenian": "Armenio",
    "Arabic": "Árabe",
    "Arabic Presentation Forms-A": "Árabe: formas de presentación A",
    "Arabic Presentation Forms-B": "Árabe: formas de presentación B",
    "Thai": "Tailandés",
    "Lao": "Lao",
    "Georgian": "Georgiano",
    "Phonetic Extensions": "Extensiones fonéticas",
    "Phonetic Extensions Supplement": "Extensiones fonéticas (suplemento)",
    "General Punctuation": "Puntuación general",
    "Supplemental Punctuation": "Puntuación suplementaria",
    "Superscripts and Subscripts": "Superíndices y subíndices",
    "Currency Symbols": "Monedas",
    "Letterlike Symbols": "Símbolos con forma de letra",
    "Number Forms": "Formas numéricas",
    "Arrows": "Flechas",
    "Supplemental Arrows-A": "Flechas suplementarias A",
    "Miscellaneous Symbols and Arrows": "Símbolos y flechas varios",
    "Mathematical Operators": "Operadores matemáticos",
    "Supplemental Mathematical Operators": "Operadores matemáticos suplementarios",
    "Miscellaneous Mathematical Symbols-A": "Símbolos matemáticos varios A",
    "Miscellaneous Mathematical Symbols-B": "Símbolos matemáticos varios B",
    "Mathematical Alphanumeric Symbols": "Letras y números matemáticos",
    "Miscellaneous Technical": "Técnicos varios",
    "Control Pictures": "Imágenes de control",
    "Box Drawing": "Dibujo de cajas",
    "Block Elements": "Bloques y sombreados",
    "Geometric Shapes": "Formas geométricas",
    "Miscellaneous Symbols": "Símbolos varios",
    "Dingbats": "Dingbats (adornos)",
    "Modifier Tone Letters": "Letras de tono",
    "Alphabetic Presentation Forms": "Formas alfabéticas de presentación",
    "Specials": "Especiales",
}

# ---------------------------------------------------------------------------
# Glosario: palabras de los nombres oficiales (en inglés) → palabras clave en
# español para buscar. No traduce el nombre (sería un galimatías palabra a
# palabra): solo añade términos. Lo que no está aquí (nombres de letras como
# ALPHA o BEH) se busca tal cual.
GLOSARIO = {
    "LETTER": "letra", "SMALL": "minúscula pequeña", "CAPITAL": "mayúscula", "LATIN": "latina",
    "GREEK": "griega griego", "CYRILLIC": "cirílica cirílico", "ARABIC": "árabe", "ARMENIAN": "armenia armenio",
    "GEORGIAN": "georgiana georgiano", "LAO": "lao", "THAI": "tailandés", "WITH": "con", "AND": "y", "OR": "o",
    "FORM": "forma", "MODIFIER": "modificadora", "BELOW": "debajo abajo", "ABOVE": "encima arriba",
    "BOX": "caja recuadro", "DRAWINGS": "dibujo líneas", "LEFT": "izquierda", "RIGHT": "derecha",
    "DOT": "punto", "DOTS": "puntos", "DOTTED": "punteado punteada con punto", "HEAVY": "gruesa grueso negrita",
    "LIGHT": "fina fino ligera", "DOUBLE": "doble", "SINGLE": "simple sencilla", "TRIPLE": "triple",
    "QUADRUPLE": "cuádruple", "SYMBOL": "símbolo", "HOOK": "gancho", "ARROW": "flecha", "ARROWS": "flechas",
    "ARROWHEAD": "punta de flecha", "MATHEMATICAL": "matemático matemática", "FUNCTIONAL": "funcional",
    "WHITE": "blanco blanca hueco vacío", "BLACK": "negro negra relleno lleno", "COMBINING": "combinable",
    "ISOLATED": "aislada", "DIAERESIS": "diéresis", "ACUTE": "tilde agudo acento", "GRAVE": "grave acento",
    "CIRCUMFLEX": "circunflejo", "TILDE": "virgulilla tilde", "MACRON": "macrón", "BREVE": "breve",
    "CARON": "caron háček", "CEDILLA": "cedilla", "OGONEK": "ogonek", "RING": "anillo", "STROKE": "trazo tachada",
    "MONOSPACE": "monoespaciada", "DOWN": "abajo", "UP": "arriba", "DOWNWARDS": "hacia abajo",
    "UPWARDS": "hacia arriba", "LEFTWARDS": "hacia la izquierda", "RIGHTWARDS": "hacia la derecha",
    "FINAL": "final", "INITIAL": "inicial", "MEDIAL": "medial", "TO": "a", "VERTICAL": "vertical",
    "HORIZONTAL": "horizontal", "DIAGONAL": "diagonal", "TURNED": "girada", "REVERSED": "invertida",
    "INVERTED": "invertida invertido", "ROTATED": "girado", "SIGN": "signo", "HALF": "media mitad",
    "LOWER": "inferior abajo", "UPPER": "superior arriba", "EQUAL": "igual", "EQUALS": "igual",
    "EQUIVALENT": "equivalente", "NOT": "no", "SQUARE": "cuadrado cuadrada", "BRACKET": "corchete",
    "PARENTHESIS": "paréntesis", "BAR": "barra", "LINE": "línea", "SUBSCRIPT": "subíndice",
    "SUPERSCRIPT": "superíndice volado", "DIGIT": "dígito número", "TONE": "tono", "MARK": "marca signo",
    "QUOTATION": "comillas", "STAR": "estrella", "OPEN": "abierto abierta", "CLOSED": "cerrado cerrada",
    "LIGATURE": "ligadura", "ORNAMENT": "adorno", "FRACTION": "fracción", "VULGAR": "fracción",
    "ONE": "uno", "TWO": "dos", "THREE": "tres", "FOUR": "cuatro", "FIVE": "cinco", "SIX": "seis",
    "SEVEN": "siete", "EIGHT": "ocho", "NINE": "nueve", "ZERO": "cero", "TEN": "diez",
    "CIRCLE": "círculo", "CIRCLED": "en círculo", "BLOCK": "bloque", "QUADRANT": "cuadrante",
    "SHADE": "sombreado sombra trama", "SHADOWED": "con sombra", "COMMA": "coma", "COLON": "dos puntos",
    "SEMICOLON": "punto y coma", "DASH": "raya guion", "HYPHEN": "guion", "ASTERISK": "asterisco",
    "SPACE": "espacio", "LONG": "largo larga", "SHORT": "corto corta", "ANGLE": "ángulo",
    "LESS-THAN": "menor que", "GREATER-THAN": "mayor que", "PLUS": "más suma", "MINUS": "menos resta",
    "MULTIPLICATION": "multiplicación por", "DIVISION": "división entre", "PERCENT": "por ciento porcentaje",
    "PER": "por", "MILLE": "mil", "CURL": "rizo", "CURLY": "rizado llave", "ACCENT": "acento",
    "CROSS": "cruz", "CROSSED": "cruzado tachado", "TOP": "arriba superior", "BOTTOM": "abajo inferior",
    "MIDDLE": "medio centro", "CENTRE": "centro", "CENTRED": "centrado", "MEDIUM": "mediano mediana",
    "CORNER": "esquina", "DIAMOND": "rombo diamante", "LOZENGE": "rombo", "TRIANGLE": "triángulo",
    "TRIANGULAR": "triangular", "HEART": "corazón", "POINTING": "que apunta", "INDEX": "índice dedo",
    "HAND": "mano", "APOSTROPHE": "apóstrofo", "PRIME": "prima minuto", "BULLET": "viñeta punto",
    "ROOT": "raíz", "SQUARE ROOT": "raíz cuadrada", "INTEGRAL": "integral", "SUBSET": "subconjunto",
    "SUPERSET": "superconjunto", "ELEMENT": "elemento pertenece", "OF": "de", "EMPTY": "vacío",
    "SET": "conjunto", "UNION": "unión", "INTERSECTION": "intersección", "LOGICAL": "lógico",
    "APPROXIMATELY": "aproximadamente", "ALMOST": "casi aproximadamente", "INFINITY": "infinito",
    "SUM": "suma sumatorio", "PRODUCT": "producto", "DEGREE": "grado", "CELSIUS": "celsius",
    "FAHRENHEIT": "fahrenheit", "MICRO": "micro", "TELEPHONE": "teléfono", "SCISSORS": "tijeras",
    "CHECK": "visto check marca", "BALLOT": "casilla votación", "X": "x", "SUIT": "palo naipe carta",
    "SPADE": "picas", "CLUB": "tréboles", "HEARTS": "corazones", "DIAMONDS": "diamantes rombos",
    "CHESS": "ajedrez", "KING": "rey", "QUEEN": "reina dama", "ROOK": "torre", "BISHOP": "alfil",
    "KNIGHT": "caballo", "PAWN": "peón", "MUSIC": "música", "MUSICAL": "musical", "NOTE": "nota",
    "NOTES": "notas", "FLAT": "bemol", "SHARP": "sostenido", "NATURAL": "becuadro", "SUN": "sol",
    "MOON": "luna", "CLOUD": "nube", "UMBRELLA": "paraguas", "SNOWMAN": "muñeco de nieve",
    "FLOWER": "flor", "FLORAL": "floral flor", "FLORETTE": "florecilla", "PENCIL": "lápiz", "PEN": "pluma",
    "NIB": "plumilla", "ENVELOPE": "sobre carta", "AIRPLANE": "avión", "WARNING": "aviso advertencia",
    "SKULL": "calavera", "RADIOACTIVE": "radiactivo", "BIOHAZARD": "riesgo biológico", "PEACE": "paz",
    "YIN": "yin", "YANG": "yang", "RECYCLING": "reciclaje reciclar", "WHEEL": "rueda", "GEAR": "engranaje",
    "SNOWFLAKE": "copo de nieve", "SPARKLE": "destello", "FEATHERED": "emplumada", "BLACK-FEATHERED": "emplumada negra",
    "TEARDROP-SPOKED": "radios de lágrima", "PINWHEEL": "molinillo", "BALLOON-SPOKED": "radios de globo",
    "OUTLINED": "contorno perfilado", "DIE": "dado", "FACE": "cara", "SMILING": "sonriente",
    "FROWNING": "triste", "EARTH": "tierra", "GLOBE": "globo", "HOURGLASS": "reloj de arena",
    "WATCH": "reloj", "KEYBOARD": "teclado", "ERASE": "borrar", "RETURN": "retorno intro",
    "ENTER": "intro", "SHIFT": "mayúsculas", "OPTION": "opción", "COMMAND": "comando", "PLACE": "lugar",
    "INTEREST": "interés", "HELM": "timón", "EJECT": "expulsar", "POWER": "encendido", "QUAD": "cuadro",
    "APL": "apl", "TACK": "tachuela", "STILE": "barra", "CARET": "intercalación acento circunflejo",
    "TOPBAR": "barra superior", "OVERLINE": "sobrerrayado", "UNDERBAR": "subrayado", "UNDERLINE": "subrayado",
    "LOW": "bajo baja", "HIGH": "alto alta", "RAISED": "elevado volado", "EXTENDED": "extendido",
    "EXTENSION": "extensión", "SEPARATOR": "separador", "STRAIGHT": "recto recta", "CURVED": "curvo curva",
    "ARC": "arco", "BROKEN": "rota partida", "WAVY": "ondulado", "ZIGZAG": "zigzag", "SQUIGGLE": "garabato",
    "QUESTION": "interrogación pregunta", "EXCLAMATION": "exclamación", "NUMBER": "número",
    "NUMERO": "número", "ORDINAL": "ordinal", "INDICATOR": "indicador", "FEMININE": "femenino",
    "MASCULINE": "masculino", "SECTION": "sección párrafo", "PILCROW": "calderón párrafo",
    "COPYRIGHT": "copyright derechos", "REGISTERED": "registrada marca", "TRADE": "comercial",
    "CURRENCY": "moneda divisa", "EURO": "euro", "POUND": "libra", "YEN": "yen", "CENT": "céntimo centavo",
    "DOLLAR": "dólar", "RUPEE": "rupia", "WON": "won", "PESETA": "peseta", "FRANC": "franco",
    "LIRA": "lira", "NAIRA": "naira", "SHEQEL": "séquel", "DONG": "dong", "KIP": "kip", "TUGRIK": "tugrik",
    "DRACHMA": "dracma", "PESO": "peso", "GUARANI": "guaraní", "AUSTRAL": "austral", "HRYVNIA": "grivna",
    "CEDI": "cedi", "TENGE": "tenge", "RUBLE": "rublo", "BITCOIN": "bitcoin", "LARI": "lari",
    "ELLIPSIS": "puntos suspensivos", "HORIZONTAL ELLIPSIS": "puntos suspensivos", "EM": "eme larga",
    "EN": "ene media", "FIGURE": "cifra", "PUNCTUATION": "puntuación", "THIN": "fino estrecho",
    "HAIR": "muy fino", "ZERO WIDTH": "ancho cero", "WIDTH": "ancho", "NO-BREAK": "no separable duro",
    "SOFT": "blando discrecional", "JOINER": "unión", "NON-JOINER": "no unión", "MARKS": "marcas",
    "FORMS": "formas", "PRESENTATION": "presentación", "DOUBLE-STRUCK": "doble trazo pizarra",
    "SCRIPT": "caligráfica manuscrita", "FRAKTUR": "gótica fraktur", "BOLD": "negrita", "ITALIC": "cursiva",
    "SANS-SERIF": "sin serifa palo seco", "OPERATOR": "operador", "PRECEDES": "precede",
    "SUCCEEDS": "sucede", "CONTAINS": "contiene", "DOES": "no", "NEITHER": "ni", "NOR": "ni",
    "BUT": "pero", "IMAGE": "imagen", "ORIGINAL": "original", "NORMAL": "normal", "SUBGROUP": "subgrupo",
    "THE": "el", "BY": "por", "ON": "sobre", "AS": "como", "FOR": "para", "NO": "no",
    "CROP": "recorte", "VANE": "veleta", "DEL": "suprimir", "PIECE": "pieza", "TORTOISE": "tortuga",
    "SHELL": "caparazón", "TRIANGLE-HEADED": "punta triangular", "RIGHT-SHADOWED": "sombra derecha",
    "EGYPTOLOGICAL": "egiptológica", "QUARTERS": "cuartos", "QUARTER": "cuarto", "EIGHTHS": "octavos",
    "EIGHTH": "octavo", "FIFTHS": "quintos", "THIRDS": "tercios", "THIRD": "tercio", "SIXTHS": "sextos",
    "SIXTH": "sexto", "FULL": "completo lleno", "SHOE": "zapato", "BRIDGE": "puente", "BELT": "cinturón",
    "TAIL": "cola", "RETROFLEX": "retrofleja", "DIGRAPH": "dígrafo", "LEG": "pata", "BARRED": "con barra tachada",
    "DOTLESS": "sin punto", "CLICK": "chasquido clic", "OVERLAY": "superpuesto", "POINTED": "puntiagudo",
    "LEFT-POINTING": "apunta a la izquierda", "RIGHT-POINTING": "apunta a la derecha",
    "UP-POINTING": "apunta arriba", "DOWN-POINTING": "apunta abajo", "SIDEWAYS": "de lado",
    "PEDESTAL": "pedestal", "NORTH": "norte", "SOUTH": "sur", "EAST": "este", "WEST": "oeste",
    "INTERLINEAR": "interlineal", "ANNOTATION": "anotación", "BACKSLASH": "barra invertida",
    "SOLIDUS": "barra", "SLASH": "barra", "TILDE OPERATOR": "virgulilla", "DEGREES": "grados",
    "ANGSTROM": "angstrom", "OHM": "ohmio", "KELVIN": "kelvin", "ESTIMATED": "estimado e",
    "ROMAN": "romano", "NUMERAL": "numeral número", "CONTROL": "control", "REPLACEMENT": "sustitución",
    "CHARACTER": "carácter", "OBJECT": "objeto", "SPECIAL": "especial", "VOWEL": "vocal",
    "CONSONANT": "consonante", "SIGMA": "sigma", "PI": "pi", "DELTA": "delta", "ALPHA": "alfa",
    "BETA": "beta", "GAMMA": "gamma", "LAMDA": "lambda", "MU": "mu", "OMEGA": "omega", "THETA": "theta",
    "PHI": "fi", "PSI": "psi", "CHI": "ji", "EPSILON": "épsilon", "RHO": "ro", "TAU": "tau",
    "NABLA": "nabla", "PARTIAL": "parcial", "DIFFERENTIAL": "diferencial", "INCREMENT": "incremento",
    "PROPORTIONAL": "proporcional", "THEREFORE": "por tanto", "BECAUSE": "porque", "RATIO": "razón",
    "IDENTICAL": "idéntico", "PARALLEL": "paralelo", "PERPENDICULAR": "perpendicular", "MEASURED": "medido",
    "RIGHT ANGLE": "ángulo recto", "TIMES": "por multiplicación", "DOT OPERATOR": "punto multiplicación",
    "RING OPERATOR": "composición", "ASTERISK OPERATOR": "asterisco", "BULLET OPERATOR": "viñeta",
    "CUBE": "cúbica", "FOURTH": "cuarta", "EXISTS": "existe", "THERE": "hay", "ALL": "todo para todo",
    "NAND": "nand", "XOR": "xor", "CHECKER": "damero", "BOARD": "tablero", "SHADED": "sombreado",
    "HATCHED": "rayado", "FILL": "relleno", "SMALL SQUARE": "cuadradito", "RECTANGLE": "rectángulo",
    "PARALLELOGRAM": "paralelogramo", "ELLIPSE": "elipse", "PENTAGON": "pentágono", "HEXAGON": "hexágono",
    "OCTAGON": "octógono", "CURVE": "curva", "WAVE": "onda", "CIRCUIT": "circuito", "SPIRAL": "espiral",
    "TWISTED": "retorcido", "WEDGE": "cuña", "OPEN-HEADED": "punta abierta", "HEADED": "con punta",
    "DASHED": "discontinua a trazos", "TRIPLE DASH": "triple raya", "QUADRUPLE DASH": "cuádruple raya",
    "ARC DOWN": "arco abajo", "HOUSE": "casa", "OFFICE": "oficina", "BUILDING": "edificio",
    "VICTORY": "victoria", "WRITING": "escribir", "TEARDROP": "lágrima", "PROPELLER": "hélice",
    "ASTERISM": "asterismo", "REFERENCE": "referencia", "DAGGER": "daga obelisco cruz", "INTERROBANG": "interrobang",
    "LOZENGE": "rombo", "SNOW": "nieve", "RAIN": "lluvia", "THUNDER": "trueno", "LIGHTNING": "rayo",
    "ANCHOR": "ancla", "CROSSED SWORDS": "espadas", "SWORDS": "espadas", "FLAG": "bandera",
    "SCALES": "balanza", "ALEMBIC": "alambique", "COFFIN": "ataúd", "URN": "urna", "MALE": "masculino hombre",
    "FEMALE": "femenino mujer", "MERCURY": "mercurio", "VENUS": "venus", "MARS": "marte",
    "JUPITER": "júpiter", "SATURN": "saturno", "URANUS": "urano", "NEPTUNE": "neptuno", "PLUTO": "plutón",
    "ARIES": "aries", "TAURUS": "tauro", "GEMINI": "géminis", "CANCER": "cáncer", "LEO": "leo",
    "VIRGO": "virgo", "LIBRA": "libra", "SCORPIUS": "escorpio", "SAGITTARIUS": "sagitario",
    "CAPRICORN": "capricornio", "AQUARIUS": "acuario", "PISCES": "piscis", "WHEELCHAIR": "silla de ruedas",
    "HOT": "caliente", "SPRINGS": "termas", "FUEL": "combustible", "PUMP": "surtidor", "COFFEE": "café",
    "BEVERAGE": "bebida", "ATOM": "átomo", "FLEUR-DE-LIS": "flor de lis", "CADUCEUS": "caduceo",
    "STAFF": "bastón", "ANKH": "anj", "ORTHODOX": "ortodoxa", "CHI RHO": "crismón", "STAR AND CRESCENT": "media luna",
    "CRESCENT": "media luna", "HAMMER": "martillo", "SICKLE": "hoz", "WHEEL OF DHARMA": "rueda dharma",
    "TRIGRAM": "trigrama", "DIGRAM": "digrama", "MONOGRAM": "monograma", "LATIN CROSS": "cruz latina",
    "CAUTION": "precaución", "HIGH VOLTAGE": "alto voltaje", "PROHIBITED": "prohibido", "ENTRY": "entrada",
}


# Las piezas de las cajas no se llaman «esquina» ni «T» en Unicode.
FRASES = {
    "DOWN AND RIGHT": "esquina superior izquierda", "DOWN AND LEFT": "esquina superior derecha",
    "UP AND RIGHT": "esquina inferior izquierda", "UP AND LEFT": "esquina inferior derecha",
    "VERTICAL AND RIGHT": "unión t derecha", "VERTICAL AND LEFT": "unión t izquierda",
    "DOWN AND HORIZONTAL": "unión t abajo", "UP AND HORIZONTAL": "unión t arriba",
    "VERTICAL AND HORIZONTAL": "cruce cruz", "FULL BLOCK": "bloque lleno relleno",
}


def palabras_es(nombre_en):
    claves = [v for k, v in FRASES.items() if k in nombre_en]
    palabras = nombre_en.split()
    for i, p in enumerate(palabras):
        if p in GLOSARIO:
            claves.append(GLOSARIO[p])
        if i + 1 < len(palabras) and f"{p} {palabras[i + 1]}" in GLOSARIO:
            claves.append(GLOSARIO[f"{p} {palabras[i + 1]}"])
    return " ".join(dict.fromkeys(" ".join(claves).split()))


def cldr(raiz):
    out = {}
    for rel, clave in (("cldr-annotations-derived-full/annotationsDerived/es/annotations.json", "annotationsDerived"),
                       ("cldr-annotations-full/annotations/es/annotations.json", "annotations")):
        datos = json.loads((raiz / rel).read_text())[clave]["annotations"]
        for ch, v in datos.items():
            out[ch] = (v.get("tts", [""])[0], v.get("default", []))
    return out


def manuales():
    out = {}
    for linea in (RAIZ / "scripts/nombres-simbolos-es.tsv").read_text().splitlines():
        if linea.strip() and not linea.startswith("#"):
            cp, nombre = linea.split("\t", 1)
            out[int(cp, 16)] = nombre.strip()
    return out


def simbolos(fuente, es):
    f = TTFont(fuente)
    a_mano = manuales()
    lista, bloques = [], []
    sin_traducir = []
    for cp in sorted(f.getBestCmap()):
        ch = chr(cp)
        if cp <= 0x7F or 0xE000 <= cp <= 0xF8FF or unicodedata.category(ch) in ("Cc", "Cs", "Co", "Cn"):
            continue
        en = unicodedata.name(ch, "")
        if not en:
            continue
        bloque = BLOQUES.get(fud.block(ch), fud.block(ch))
        if bloque not in bloques:
            bloques.append(bloque)
        tts, kws = es.get(ch, ("", []))
        # Nombre en español: a mano, CLDR o por familias. La búsqueda es solo en español.
        nombre = a_mano.get(cp) or tts or traducir(en)
        if not nombre:
            sin_traducir.append(f"{cp:04X} {en}")
            nombre = en.lower()
        claves = " ".join(dict.fromkeys(" ".join([*kws, palabras_es(en)]).split()))
        lista.append([ch, nombre, claves, bloques.index(bloque), unicodedata.category(ch)])
    if sin_traducir:
        print(f"Sin nombre en español ({len(sin_traducir)}); añádelos a scripts/nombres-simbolos-es.tsv:")
        print("\n".join(sin_traducir))
    return {"bloques": bloques, "lista": lista}


def emojis(raiz):
    em = raiz / "emojibase-data"
    es = json.loads((em / "es/data.json").read_text())
    en = {e["hexcode"]: e["label"] for e in json.loads((em / "en/data.json").read_text())}
    sc_es = json.loads((em / "es/shortcodes/cldr.json").read_text())
    sc_gh = json.loads((em / "en/shortcodes/github.json").read_text())
    grupos = [g["message"][:1].upper() + g["message"][1:] for g in json.loads((em / "es/messages.json").read_text())["groups"]]
    lista = []
    for e in sorted(es, key=lambda e: e.get("order", 1 << 30)):
        if e.get("group") == 2 or float(e.get("version", 99)) > MAX_EMOJI:  # 2 = componentes (tonos sueltos)
            continue
        def codigos(tabla):
            v = tabla.get(e["hexcode"], [])
            return v if isinstance(v, list) else [v]
        claves = " ".join(dict.fromkeys(" ".join([
            *e.get("tags", []), *[c.replace("_", " ") for c in codigos(sc_es)], *[c.replace("_", " ") for c in codigos(sc_gh)], en.get(e["hexcode"], ""),
        ]).lower().split()))
        tonos = [s["emoji"] for s in e.get("skins", []) if float(s.get("version", 99)) <= MAX_EMOJI and isinstance(s.get("tone"), int)]
        lista.append([e["emoji"], e["label"], claves, e.get("group", 9), tonos if len(tonos) == 5 else 0])
    return {"grupos": grupos, "lista": lista}


def escribir(nombre, variable, datos, comentario):
    destino = RAIZ / "ui/datos" / nombre
    destino.parent.mkdir(parents=True, exist_ok=True)
    js = json.dumps(datos, ensure_ascii=False, separators=(",", ":"))
    destino.write_text(f"// {comentario}\n// Generado por scripts/generar-caracteres.py: no editar a mano.\nwindow.{variable} = {js};\n")
    print(f"{destino.relative_to(RAIZ)}: {len(datos['lista'])} caracteres, {destino.stat().st_size // 1024} KB")


def main():
    raiz, fuente = Path(sys.argv[1]), Path(sys.argv[2])
    es = cldr(raiz)
    escribir("simbolos.js", "DOC_SIMBOLOS", simbolos(fuente, es), "Todos los caracteres de DejaVu Sans Mono fuera del ASCII básico.")
    escribir("emojis.js", "DOC_EMOJIS", emojis(raiz), f"Emojis hasta Emoji {MAX_EMOJI} (emojibase-data, CLDR en español).")
    woff2 = RAIZ / "ui/fuentes/DejaVuSansMono.woff2"
    woff2.parent.mkdir(parents=True, exist_ok=True)
    f = TTFont(fuente)
    f.flavor = "woff2"
    f.save(woff2)
    print(f"{woff2.relative_to(RAIZ)}: {woff2.stat().st_size // 1024} KB")
    # Para Android: desde file:// el WebView no carga fuentes sueltas, así que va incrustada.
    import base64
    css = RAIZ / "android/fuentes/dejavu-mono.css"
    css.write_text("/* Generado por scripts/generar-caracteres.py. DejaVu Sans Mono (LICENCIA-DejaVu.txt). */\n"
                   "@font-face { font-family: \"DOC DejaVu Sans Mono\"; src: url(data:font/woff2;base64,"
                   + base64.b64encode(woff2.read_bytes()).decode() + ") format(\"woff2\"); }\n")


if __name__ == "__main__":
    main()
