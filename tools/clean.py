"""What e-texts have in their lines that is no part of the work: the codes by
which a line is found again (MU_1,1.2), the pages of the edition ([p. 12]), the
numbers of its notes ([3]), and signs for syllables that are lost (_ _ ^ _).

The codes are taken out after the rows are made, since their numbers name the
rows. Notes and headings by an editor are another matter: which lines those are
is in translations/clean/, by tools/notes.py."""

import difflib
import re
import zlib

UPPER = "A-ZĀĪŪṚḶŚṢṬḌṆÑṄḤṂ"
# The parts of a code: letters, a low line, and what has a number in it
NUMBER = r"[\w.,:*+/\-]*\d(?:[\w.,:*/\-]*\w)?"
CODE = re.compile(rf"(?:=\s*)?\(?(?<![^\W_])_{{0,2}}[{UPPER}][\w.\-]{{0,15}}?_(?:[A-Za-z.]{{1,5}}[_ ]?)?{NUMBER}(?:\(\d+\))?\)?[:.]?(?:\s*\([A-Z]\w{{1,8}}_[\d.,]+\))?")
# The same in brackets, with what else stands there: (KauśS_2,1[10].1), [_Mvu_1.1_], [Brh_1,1.]
WHOLE = re.compile(
    rf"(?P<open>[(\[])(?P<same>=?)[*=_ ]*(?P<work>[{UPPER}][^\W\d_]{{0,20}})[\w.\-]{{0,15}}?_[\w.,:;/§*–\-]*"
    r"(?:\[[\w.]{1,6}\][\w.,:;/§*–\-]*)?(?: [\d.]+)?[)\]]"
)
# Codes that go on in brackets: Mn_3.67[57M], Mmk_52.[1].1
MORE = re.compile(rf"(?<![^\W_])[{UPPER}][\w\-]{{0,15}}_[\d.,*:]*\[\w{{1,5}}\](?:\.?\d+[a-z]{{0,2}})?")
# But not where a commentator quotes: ‘‘...’’ [RV_4,30.1] iti, or names a rule of a grammar
QUOTED = re.compile(r"(?:[’”\"]|''|\.{4,}|yathā)\s*$")
CITED = {"Pa", "Pā", "Kāt", "Ipv", "MVUT", "BhP", "BrhUp", "KAS", "Vārttika", "Gaṇapāṭha"}
# The same without a low line: KAZ03.2.01/
PLAIN = re.compile(rf"(?<![^\W_])[{UPPER}][A-Za-z{UPPER}āīūṛśṣṭ]{{1,8}}\d+[.,]\d+(?:[.,:\-]?\w)*(?:/(?!/))?:?")
JOINED = re.compile(rf"__[{UPPER}]\w*?_\w+")
# What was left of a code between the bars that it stood in
BARS = re.compile(r"(//|\|\||॥|‖|/|\|)(?:\s+(?:\1|/|\||॥))+(?=\s|$)")
PAGE = re.compile(
    r"\[\[?\s*(?:(?:Pt|Vol)\.?\s*\d+\s*)?(?:pages?|pp?|pg|fol|f)\.?\s*[\divxlc]+[^\[\]]{0,16}\]\]?"
    r"|\((?:Vaidya|Page|page|p|pp|P|Pg|pg|fol|f|ed)\.?\s*\d+[^()]{0,12}\)"
    r"|\[\d{1,4},\s*[ivx]+\]|\[\[\d+\s+\d+\]\]|\[?page\d{3,}\+?\s*\d*\]?",
    re.I,
)
# Codes that begin with a number: 13,022.019d@007A_0149, <12325.4/072>, 005/08/., {1,141}, {2/17: E2,4: yat},
# and the numbers of lines or leaves before them: 25a g], 13:
COUNTED = re.compile(
    r"(?<!\S)\d\d,\d{3}\.\d{3}\w{0,2}(?:[@*]\w+)*|<\d+[.,]\d+[\d.,/ -]*>|(?<!\S)\d{3}/\d\d/\.|\*?\{\*?\s*\d+(?:\s*[.,/]\s*\d+)*\s*\*?\}\*?"
    r"|\*?\{\*?\d+/\d+:[^{}]*\}\*?|\((?:\d+(?:st|nd|rd|th) line|line \d+|side heading)[^()]{0,12}\)|\[\s*vol\.?\s*\d+,?\s*page\s*\d+\]|@?-{6,}[- ]*"
    r"|^\s*\d{1,4}[ab] (?:k|kh|g|gh)\]|^\s*\d{1,3}:\s{3,}",
    re.I,
)
# The numbers of notes: in brackets on a word, not those that count verses
NOTE = re.compile(r"(?<=[^\W\d_])(?:\[\*?\d{1,4}\]|\{\*?\d{1,4}\}|\((?:\*|fn\.?\s*)\d{1,4}\)|<\d{1,4}>|‹\d{1,4}›)")
DOTS = re.compile(r"\.{4,}|(?:(?<=\s)\.\s+){3,}\.?")
# A syllable that is lost: its sign, alone or with others, or with letters that are left
LOST = re.compile(r"[_^˘⏑¯×X]+|(?=.*[_^])[_^.]+")
PERHAPS = re.compile(r"[-–—xv]")


