#!/usr/bin/env python3
import json
import re
import sys
import unicodedata
from collections import defaultdict
from pathlib import Path

TOKENIZATION = "ost1996-tok1"
FORMAT = "overlay-kjv-canonical"
SOURCE = "La Bible Ostervald, révision 1996 (via seven1m/open-bibles; domaine public)"

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "data" / "ost1996.jsonl"
NUMBERING = ROOT / "crates" / "core" / "src" / "versification" / "ostervald-numbering.tsv"

FLAG_DIVINE = 2
FLAG_TITLE = 4

DIVINE = {"Éternel", "ÉTERNEL", "Jéhovah"}

POST = '.,;:!?)]"…'
PRE = '(["'

ELISION = ("jusqu'", "lorsqu'", "puisqu'", "quoiqu'", "qu'", "l'", "d'", "j'", "n'", "s'", "t'", "c'", "m'")

VERSE = re.compile(r"<verse osisID='([A-Za-z0-9]+)\.(\d+)\.(\d+)'\s*>(.*?)</verse>", re.S)

SPLITS = {
    ("Luke", 10, 41): "tu te mets en peine et tu t'agites pour beaucoup de choses;",
    ("Acts", 19, 40): "n'ayant aucune raison pour justifier ce rassemblement.",
    ("2Cor", 13, 12): "Saluez vous les uns les autres par un saint baiser.",
}

MERGES = {
    ("1Sam", 20, 42): 2,
    ("1Kgs", 22, 43): 2,
    ("Mark", 9, 50): 2,
    ("Mark", 10, 52): 2,
    ("3John", 1, 14): 2,
    ("Rev", 13, 1): 2,
}

TWO_VERSE_TITLES = {30, 51, 52, 54, 60}

def kjv_shape(kjv: Path) -> tuple[list[str], dict]:
    order: list[str] = []
    shape: dict = defaultdict(dict)
    with kjv.open() as f:
        next(f)
        for line in f:
            r = json.loads(line)
            if r["b"] not in order:
                order.append(r["b"])
            shape[r["b"]][r["c"]] = max(r["v"], shape[r["b"]].get(r["c"], 0))
    return order, shape

def read_source(src: str) -> dict:
    raw = Path(src).read_text(encoding="utf-8")
    if unicodedata.normalize("NFC", raw) != raw:
        raise SystemExit("source is not NFC-normal; investigate before building")
    verses: dict = {}
    for m in VERSE.finditer(raw):
        key = (m.group(1), int(m.group(2)), int(m.group(3)))
        if key in verses:
            raise SystemExit(f"duplicate source verse {key}")
        verses[key] = " ".join(m.group(4).split())
    return verses

def tokenize(text: str, flags: int = 0) -> list:
    tokens: list = []
    pending = ""
    for raw in text.split():
        if not any(ch.isalpha() for ch in raw):
            pending += raw
            continue
        pre = pending
        pending = ""
        post = ""
        word = raw
        while word and word[0] in PRE:
            pre += word[0]
            word = word[1:]
        for el in ELISION:
            if len(word) > len(el) and word[: len(el)].lower() == el:
                pre += word[: len(el)]
                word = word[len(el) :]
                break
        while word and word[-1] in POST:
            post = word[-1] + post
            word = word[:-1]
        f = flags
        if word in DIVINE:
            f |= FLAG_DIVINE
        tokens.append([pre, word, post, [], f])
    if pending and tokens:
        tokens[-1][2] += pending
    return tokens

