#!/usr/bin/env python3
import json
import re
import sys
import unicodedata
from pathlib import Path

TOKENIZATION = "luther1912-tok1"
FORMAT = "overlay-kjv-canonical"
SOURCE = "Luther 1912 (The Unbound Bible, Biola University; public domain)"

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "data" / "luther1912.jsonl"
NUMBERING = Path(__file__).resolve().parent / "german-numbering.tsv"

FLAG_DIVINE = 2
DIVINE = {"HERR", "HERRN", "HERRE", "HERRLICH"} - {"HERRLICH"}

GERMAN_NUM = re.compile(r"(?<![\w:])(\d+):(\d+)\s*")
EMPTY_BRACES = re.compile(r"\{\s*\}")
LEAD_DASH = re.compile(r"^-\s*")

POST = ".,;:!?)]»“”\"'…"
PRE = "([«„\"'"

def osis_order(kjv: Path) -> list[str]:
    order: list[str] = []
    with kjv.open() as f:
        next(f)
        for line in f:
            b = json.loads(line)["b"]
            if not order or order[-1] != b:
                if b not in order:
                    order.append(b)
    return order

def divine_name(word: str) -> bool:
    bare = word.strip("".join(set(POST) | set(PRE)))
    return bare in DIVINE

def tokenize(text: str) -> list:
    tokens = []
    for raw in text.split():
        pre = ""
        post = ""
        word = raw
        while word and word[0] in PRE:
            pre += word[0]
            word = word[1:]
        while word and word[-1] in POST:
            post = word[-1] + post
            word = word[:-1]
        if not word:
            if tokens:
                tokens[-1][2] += raw
            continue
        flags = FLAG_DIVINE if divine_name(word) else 0
        tokens.append([pre, word, post, [], flags])
    return tokens

def main(src: str) -> int:
    rows = json.loads(Path(src).read_text(encoding="utf-8"))["verses"]
    order = osis_order(ROOT / "data" / "kjv.jsonl")
    if len(order) != 66:
        print(f"expected 66 books in kjv.jsonl, found {len(order)}", file=sys.stderr)
        return 1

    numbering = []
    out_lines = []
    for r in rows:
        osis = order[r["book"] - 1]
        text = unicodedata.normalize("NFC", r["text"])
        text = EMPTY_BRACES.sub("", text)
        text = LEAD_DASH.sub("", text)
        for m in GERMAN_NUM.finditer(text):
            numbering.append(f'{osis}\t{r["chapter"]}\t{r["verse"]}\t{m.group(1)}:{m.group(2)}')
        text = GERMAN_NUM.sub("", text)
        text = re.sub(r"\s+", " ", text).strip()
        tokens = tokenize(text)
        out_lines.append(
            json.dumps({"b": osis, "c": r["chapter"], "v": r["verse"], "t": tokens}, ensure_ascii=False, separators=(",", ":"))
        )

    header = json.dumps(
        {"format": FORMAT, "source": SOURCE, "tokenization": TOKENIZATION, "verses": len(out_lines)},
        ensure_ascii=False,
        separators=(",", ":"),
    )
    OUT.write_text(header + "\n" + "\n".join(out_lines) + "\n", encoding="utf-8")
    NUMBERING.write_text(
        "# The German verse number the Unbound export left inline, by the KJV\n"
        "# address it was found at. Kept for a future 'show German numbering'\n"
        "# feature; nothing reads it today.\n"
        "# osis\tchapter\tverse\tgermanRef\n" + "\n".join(numbering) + "\n",
        encoding="utf-8",
    )
    print(f"wrote {OUT.relative_to(ROOT)}: {len(out_lines)} verses")
    print(f"wrote {NUMBERING.relative_to(ROOT)}: {len(numbering)} inline German numbers")
    return 0

if __name__ == "__main__":
    if len(sys.argv) != 2:
        print("usage: python3 data-prep/luther/build-luther.py luther_1912.json", file=sys.stderr)
        raise SystemExit(2)
    raise SystemExit(main(sys.argv[1]))
