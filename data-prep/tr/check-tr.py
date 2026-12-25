#!/usr/bin/env python3
import json
import re
import sys
import unicodedata
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TR = ROOT / "data" / "tr1894.jsonl"
KJV = ROOT / "data" / "kjv.jsonl"
STRONGS = ROOT / "data" / "strongs.json"

TOKENIZATION = "tr1894-tok1"
MIN_TAGGED = 0.999

ROBINSON_BOOKS = {
    "MT": "Matt", "MR": "Mark", "LU": "Luke", "JOH": "John", "AC": "Acts", "RO": "Rom", "1CO": "1Cor",
    "2CO": "2Cor", "GA": "Gal", "EPH": "Eph", "PHP": "Phil", "COL": "Col", "1TH": "1Thess",
    "2TH": "2Thess", "1TI": "1Tim", "2TI": "2Tim", "TIT": "Titus", "PHM": "Phlm", "HEB": "Heb",
    "JAS": "Jas", "1PE": "1Pet", "2PE": "2Pet", "1JO": "1John", "2JO": "2John", "3JO": "3John",
    "JUDE": "Jude", "RE": "Rev",
}
ROBINSON_LETTERS = dict(zip("abgdezhyiklmnxoprstufcqwv", "αβγδεζηθικλμνξοπρστυφχψωσ"))
ELISION = "\u1fbf\u1fbd\u2019\u02bc'"
GREEK_WORD = re.compile(f"^[\u0370-\u03ff\u1f00-\u1fff{ELISION}]+$")
PUNCTUATION = set(",.·;—–()[] ")


def fold(word):
    plain = "".join(c for c in unicodedata.normalize("NFD", word) if not unicodedata.combining(c))
    plain = plain.lower().replace("ς", "σ").replace("ϛ", "σ")
    return "".join(c for c in plain if c not in ELISION and c not in "\u0374\u0384")


def loose(word):
    return word[:-1] if len(word) > 2 and word[-1] in "νσ" else word


def robinson(zip_path):
    out = {}
    with zipfile.ZipFile(zip_path) as z:
        for name in z.namelist():
            m = re.search(r"textonly/([A-Z0-9]+)\.SCV$", name)
            if not m or m.group(1) not in ROBINSON_BOOKS:
                continue
            book = ROBINSON_BOOKS[m.group(1)]
            text = z.read(name).decode("latin-1")
            for v in re.finditer(r"(\d+):(\d+)\s+(.*?)(?=\n\s+\d+:\d+\s|\Z)", text, re.S):
                body = re.sub(r"\[[^\]]*\]", " ", v.group(3))
                words = body.split()
                out[(book, int(v.group(1)), int(v.group(2)))] = [
                    "".join(ROBINSON_LETTERS.get(c, c) for c in w) for w in words
                ]
    return out


def main():
    failures = []
    kjv = set()
    order = []
    with KJV.open(encoding="utf-8") as f:
        next(f)
        for line in f:
            o = json.loads(line)
            if o["b"] not in order:
                order.append(o["b"])
            kjv.add((o["b"], o["c"], o["v"]))
    nt = set(order[39:])
    want = {k for k in kjv if k[0] in nt}
    known = set(json.loads(STRONGS.read_text(encoding="utf-8")))

    verses = {}
    with TR.open(encoding="utf-8") as f:
        header = json.loads(next(f))
        for line in f:
            o = json.loads(line)
            verses[(o["b"], o["c"], o["v"])] = o["t"]
    if header["tokenization"] != TOKENIZATION or header["verses"] != len(verses):
        failures.append("the header does not describe the file")
    if set(verses) != want:
        failures.append(f"the addresses are not the KJV's New Testament: {sorted(set(verses) ^ want)[:6]}")

    words = tagged = 0
    for key, tokens in verses.items():
        for pre, word, post, codes, flags in tokens:
            words += 1
            tagged += bool(codes)
            if not GREEK_WORD.match(word):
                failures.append(f"{key}: {word!r} is not a whole Greek word")
            if set(pre) - PUNCTUATION or set(post) - PUNCTUATION:
                failures.append(f"{key}: {pre!r} or {post!r} is not punctuation")
            if word != unicodedata.normalize("NFC", word):
                failures.append(f"{key}: {word!r} is not composed")
            for code in codes:
                if code not in known or not code.startswith("G"):
                    failures.append(f"{key}: {code} is not a Greek entry in strongs.json")
            if flags & ~8:
                failures.append(f"{key}: flags {flags}")
    if words and tagged / words < MIN_TAGGED:
        failures.append(f"only {tagged} of {words} words carry a Strong's number")

    if len(sys.argv) > 1:
        theirs = robinson(sys.argv[1])
        ordered = sorted(want, key=lambda k: (order.index(k[0]), k[1], k[2]))
        chapters = {}
        for key in ordered:
            ours, scrivener = chapters.setdefault(key[:2], ([], []))
            ours.extend(loose(fold(t[1])) for t in verses.get(key, []))
        for key, body in theirs.items():
            if key[:2] in chapters:
                chapters[key[:2]][1].append((key[2], [loose(fold(w)) for w in body]))
        differing = 0
        for chapter, (ours, scrivener) in chapters.items():
            stream = "".join(w for _, body in sorted(scrivener) for w in body)
            if "".join(ours) != stream:
                differing += 1
                failures.append(f"{chapter} is not Scrivener's letter for letter")
        print(f"compared {len(chapters)} chapters with Robinson's Scrivener 1894, {differing} differ")

    print(f"{len(verses)} verses, {words} words, {tagged} tagged")
    if failures:
        for f in failures[:40]:
            print("FAIL", f)
        sys.exit(1)
    print("ok")


if __name__ == "__main__":
    main()
