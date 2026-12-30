#!/usr/bin/env python3
import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
PAIRS = [
    {"source": HERE / "kjv-tr1894", "text": REPO / "data" / "tr1894.jsonl", "out": REPO / "data" / "tr1894-kjv1769.jsonl"},
    {"source": HERE / "kjv-wlc", "text": REPO / "data" / "wlc.jsonl", "out": REPO / "data" / "wlc-kjv1769.jsonl"},
]
BIBLE = REPO / "data" / "kjv.jsonl"
FORMAT = "plumbline-alignment-v1"


def read_text(path):
    lines = path.read_text(encoding="utf-8").splitlines()
    header = json.loads(lines[0])
    order = []
    sizes = {}
    for line in lines[1:]:
        v = json.loads(line)
        if v["b"] not in order:
            order.append(v["b"])
        sizes[(v["b"], v["c"], v["v"])] = len(v["t"])
    return header["tokenization"], order, sizes


def group_out(group):
    out = {"g": group["g"]}
    if group.get("e"):
        out["e"] = group["e"]
    if group.get("h") and len(group["e"]) > 1:
        out["h"] = group["h"]
    return out


def build(pair, bible_tok, order, bible_sizes):
    greek_tok, _, greek_sizes = read_text(pair["text"])
    out = pair["out"]
    verses = []
    for book in order:
        folder = pair["source"] / book
        if not folder.is_dir():
            continue
        for path in sorted(folder.glob("*.jsonl")):
            for line in path.read_text(encoding="utf-8").splitlines():
                if not line.strip():
                    continue
                row = json.loads(line)
                name, _, at = row["ref"].rpartition(" ")
                chapter, verse = (int(n) for n in at.split(":"))
                key = (name, chapter, verse)
                greek = sorted(g for group in row["groups"] for g in group["g"])
                english = [e for group in row["groups"] for e in group.get("e", [])]
                if greek != list(range(greek_sizes.get(key, -1))):
                    sys.exit(f"{row['ref']}: the original words are not each named once")
                if len(set(english)) != len(english) or any(e >= bible_sizes.get(key, 0) for e in english):
                    sys.exit(f"{row['ref']}: an English word is named twice or is not in the verse")
                verses.append({"b": name, "c": chapter, "v": verse, "groups": [group_out(g) for g in row["groups"]]})
    header = {"format": FORMAT, "original": greek_tok, "bible": bible_tok, "verses": len(verses)}
    lines = [json.dumps(row, ensure_ascii=False, separators=(",", ":")) for row in [header, *verses]]
    out.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"{out.relative_to(REPO)}: {len(verses)} verses")


def main():
    bible_tok, order, bible_sizes = read_text(BIBLE)
    for pair in PAIRS:
        build(pair, bible_tok, order, bible_sizes)


main()
