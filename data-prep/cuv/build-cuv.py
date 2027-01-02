#!/usr/bin/env python3
import json
import re
import sys
import unicodedata
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
NUMBERING = ROOT / "crates" / "core" / "src" / "versification" / "cuv-numbering.tsv"

FLAG_DIVINE = 2

EDITIONS = {
    "t": {
        "out": "cuv1919t.jsonl",
        "tokenization": "cuv1919t-tok1",
        "source": "和合本 1919 (Chinese Union Version, traditional; via seven1m/open-bibles; public domain)",
        "divine": "耶和華",
        "compounds": ("以勒", "尼西", "沙龍"),
        "placeholder": "併於上節",
        "john753": "於是各人都回家去了；",
    },
    "s": {
        "out": "cuv1919s.jsonl",
        "tokenization": "cuv1919s-tok1",
        "source": "和合本 1919 (Chinese Union Version, simplified; via seven1m/open-bibles; public domain)",
        "divine": "耶和华",
        "compounds": ("以勒", "尼西", "沙龙"),
        "placeholder": "并于上节",
        "john753": "于是各人都回家去了；",
        "substitutions": {"\U0002B21F": "蔯", "\U0002B5EA": "餵"},
        "substitution_count": 12,
    },
}

PRE = "「『（〔［"
POST = "。，、；：！？」』）〕］…"

BOOK = re.compile(r'<book id="([A-Z0-9]{3})">(.*?)</book>', re.S)
MILESTONE = re.compile(r'<c id="(\d+)"\s*/>|<v id="(\d+)"[^/]*/>|<ve\s*/>')
TAG = re.compile(r"<[^>]*>")

MERGES = {("3John", 1, 14): 2}
CONSTRUCTED = [("Deut", 13, 18), ("Ps", 116, 19)]
PRINTED_OVERRIDE = {("John", 7, 53): (8, 1)}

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

def tokenize(text: str, divine: str, compounds: tuple) -> list:
    tokens: list = []
    pending_pre = ""
    for ch in text:
        if ch.isspace():
            continue
        if ch in PRE:
            pending_pre += ch
            continue
        if ch in POST:
            if tokens:
                tokens[-1][2] += ch
            else:
                pending_pre += ch
            continue
        tokens.append([pending_pre, ch, "", [], 0])
        pending_pre = ""
    if pending_pre and tokens:
        tokens[-1][2] += pending_pre
    n = len(tokens)
    for i in range(n - 2):
        if "".join(t[1] for t in tokens[i : i + 3]) == divine:
            if tokens[i][2] or tokens[i + 1][2]:
                continue
            tail = "".join(t[1] for t in tokens[i + 3 : i + 5])
            if any(tail.startswith(c) for c in compounds):
                continue
            for t in tokens[i : i + 3]:
                t[4] |= FLAG_DIVINE
    return tokens

