#!/usr/bin/env python3
import json
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

TOKENIZATION = "wlc-tok1"
FORMAT = "overlay-kjv-canonical"
SOURCE = (
    "Westminster Leningrad Codex (public domain) with the lemma tagging of the Open Scriptures Hebrew Bible, "
    "https://github.com/openscriptures/morphhb (CC BY 4.0); cantillation marks removed, each word read as its qere"
)

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "data" / "wlc.jsonl"
KJV = ROOT / "data" / "kjv.jsonl"

OSIS = "{http://www.bibletechnologies.net/2003/OSIS/namespace}"
MAP = "{http://www.APTBibleTools.com/namespace}"
FLAG_TITLE = 4
FLAG_PARA = 8
CANTILLATION = re.compile("[\u0591-\u05af\u05bd\u05c4\u05c5]")
PARAGRAPH = {"x-pe", "x-samekh"}
INSIDE_A_WORD = {"x-large", "x-small", "x-suspended"}
MAQQEF = "x-maqqef"
SOF_PASUQ = "x-sof-pasuq"
KETIV = "x-ketiv"

NOT_IN_THE_CODEX = {("Neh", 7, 68)}

SPLITS = {
    ("1Kgs", 18, 34): 10,
    ("1Kgs", 20, 3): 6,
    ("1Kgs", 22, 21): 8,
    ("Isa", 63, 19): 9,
    ("Ps", 13, 6): 6,
}


def kjv_addresses():
    order = []
    verses = set()
    with KJV.open(encoding="utf-8") as f:
        next(f)
        for line in f:
            o = json.loads(line)
            if o["b"] not in order:
                order.append(o["b"])
            verses.add((o["b"], o["c"], o["v"]))
    return order[:39], verses


def address(text):
    ref, _, half = text.partition("!")
    book, chapter, verse = ref.split(".")
    return (book, int(chapter), int(verse)), half


def verse_map(path):
    moves = {}
    for row in ET.parse(path).getroot().iter(MAP + "verse"):
        ours, half = address(row.get("wlc"))
        theirs, _ = address(row.get("kjv"))
        moves[(ours, half)] = theirs
    return moves


def clean(text):
    return CANTILLATION.sub("", text.replace("/", ""))


def codes(lemma):
    out = []
    for part in (lemma or "").split("/"):
        digits = re.match(r"\s*(\d+)", part)
        if digits:
            code = "H" + digits.group(1)
            if code not in out:
                out.append(code)
    return out


def word_text(w):
    text = w.text or ""
    for child in w:
        if child.tag == OSIS + "seg" and child.get("type") in INSIDE_A_WORD:
            text += child.text or ""
        text += child.tail or ""
    return clean(text)


def verse_tokens(verse):
    tokens = []
    para_after = False
    children = list(verse)
    for i, node in enumerate(children):
        if node.tag == OSIS + "w":
            if node.get("type") == KETIV:
                following = children[i + 1] if i + 1 < len(children) else None
                read = [] if following is None else list(following.iter(OSIS + "w"))
                if following is not None and following.tag == OSIS + "note" and read:
                    for w in read:
                        tokens.append(["", word_text(w), "", codes(w.get("lemma")), 0])
                    continue
            tokens.append(["", word_text(node), "", codes(node.get("lemma")), 0])
        elif node.tag == OSIS + "seg" and tokens:
            kind = node.get("type")
            if kind in (MAQQEF, SOF_PASUQ):
                tokens[-1][2] += node.text
            elif kind in PARAGRAPH:
                para_after = True
    return tokens, para_after


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: build-wlc.py <the wlc directory of openscriptures/morphhb>")
    source = Path(sys.argv[1])
    books, kjv = kjv_addresses()
    moves = verse_map(source / "VerseMap.xml")
    placed = {}
    order = []
    para = True
    for book in books:
        root = ET.parse(source / f"{book}.xml").getroot()
        for verse in root.iter(OSIS + "verse"):
            ours, _ = address(verse.get("osisID"))
            tokens, para_after = verse_tokens(verse)
            if not tokens:
                sys.exit(f"{ours} holds no words")
            if para:
                tokens[0][4] |= FLAG_PARA
            para = para_after
            cut = SPLITS.get(ours)
            parts = [("", tokens)] if cut is None else [("a", tokens[:cut]), ("b", tokens[cut:])]
            for half, words in parts:
                home = moves.get((ours, half), moves.get((ours, ""), ours))
                if home not in kjv:
                    sys.exit(f"{ours}{half} lands on {home}, which the King James does not hold")
                if home not in placed:
                    placed[home] = []
                    order.append(home)
                placed[home].append((ours, words))
    for home, parts in placed.items():
        if home[0] == "Ps" and len(parts) > 1 and parts[-1][0][2] > parts[0][0][2]:
            for _, words in parts[:-1]:
                for t in words:
                    t[4] |= FLAG_TITLE
    missing = sorted(v for v in kjv if v[0] in books and v not in placed and v not in NOT_IN_THE_CODEX)
    if missing:
        sys.exit(f"{len(missing)} King James verses have no Hebrew, the first {missing[:5]}")
    seen = [h for h in order]
    if seen != sorted(seen, key=lambda h: (books.index(h[0]), h[1], h[2])):
        sys.exit("the verses do not come out in the King James order")
    with OUT.open("w", encoding="utf-8", newline="\n") as f:
        header = {"format": FORMAT, "tokenization": TOKENIZATION, "source": SOURCE, "verses": len(order)}
        f.write(json.dumps(header, ensure_ascii=False, separators=(",", ":")) + "\n")
        for home in order:
            tokens = [t for _, words in placed[home] for t in words]
            line = {"b": home[0], "c": home[1], "t": tokens, "v": home[2]}
            f.write(json.dumps(line, ensure_ascii=False, separators=(",", ":")) + "\n")
    print(f"{OUT.relative_to(ROOT)}: {len(order)} verses, {sum(len(t) for p in placed.values() for _, t in p)} words")


if __name__ == "__main__":
    main()
