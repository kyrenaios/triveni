"""The Chinese segments of MITRA-parallel, with their closing marks put right.

They are cut after 。 ？ ！ and the like, also where a quotation ends there, so
that its 」 stands at the start of the next segment. A segment's number is
where it ends in the Taishō: page, column, line, and the character in it; the
parts of a long one have the same, and a number of their own.
"""

import re

CLOSING = re.compile(r"^[\s」』）〉》】〕，、。；：？！]+")
PLACE = re.compile(r"(\d+)([a-z])(\d+)_(\d+)(?:_(\d+))?$")
LINES = 29  # In a column


def where(number):
    """The text and scroll, the line counted from the start, the character, the part."""
    text, _, place = number.partition(":")
    m = PLACE.match(place)
    return (text, (int(m[1]) * 3 + ord(m[2]) - 97) * LINES + int(m[3]), int(m[4]), int(m[5] or -1)) if m else None


def follows(before, after, text):
    """Whether the segment `text` that ends at `after` starts where the one
    that ends at `before` does. Lines have some 17 to 22 characters."""
    if before[0] != after[0] or before >= after:
        return False
    if before[1:3] == after[1:3]:
        return before[3] + 1 == after[3] > 0
    lines, length = after[1] - before[1], len(re.sub(r"\s", "", text))
    if lines == 0:
        return abs(before[2] + length - after[2]) <= 1
    return 16 * lines - 3 <= length + before[2] - after[2] <= 23 * lines + 3


def mended(segments):
    """{number: text}, each closing mark at the end of what it closes. Where
    that is not among the segments, the mark is left out."""
    order = sorted((w, n) for n in segments if (w := where(n)))
    out = {n: CLOSING.sub("", t).strip() for n, t in segments.items()}
    counts = {"moved": 0, "left out": 0}
    before, last = (), ""
    for after, number in order:
        goes_on = last and follows(before, after, segments[number])
        # One that is nothing but marks has them go to the one before it
        target = (target if goes_on and not out[last].strip() else last) if last else ""
        before, last = after, number
        m = CLOSING.match(segments[number])
        marks = re.sub(r"\s", "", m[0]) if m else ""
        if not marks:
            continue
        if goes_on and out[target]:
            out[target] += marks
            counts["moved"] += 1
        else:
            counts["left out"] += 1
    return out, counts
