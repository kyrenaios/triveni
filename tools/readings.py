"""The Buddhacarita of GRETIL (P. Schreiner, 1990) has two editions in one: that
of Johnston, and in between what is different in Cowell's, after a "C". Its own
header explains the signs:

    (vaṃśaḥ Ckālaḥ )    Johnston has vaṃśaḥ, Cowell kālaḥ
    X(C ... C)          only Cowell has this
    ((C ... C))         only Johnston has this
    [...]               a remark of the typist

A variant may also end with its quarter of the verse, at one of $ & %.

Here Johnston's text is made whole again. A word that reads otherwise in Cowell
gets VARIES before it, and one that only Cowell has ADDED; LINE stands where a
line of the verse ends. What Cowell reads is kept beside it.
"""

import difflib
import re

# The texts, and the name of the other edition in each
TEXTS = {"SA_GK19_asvbc_1u": "Cowell"}
ADDED, VARIES, LINE = "\ue000", "\ue001", "\ue002"
# While at work: the end of a segment, and of a variant and the passage that has one
CUT, OPEN, CLOSE = "\ue010", "\ue011", "\ue012"

VARIANT = re.compile(
    r"(?<![X(])\((?P<base>[^()/C\ue011\ue012]*)C\(?(?:(?P<other>[^()/\ue010-\ue012]*)(?P<end>\))|(?P<open>[^()$&%/\ue010-\ue012]*)(?=[$&%/\ue010]))"
)
OMITTED = re.compile(r"\(\(C\s*([^()C]*?)(\s*)(?:C\)(?: ?\))?|(?=&))")
LETTER = re.compile(r"[^\W\d_]")


def clean(segments):
    """The segments with the text of Johnston and the additions of Cowell. Each
    gets "readings", pairs of what Johnston and Cowell have."""
    start = next(i for i, s in enumerate(segments) if "{\\text}" in s["original"]) + 1
    text = CUT.join(s["original"] for s in segments[start:])
    text = re.sub(r"X?\[(?!\[)[^\[\]]*\](?!\])", lambda m: " " + CUT * m[0].count(CUT), text)
    text = re.sub(r"\[\[|\s*--\s*\d+\s*--\s*\]\]", lambda m: "" if m[0] == "[[" else " //", text)
    # Whole lines of Cowell's
    added = lambda m: OPEN + "+" + re.sub(r"(^|\ue010)X", r"\1", m[1]).strip() + CLOSE
    text = re.sub(r"X\(C(.*?)\s*C\)", added, text, flags=re.S)
    text = re.sub(r"(^|\ue010)X(?=\w)", r"\1", text)
    readings = []
    word = lambda t: " ".join(re.sub(r"[$&%\ue010]", " ", t).replace(".", "").split())

    def omitted(m):
        readings.append([word(m[1]), ""])
        # A line or more is only told of, not marked
        line = len(m[1].split()) > 3 or re.search(r"(^|\ue010)[ $%]*$", text[: m.start()])
        return f"{OPEN}{-len(readings) if line else len(readings) - 1}|{m[1]}{CLOSE}{m[2] and ' '}"

    text = OMITTED.sub(omitted, text)

    def resolve(m):
        base, other = m["base"], m["other"] if m["end"] else m["open"]
        other = other.strip()
        # Cowell adds something in the middle of a line: (CśrīC)
        if not base and other.endswith("C"):
            other = other[:-1]
        readings.append([word(base), word(other)])
        whole = f"{OPEN}{len(readings) - 1}|{base.rstrip()}{CLOSE}"
        # A blank before the bracket ends the word; else it goes on after it
        return whole + (" " if base != base.rstrip() or not m["end"] else "")

    while VARIANT.search(text):
        text = VARIANT.sub(resolve, text)
    # A word that goes on in the next segment is all in this one
    text = re.sub(r"(?<=\ue012)\ue010([^\s\ue010]+)", r"\1" + CUT, text)
    # Of a part of a word, the whole of it in both
    for m in re.finditer(r"([^\s\ue010-\ue012]*)\ue011(\d+)\|([^\ue012]*)\ue012([^\s\ue010-\ue012]*)", text):
        mine = readings[int(m[2])]
        if any(LETTER.search(m[i]) for i in (1, 4)):
            readings[int(m[2])] = [m[1] + mine[0] + m[4], m[1] + mine[1] + m[4]]
    # The end of a half verse, where a bar without a number does not end it all
    text = re.sub(r"//(?=\s*(\ue010|$))(?<!\d //)", "/ &", text)
    text = re.sub(r"(// \d+\.\d+ //)\s*&", r"\1", text)
    text = re.sub(r"(sargaḥ|sargaḥ\s*) / &", r"\1 //", text)
    text = re.sub(r"\s*&\s*", f" {LINE} ", re.sub(r"[$%]", " ", text))

    out, state = [], ""
    for segment, part in zip(segments[start:], text.split(CUT), strict=True):
        words, mine = [], []
        for word in part.split():
            inside = bool(state)
            seen = [state] if state else []
            for mark in re.findall(r"\ue011(\+|-?\d+\|)|(\ue012)", word):
                state = "" if mark[1] else mark[0]
                seen += [state] if state else []
            word = re.sub(r"\ue011(?:\+|-?\d+\|)|\ue012", "", word)
            of = [int(s[:-1]) for s in seen if s != "+"]
            mine += [n if n >= 0 else -n - 1 for n in of]
            if word:
                sign = ADDED if "+" in seen else VARIES if any(n >= 0 for n in of) else ""
                words.append(sign + word if LETTER.search(word) else word)
        numbers = list(dict.fromkeys(mine))
        out.append({**segment, "original": " ".join(words), "readings": [readings[n] for n in numbers], "full_analysis": without_variants(segment)})
    return out


