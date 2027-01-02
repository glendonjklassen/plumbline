#!/usr/bin/env python3
import json
import sys
import unicodedata
from difflib import SequenceMatcher
from pathlib import Path
from xml.etree import ElementTree

ROOT = Path(__file__).resolve().parents[2]
LUTHER = ROOT / "data" / "luther1912.jsonl"
STRONGS = ROOT / "data" / "strongs.json"
OT_BOOKS = 39
FLOOR = 0.97
SOURCE = (
    "Luther 1912 (The Unbound Bible, Biola University; public domain); "
    "Strong's tags: Zefania XML Luther 1912 mit Strongs (toledot.info; public domain)"
)
PUNCT = ".,;:!?()[]»«„“”\"'’…-"

def norm(word: str) -> str:
    w = unicodedata.normalize("NFC", word).strip(PUNCT).lower()
    w = w.replace("ß", "ss").replace("th", "t").replace("ey", "ei")
    return w.replace("'", "").replace("’", "")

def osis_order() -> list[str]:
    order: list[str] = []
    with (ROOT / "data" / "kjv.jsonl").open(encoding="utf-8") as f:
        next(f)
        for line in f:
            b = json.loads(line)["b"]
            if not order or order[-1] != b:
                if b not in order:
                    order.append(b)
    return order

def zefania_streams(xml: Path, order: list[str]):
    tree = ElementTree.parse(xml)
    books = {}
    for book in tree.getroot().iter("BIBLEBOOK"):
        n = int(book.get("bnumber"))
        prefix = "H" if n <= OT_BOOKS else "G"
        stream = []

        def words_of(text, codes):
            for w in (text or "").split():
                stream.append((w, codes))

        for chap in book.iter("CHAPTER"):
            for vers in chap.iter("VERS"):
                words_of(vers.text, None)
                for gr in vers:
                    codes = None
                    if gr.tag == "gr":
                        codes = [prefix + c.lstrip("0") for c in (gr.get("str") or "").split() if c.strip("0")]
                    words_of(gr.text, codes)
                    words_of(gr.tail, None)
        books[order[n - 1]] = stream
    return books

def align_book(our_words: list[str], zef):
    a = [norm(w) for w in our_words]
    b = [norm(w) for (w, _) in zef]
    sm = SequenceMatcher(None, a, b, autojunk=False)
    tagged = sum(1 for (_, c) in zef if c)
    transferred = 0
    out: dict[int, list[str]] = {}

    def take(i: int, codes) -> None:
        nonlocal transferred
        if codes:
            transferred += 1
            seen = out.setdefault(i, [])
            for c in codes:
                if c not in seen:
                    seen.append(c)

    for op, i1, i2, j1, j2 in sm.get_opcodes():
        if op == "equal":
            for i, j in zip(range(i1, i2), range(j1, j2)):
                take(i, zef[j][1])
        elif op == "replace":
            i, j = i1, j1
            while i < i2 and j < j2:
                x = a[i]
                if j + 1 < j2:
                    y2 = b[j] + b[j + 1]
                    y2c = b[j] + (b[j + 1][1:] if b[j + 1].startswith("e") else b[j + 1])
                    if x == y2 or x == y2c:
                        take(i, (zef[j][1] or []) + (zef[j + 1][1] or []))
                        i += 1
                        j += 2
                        continue
                if i + 1 < i2 and a[i] + a[i + 1] == b[j]:
                    take(i, zef[j][1])
                    i += 2
                    j += 1
                    continue
                y = b[j]
                if x and y and x[0] == y[0] and abs(len(x) - len(y)) <= 2 and (
                    x.startswith(y[:4]) or y.startswith(x[:4])
                ):
                    take(i, zef[j][1])
                i += 1
                j += 1
    return out, transferred, tagged

def kjv_codes() -> dict[tuple[str, int, int], set[str]]:
    codes: dict[tuple[str, int, int], set[str]] = {}
    with (ROOT / "data" / "kjv.jsonl").open(encoding="utf-8") as f:
        next(f)
        for line in f:
            r = json.loads(line)
            codes[(r["b"], r["c"], r["v"])] = {c for t in r["t"] for c in t[3]}
    return codes

def prune_foreign(rows, codes) -> int:
    dropped = 0
    for r in rows:
        allowed = codes.get((r["b"], r["c"], r["v"]), set())
        for t in r["t"]:
            if t[3]:
                keep = [c for c in t[3] if c in allowed]
                dropped += len(t[3]) - len(keep)
                t[3] = keep
    return dropped

def write_rows(header, rows) -> None:
    lines = [json.dumps(header, ensure_ascii=False, separators=(",", ":"))]
    for r in rows:
        lines.append(
            json.dumps({"b": r["b"], "c": r["c"], "v": r["v"], "t": r["t"]}, ensure_ascii=False, separators=(",", ":"))
        )
    LUTHER.write_text("\n".join(lines) + "\n", encoding="utf-8")

def prune_only() -> int:
    with LUTHER.open(encoding="utf-8") as f:
        header = json.loads(next(f))
        rows = [json.loads(l) for l in f if l.strip()]
    dropped = prune_foreign(rows, kjv_codes())
    write_rows(header, rows)
    print(f"dropped {dropped} tag(s) the KJV verse does not carry")
    return 0

def main(src: str) -> int:
    order = osis_order()
    zef = zefania_streams(Path(src), order)
    known = set(json.loads(STRONGS.read_text(encoding="utf-8")))

    with LUTHER.open(encoding="utf-8") as f:
        header = json.loads(next(f))
        rows = [json.loads(l) for l in f if l.strip()]

    sites: dict[str, list[tuple[int, int]]] = {}
    words: dict[str, list[str]] = {}
    for ri, r in enumerate(rows):
        sites.setdefault(r["b"], [])
        words.setdefault(r["b"], [])
        for ti, t in enumerate(r["t"]):
            if t[3]:
                print(f"{r['b']} {r['c']}:{r['v']} token {ti} already tagged — refusing to re-merge", file=sys.stderr)
                return 1
            sites[r["b"]].append((ri, ti))
            words[r["b"]].append(t[1])

    total_transferred = total_tagged = 0
    for book in order:
        out, transferred, tagged = align_book(words[book], zef[book])
        total_transferred += transferred
        total_tagged += tagged
        for i, codes in out.items():
            bad = [c for c in codes if c not in known]
            if bad:
                print(f"unknown Strong's code(s) {bad} in {book}", file=sys.stderr)
                return 1
            ri, ti = sites[book][i]
            rows[ri]["t"][ti][3] = codes

    rate = total_transferred / total_tagged
    if rate < FLOOR:
        print(f"transfer rate {rate:.1%} below floor {FLOOR:.0%} — the editions have diverged; not writing", file=sys.stderr)
        return 1

    dropped = prune_foreign(rows, kjv_codes())
    header["source"] = SOURCE
    write_rows(header, rows)
    print(
        f"tagged {total_transferred} of {total_tagged} source tags ({rate:.1%}) across {len(rows)} verses; "
        f"dropped {dropped} the KJV verse does not carry"
    )
    return 0

if __name__ == "__main__":
    if len(sys.argv) != 2:
        print("usage: python3 data-prep/luther/merge-strongs.py \"SF_2022-02-27_GER_LUTH1912_(LUTHER_1912_mit_Strongs).xml\"", file=sys.stderr)
        raise SystemExit(2)
    raise SystemExit(prune_only() if sys.argv[1] == "--prune" else main(sys.argv[1]))