def main(edition: str, src: str) -> int:
    ed = EDITIONS[edition]
    xml = Path(src).read_text(encoding="utf-8")
    if unicodedata.normalize("NFC", xml) != xml:
        print("source is not NFC-normal; investigate before building", file=sys.stderr)
        return 1
    if "substitutions" in ed:
        found = sum(xml.count(k) for k in ed["substitutions"])
        if found != ed["substitution_count"]:
            print(f"expected {ed['substitution_count']} substitutable characters, found {found}", file=sys.stderr)
            return 1
        for k, v in ed["substitutions"].items():
            xml = xml.replace(k, v)
    order, shape = kjv_shape(ROOT / "data" / "kjv.jsonl")
    if len(order) != 66:
        print(f"expected 66 books in kjv.jsonl, found {len(order)}", file=sys.stderr)
        return 1

    books = list(BOOK.finditer(xml))
    if len(books) != 66:
        print(f"expected 66 books in the source, found {len(books)}", file=sys.stderr)
        return 1

    verses: dict = {}
    for i, bm in enumerate(books):
        osis = order[i]
        chapter = 0
        verse = 0
        starts_at = None
        for m in MILESTONE.finditer(bm.group(2)):
            if starts_at is not None:
                text = TAG.sub("", bm.group(2)[starts_at : m.start()])
                verses[(osis, chapter, verse)] = "".join(text.split())
                starts_at = None
            if m.group(1):
                chapter = int(m.group(1))
            elif m.group(2):
                verse = int(m.group(2))
                starts_at = m.end()

    j81 = verses[("John", 8, 1)]
    head = ed["john753"]
    if not j81.startswith(head) or ("John", 7, 53) in verses:
        print(f"John 8:1 does not open with the 7:53 text: {j81[:30]!r}", file=sys.stderr)
        return 1
    verses[("John", 7, 53)] = head
    verses[("John", 8, 1)] = j81[len(head) :]

    src_shape: dict = defaultdict(dict)
    for b, c, v in verses:
        src_shape[b][c] = max(v, src_shape[b].get(c, 0))

    out_lines = []
    numbering: list[tuple[str, int, int, str]] = []
    consumed = 0
    constructed = 0

    for book in order:
        queue = [(c, v) for c in sorted(src_shape[book]) for v in range(1, src_shape[book][c] + 1)]
        qi = 0

        def take() -> tuple[tuple[int, int], str]:
            nonlocal qi
            c, v = queue[qi]
            qi += 1
            return (c, v), verses[(book, c, v)]

        for chapter in sorted(shape[book]):
            for verse in range(1, shape[book][chapter] + 1):
                if (book, chapter, verse) in MERGES:
                    parts = []
                    for k in range(MERGES[(book, chapter, verse)]):
                        addr, text = take()
                        if k == 0:
                            printed = addr
                        parts.append(text)
                    text = "".join(parts)
                elif (book, chapter, verse) in CONSTRUCTED:
                    printed, text = (chapter, verse - 1), ed["placeholder"]
                    constructed += 1
                else:
                    printed, text = take()
                printed = PRINTED_OVERRIDE.get((book, chapter, verse), printed)
                if printed != (chapter, verse):
                    numbering.append((book, chapter, verse, f"{printed[0]}:{printed[1]}"))
                tokens = tokenize(text, ed["divine"], ed["compounds"])
                out_lines.append(
                    json.dumps(
                        {"b": book, "c": chapter, "v": verse, "t": tokens},
                        ensure_ascii=False,
                        separators=(",", ":"),
                    )
                )
        if qi != len(queue):
            print(f"{book}: consumed {qi} of {len(queue)} source verses", file=sys.stderr)
            return 1
        consumed += qi

    if len(out_lines) != 31102:
        print(f"expected 31,102 verses out, wrote {len(out_lines)}", file=sys.stderr)
        return 1
    if consumed != len(verses) or constructed != len(CONSTRUCTED):
        print(f"consumed {consumed}/{len(verses)}, constructed {constructed}", file=sys.stderr)
        return 1

    out = ROOT / "data" / ed["out"]
    header = json.dumps(
        {"format": "overlay-kjv-canonical", "source": ed["source"], "tokenization": ed["tokenization"], "verses": len(out_lines)},
        ensure_ascii=False,
        separators=(",", ":"),
    )
    out.write_text(header + "\n" + "\n".join(out_lines) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(ROOT)}: {len(out_lines)} verses")

    tsv = [
        "# The verse number a printed 和合本 shows, by the KJV address the",
        "# text sits at here. Generated by data-prep/cuv/build-cuv.py; read",
        "# by NumberingSpec (Zht and Zhs — one tradition, one table).",
        "# osis\tchapter\tverse\tprintedRef",
    ]
    tsv += [f"{b}\t{c}\t{v}\t{p}" for b, c, v, p in numbering]
    NUMBERING.write_text("\n".join(tsv) + "\n", encoding="utf-8")
    print(f"wrote {NUMBERING.relative_to(ROOT)}: {len(numbering)} disagreeing addresses")
    return 0

if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[1] not in EDITIONS:
        print("usage: python3 data-prep/cuv/build-cuv.py t chi-cuv.usfx.xml\n       python3 data-prep/cuv/build-cuv.py s chi-cuv-simp.usfx.xml", file=sys.stderr)
        raise SystemExit(2)
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