def gaps(text):
    """The signs for lost syllables, one after another, as one ellipsis."""
    out, run = [], []

    def end():
        sure = any(LOST.fullmatch(t) for t in run)
        out.extend(["…"] if sure and len(run) > 1 or len(run) > 2 else run)
        run.clear()

    for token in text.split(" "):
        if token and (LOST.fullmatch(token) or PERHAPS.fullmatch(token)):
            run.append(token)
            continue
        end()
        if token:
            out.append(token)
    end()
    return " ".join(out)


def codes(text):
    """A line without the codes of its verses, with those of what it quotes."""
    kept = []

    def whole(m):
        if m["same"] or m["work"] in CITED or QUOTED.search(text, 0, m.start()):
            kept.append(m[0])
            return f"\x00{len(kept) - 1}\x00"
        return " "

    if "_" not in text:
        return text
    text = CODE.sub(" ", MORE.sub(" ", WHOLE.sub(whole, text)))
    return re.sub("\x00(\\d+)\x00", lambda m: kept[int(m[1])], text)


def line(text):
    """A line without all that."""
    if not re.search(r"[\d_^˘⏑¯×\[({<‹@]|-{6}|(?i:google|gangotri|cc-0)|\.{4}|(?:[-–—x] ){2}", text):
        return text
    text = JOINED.sub(" ", text)
    text = COUNTED.sub(" ", SCANNED.sub(" ", text))
    text = PAGE.sub(" ", PLAIN.sub(" ", codes(text)))
    text = re.sub(r"(?<=[eo])@(?=[^\W\d_])", "’", text)
    text = re.sub(r"(?:(?<=\s)>\s*)?\[\[(\d[.\d]*)\]\]", r"(\1)", re.sub(r"^\s*\{([^{}]*)\}\s*$", r"\1", text))
    text = NOTE.sub(lambda m: " " if text[m.start() - 1] in "ḥṃ" else "", text)
    text = gaps(DOTS.sub(" … ", text))
    text = re.sub(r"_*\s*…(?:\s*…)+|_+\s*…", " …", text)
    text = BARS.sub(r"\1", re.sub(r"[ \t]+", " ", text))
    return re.sub(r"\[\s*\]|\(\s*\)", "", text).strip()


# Words of English, German and French that no word of Sanskrit looks like
FOREIGN = set(
    "the of and with by from for this that not but were was which edition reading readings reads read manuscript manuscripts mss notes lines verses chapter "
    "pages missing omitted omits correct corrected correction see also only here added following beginning according should would been its between after before "
    "words first second third commentary translation unclear illegible blank folio heading damaged printed book section introduction preface index appendix "
    "footnote copyright input encoding version project who whom whose what when where there these those they their them his her him she we our you your "
    "have had does did will can may must very more most other others such same than then into upon under over one two three four five between because "
    "cannot could might shall some any all each both either neither nor so if how why while through without within against about being is it as at are "
    "und der nicht erhalten mit von fehlt siehe zeile versgruppe regeln handschrift blatt oder auch nach ist lücke anfang ende bei korrigiert wohl ein eine "
    "einen einer eines sich wird wurde werden dem den ich er sie wir ihr zu auf für aus wie wenn aber noch war hatte als dass daß "
    "dans est avec sur manuscrit lire texte une qui que pour par".split()
)
# Of these, those that Sanskrit has too, and count for little
SHARED = set("so is it as at are all may can will did one had den er sie als her him he then six par sur est une bei war sich dem auf his they den eine mit you we our if any".split()) - set("they you we our his if".split())
MAYBE = re.compile(r"[fqwxz]|\b(?:" + "|".join(sorted(FOREIGN - SHARED)) + r")\b", re.I)
TIBETAN = re.compile(r"(?:zhes|źes|bzhin|gzhan|bzhi|zhing|gzugs|pa'?i|dang|daṅ|gyi|kyi|ces|bya|ba'?i|byang|byaṅ|chub|rnams?|thams|cad|shes|śes|rab|sems|dag|ste|cing|yang|yaṅ|bzang|gzung|zla|zad|zin|zer|gzhi|bcom|ldan|'das|gis|kyis|las|nas|pas|bar)")