def main(src: str) -> int:
    order, shape = kjv_shape(ROOT / "data" / "kjv.jsonl")
    if len(order) != 66:
        print(f"expected 66 books in kjv.jsonl, found {len(order)}", file=sys.stderr)
        return 1
    verses = read_source(src)
    src_books = {b for b, _, _ in verses}
    if src_books != set(order):
        print(f"source books differ from the canon: {sorted(src_books ^ set(order))}", file=sys.stderr)
        return 1

    src_shape: dict = defaultdict(dict)
    for b, c, v in verses:
        src_shape[b][c] = max(v, src_shape[b].get(c, 0))

    out_lines = []
    numbering: list[tuple[str, int, int, str]] = []
    consumed = 0
    titles_folded = 0

    for book in order:
        queue = [(c, v) for c in sorted(src_shape[book]) for v in range(1, src_shape[book][c] + 1)]
        qi = 0
        carry: str | None = None

        def take() -> tuple[tuple[int, int], str]:
            nonlocal qi
            c, v = queue[qi]
            qi += 1
            return (c, v), verses[(book, c, v)]

        for chapter in sorted(shape[book]):
            for verse in range(1, shape[book][chapter] + 1):
                tokens: list = []
                printed: tuple[int, int]
                if carry is not None:
                    tokens = tokenize(carry)
                    printed = queue[qi - 1]
                    carry = None
                elif book == "Ps" and verse == 1 and src_shape[book][chapter] > shape[book][chapter]:
                    surplus = src_shape[book][chapter] - shape[book][chapter]
                    expected = 2 if chapter in TWO_VERSE_TITLES else 1
                    if surplus != expected:
                        raise SystemExit(f"Ps {chapter}: surplus {surplus}, expected {expected}")
                    for _ in range(surplus):
                        _, title_text = take()
                        tokens.extend(tokenize(title_text, FLAG_TITLE))
                        titles_folded += 1
                    printed, body = take()
                    tokens.extend(tokenize(body))
                elif (book, chapter, verse) in MERGES:
                    parts = []
                    for k in range(MERGES[(book, chapter, verse)]):
                        addr, text = take()
                        if k == 0:
                            printed = addr
                        parts.append(text)
                    tokens = tokenize(" ".join(parts))
                else:
                    printed, text = take()
                    if (book, *printed) in SPLITS:
                        head = SPLITS[(book, *printed)]
                        at = text.find(head)
                        if at < 0 or not text[at + len(head) :].strip():
                            raise SystemExit(f"split point not found in {book} {printed}: {head!r}")
                        carry = text[at + len(head) :].strip()
                        text = text[: at + len(head)]
                    tokens = tokenize(text)

                if printed != (chapter, verse):
                    numbering.append((book, chapter, verse, f"{printed[0]}:{printed[1]}"))
                out_lines.append(
                    json.dumps(
                        {"b": book, "c": chapter, "v": verse, "t": tokens},
                        ensure_ascii=False,
                        separators=(",", ":"),
                    )
                )
        if qi != len(queue) or carry is not None:
            print(f"{book}: consumed {qi} of {len(queue)} source verses (carry={carry is not None})", file=sys.stderr)
            return 1
        consumed += qi

    if len(out_lines) != 31102:
        print(f"expected 31,102 verses out, wrote {len(out_lines)}", file=sys.stderr)
        return 1
    if consumed != len(verses):
        print(f"consumed {consumed} of {len(verses)} source verses", file=sys.stderr)
        return 1
    if titles_folded != 67:
        print(f"expected 67 psalm title verses folded, folded {titles_folded}", file=sys.stderr)
        return 1

    header = json.dumps(
        {"format": FORMAT, "source": SOURCE, "tokenization": TOKENIZATION, "verses": len(out_lines)},
        ensure_ascii=False,
        separators=(",", ":"),
    )
    OUT.write_text(header + "\n" + "\n".join(out_lines) + "\n", encoding="utf-8")
    print(f"wrote {OUT.relative_to(ROOT)}: {len(out_lines)} verses")

    tsv = [
        "# The French verse number a printed Ostervald shows, by the KJV",
        "# address the text sits at here. Generated by",
        "# data-prep/ostervald/build-ostervald.py; read by NumberingSpec (Fr).",
        "# osis\tchapter\tverse\tprintedRef",
    ]
    tsv += [f"{b}\t{c}\t{v}\t{p}" for b, c, v, p in numbering]
    NUMBERING.write_text("\n".join(tsv) + "\n", encoding="utf-8")
    print(f"wrote {NUMBERING.relative_to(ROOT)}: {len(numbering)} disagreeing addresses")
    return 0

if __name__ == "__main__":
    if len(sys.argv) != 2:
        print("usage: python3 data-prep/ostervald/build-ostervald.py fra-ostervald.osis.xml", file=sys.stderr)
        raise SystemExit(2)
    raise SystemExit(main(sys.argv[1]))