def without_variants(segment):
    """The analysis of a segment without the words that are Cowell's."""
    text = segment["original"]
    theirs = [False] * len(text)
    for m in VARIANT.finditer(text):
        for i in range(m.end("base"), m.end()):
            theirs[i] = True
    for m in re.finditer(r"X?\[(?!\[)[^\[\]]*\](?!\])", text):
        for i in range(*m.span()):
            theirs[i] = True

    def bare(w):
        form, lemma = w["unsandhied"].strip("()[]"), w["lemma"]
        # The sign got into the word
        if form.startswith("c") and "(C" + form[1:].rstrip("-") in text:
            form, lemma = form[1:], lemma.removeprefix("c")
        return {**w, "unsandhied": form, "lemma": lemma}

    if not any(theirs):
        return [bare(w) for w in segment["full_analysis"]]
    at = [i for i, c in enumerate(text) if LETTER.match(c)]
    words = segment["full_analysis"]
    letters = [(c, n) for n, w in enumerate(words) for c in w["unsandhied"].lower() if LETTER.match(c)]
    votes = [[0, 0] for _ in words]
    match = difflib.SequenceMatcher(None, [text[i].lower() for i in at], [c for c, _ in letters], autojunk=False)
    for a, b, size in match.get_matching_blocks():
        for k in range(size):
            votes[letters[b + k][1]][theirs[at[a + k]]] += 1
    return [bare(w) for w, (ours, other) in zip(words, votes) if ours >= other]


def brief(pairs):
    """The readings of a row, with lines that are lacking one after another as
    one."""
    out = []
    for mine, other in pairs:
        if out and not other and not out[-1][1]:
            out[-1][0] = " ".join([*out[-1][0].split()[:2], "…", mine.split()[-1]])
        else:
            out.append([mine, other])
    return out


def lines(rows):
    """The lines of the verses, as they are in print."""
    for row in rows:
        row["lines"] = [l for l in (" ".join(p.split()) for p in " ".join(row["lines"]).split(LINE)) if l]