WYLIE = re.compile(r"zh|dz|tz|ź|^'|^[bg]z|^zl|^(?:zad|zin|zer|za|zas|zug|zur|zags|wa|bza'?|gzi)$")
SCANNED = re.compile(r"^.{0,12}\bCC-0\b.*|^/quote\{.*|^devdot\b.*|\b[ID]i?[gq][il]+[tl]i?[sz]ed\s+by\s+(?:Google|eGangotri|Sri\s+Mu\w*.*|S3.*)", re.I)
MACRO = re.compile(r"\\[A-Za-z]+")


def tex(lines):
    """The lines of a text that is a source for TeX, without its comments and
    commands; other texts as they are. "" for those that go."""
    if sum(bool(MACRO.search(x)) for x in lines) < 20:
        return lines
    out = []
    for x in lines:
        x = re.sub(r"(?<!\\)%.*", "", x)
        for _ in range(3):
            x = re.sub(r"\\(?:text|emph|math)\w*\s*\{([^{}]*)\}", r"\1", x)
        x = re.sub(r"\\(?:footnote|label|ref|cite|vspace|hspace|begin|end|marginpar|index)\*?(?:\[[^\]]*\])?\{[^{}]*\}", " ", x)
        x = re.sub(r"\[[^\[\]]*\\[^\[\]]*\]", " ", x)
        out.append(" ".join(MACRO.sub(" ", x).replace("~", " ").split()))
    return out


def foreign(text):
    """How foreign a line is: 0 not at all, 1 perhaps, 2 surely."""
    if not MAYBE.search(text):
        return 0
    words = re.findall(r"[^\W\d_]+", text.lower())
    if not words or sum(bool(TIBETAN.fullmatch(w)) for w in words) >= max(2, 0.2 * len(words)):
        return 0
    sure = [w for w in words if w in FOREIGN and w not in SHARED]
    known = sum(w in FOREIGN for w in words)
    # Letters that Sanskrit has not, and none of its own
    odd = sum(len(w) > 1 and bool(re.search(r"[fqwxz]", w)) and w not in FOREIGN for w in words)
    own = sum(bool(re.search(r"[āīūṛṝḷṃḥṅñṭḍṇśṣ]", w)) for w in words)
    if not sure and any(WYLIE.search(w) for w in words):
        return 0
    if len(sure) >= 2 and (known + odd) >= 0.3 * len(words) and own <= 0.25 * len(words):
        return 2
    return int(bool(sure or odd))


def total(line):
    """A short sum of a line, to know it again."""
    return f"{zlib.crc32(line.strip().encode()):08x}"


LETTER = re.compile(r"[^\W\d_]")


def without_words(segment, line):
    """The analysis of a segment without the words that its line lost."""
    words, left = segment.get("full_analysis") or [], [c for c in line.lower() if LETTER.match(c)]
    letters = [(c, n) for n, w in enumerate(words) for c in (w["unsandhied"] or "").lower() if LETTER.match(c)]
    if not words or len(left) + 3 >= len(letters):
        return words
    kept = [0] * len(words)
    for _, b, size in difflib.SequenceMatcher(None, left, [c for c, _ in letters], autojunk=False).get_matching_blocks():
        for k in range(size):
            kept[letters[b + k][1]] += size > 1 or len(left) < 8
    long = [sum(1 for c in w["unsandhied"] or "" if LETTER.match(c)) for w in words]
    return [w for w, k, n in zip(words, kept, long) if 2 * k >= n]


def without_notes(segments, judged):
    """The segments without what editors added, and those that are gone whole.
    `judged` is what translations/clean/ has for the text."""
    lines = tex([s["original"].strip() for s in segments])
    out, gone = [], set()
    for segment, left in zip(segments, lines):
        number = segment["segmentnr"].partition(":")[2]
        was, verdict = judged.get(number, (None, 0))
        was = was == total(segment["original"])
        for part in verdict if was and verdict != 1 else []:
            left = left.replace(part, " ", 1)
        left = SCANNED.sub(" ", left)
        if not LETTER.search(left) and LETTER.search(segment["original"]) or was and verdict == 1 or foreign(line(left)) == 2:
            gone.add(segment["segmentnr"])
        elif left != segment["original"].strip():
            out.append({**segment, "original": left, "full_analysis": without_words(segment, left)})
        else:
            out.append(segment)
    # A book that is all in a Western language stays as it is
    return (out, gone) if len(out) > 0.04 * len(segments) else (segments, set())


# What the model that made the English said of its task, not of the text
GIVEN = (
    r"(?:\b(?:the|this|your|a) (?:provided|supplied|input) (?:[\w-]+ ){0,2}(?:texts?|segments?|passages?|input|fragments?|lines?|excerpt|source|transcription|snippet|string|Sanskrit)\b"
    r"|\b(?:the|this) (?:(?:source|Sanskrit|original) )?(?:text|segment|passage|fragment|excerpt) (?:you )?(?:have )?provided (?!(?:by|with|for|in|that|to)\b)"
    r"|\bplease (?:provide|share|paste|supply) (?:the|a|me|your)\b[^.]{0,60}\b(?:text|passages?|segments?|Sanskrit|verses?|translat\w+)"
    r"|\bonce you (?:have )?provided? |\byou have provided (?:a|the|only)\b|\bready to assist you|\bI apologi[sz]e for (?:the|any) (?:inconvenience|confusion)|\bas an AI\b"
    r"|\bI (?:will|can|cannot|can't|am unable to) (?:\w+ ){0,3}(?:translat\w+|accurate (?:and \w+ )?translation)"
    r"|\bI will (?:ensure that|provide an accurate|do my best to)|\bhow (?:may|can) I assist you|\bmissing from the (?:prompt|provided)|\bwithout any explanation or additional information"
    r"|\bprovide (?:only )?(?:the|your) translation\b|\bno translation (?:is )?(?:required|needed|possible)\b"
    r"|\baccording to your instructions|\b(?:this|the) translation (?:reflects|follows|assumes|is based|attempts) (?!of\b))"
)
TALK = re.compile(GIVEN, re.I)
REMARK = re.compile(r"\[\s*\**(?:Note|Translator['’]s note|Editor['’]s note)\b[^\[\]]*(?:\[[^\[\]]*\][^\[\]]*)*\]|\(\s*\**Note\b[^()]*(?:\([^()]*\)[^()]*)*\)|\*+\s*\(?Note\b.*$|\(?(?<!\w)Note:.*$", re.I | re.S)
SENTENCE = re.compile(r"(?<=[.!?])[\"”*)\]]*\s+|(?:\|{2,3}|//|[;:—])\s+(?=[A-Z(\[])|(?<=—)\s+(?=Please)")


def taken_out(text, places):
    """English without the words at these places: [[start, length]], counted
    with one space between words."""
    text = " ".join(text.split())
    for start, length in reversed(places):
        text = text[:start] + " " + text[start + length :]
    return " ".join(text.split())


def english(text):
    """English made by a model, without the codes of verses and what the model
    said of its task."""
    if TALK.search(text):
        text = REMARK.sub(lambda m: " " if TALK.search(m[0]) else m[0], text)
        if TALK.search(text):
            ends = [0, *(m.end() for m in SENTENCE.finditer(text)), len(text)]
            text = "".join(x for x in (text[a:b] for a, b in zip(ends, ends[1:])) if not TALK.search(x))
        text = re.sub(r"^(?:[\s=\"|]|\[?(?:End|Close|Conclusion) of (?:the )?\w+\.?\]?)*$", "", text)
    was = text
    text = codes(text)
    if text != was:
        text = re.sub(r"(?:\|{2,3}|//)\s*(?:\|{2,3}|//)", "//", text)
        text = re.sub(r"\s*\d+\s*=\s*$|\s*=\s*$|^\s*:\s*|\(\s*\)|\[\s*\]|_{3,}START\b:?", "", text)
        text = re.sub(r"\s*(?://|\|{2,3})\s*$", "", text)
    return re.sub(r"[ \t]{2,}", " ", text).strip()
