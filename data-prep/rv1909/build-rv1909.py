#!/usr/bin/env python3
import json
import re
import sys
import unicodedata
from pathlib import Path

TOKENIZATION = "rv1909-tok1"
FORMAT = "overlay-kjv-canonical"
SOURCE = "Reina-Valera 1909 (eBible.org USFX via seven1m/open-bibles; public domain)"

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "data" / "rv1909.jsonl"
STRONGS = ROOT / "data" / "strongs.json"

FLAG_ADDED = 1
FLAG_DIVINE = 2

DIVINE = {"Jehová", "JEHOVÁ"}

FUNCTION = {
    "el", "la", "los", "las", "lo", "un", "una", "unos", "unas",
    "de", "del", "a", "á", "al", "en", "y", "e", "o", "u", "que",
    "se", "su", "sus", "mi", "tu", "no", "ni", "por", "con",
}

POST = ".,;:!?)]»“”\"'…"
PRE = "([«„\"'¿¡"

BOOK = re.compile(r'<book id="([A-Z0-9]{3})">(.*?)</book>', re.S)
MILESTONE = re.compile(r'<c id="(\d+)"\s*/>|<v id="(\d+)"\s*/>|<ve\s*/>')
PIECE = re.compile(r'<w s="([^"]*)"\s*>(.*?)</w>|<add>(.*?)</add>|<[^>]*>|([^<]+)', re.S)
CODE = re.compile(r"([HG])0*(\d+)$")

def osis_order(kjv: Path) -> list[str]:
    order: list[str] = []
    with kjv.open() as f:
        next(f)
        for line in f:
            b = json.loads(line)["b"]
            if b not in order:
                order.append(b)
    return order

def codes_of(attr: str, known: set[str], dropped: dict[str, int]) -> tuple[str, ...]:
    out = []
    for raw in attr.split():
        m = CODE.fullmatch(raw)
        if not m:
            dropped[raw] = dropped.get(raw, 0) + 1
            continue
        code = f"{m.group(1)}{int(m.group(2))}"
        if code not in known:
            dropped[code] = dropped.get(code, 0) + 1
            continue
        out.append(code)
    return tuple(out)

def attributed(chunk: str, known: set[str], dropped: dict[str, int]) -> list[tuple[str, tuple, int]]:
    out: list[tuple[str, tuple, int]] = []

    def emit(text: str, codes: tuple, flags: int) -> None:
        for ch in text:
            if ch.isspace():
                if out and out[-1][0] == " ":
                    continue
                out.append((" ", (), 0))
            else:
                out.append((ch, codes, flags))

    def emit_span(text: str, codes: tuple, flags: int) -> None:
        words = text.split()
        head = None
        for w in reversed(words):
            if w.strip("".join(set(POST) | set(PRE))).lower() not in FUNCTION:
                head = w
                break
        if head is None and words:
            head = words[-1]
        rest = text
        for w in words:
            at = rest.index(w)
            emit(rest[:at], (), flags)
            emit(w, codes if w is head else (), flags)
            rest = rest[at + len(w) :]
        emit(rest, (), flags)

    def walk(xml: str, flags: int) -> None:
        for m in PIECE.finditer(xml):
            tagged, word, added, plain = m.group(1), m.group(2), m.group(3), m.group(4)
            if word is not None:
                emit_span(word, codes_of(tagged, known, dropped), flags)
            elif added is not None:
                walk(added, flags | FLAG_ADDED)
            elif plain is not None:
                emit(plain, (), flags)

    walk(chunk, 0)
    return out

def divine(word: str) -> bool:
    return word in DIVINE

def tokenize(chars: list[tuple[str, tuple, int]]) -> list:
    tokens: list = []
    text = "".join(c[0] for c in chars).strip()
    if not text:
        return tokens
    at = 0
    while at < len(chars) and chars[at][0] == " ":
        at += 1
    for raw in text.split(" "):
        span = chars[at : at + len(raw)]
        at += len(raw) + 1
        pre = ""
        post = ""
        word = raw
        first = 0
        while word and word[0] in PRE:
            pre += word[0]
            word = word[1:]
            first += 1
        while word and word[-1] in POST:
            post = word[-1] + post
            word = word[:-1]
        if not word:
            if tokens:
                tokens[-1][2] += raw
            continue
        body = span[first : first + len(word)]
        codes = next((c for _, c, _ in body if c), ())
        flags = FLAG_ADDED if any(f & FLAG_ADDED for _, _, f in body) else 0
        if divine(word):
            flags |= FLAG_DIVINE
        tokens.append([pre, word, post, list(codes), flags])
    return tokens

def main(src: str) -> int:
    xml = unicodedata.normalize("NFC", Path(src).read_text(encoding="utf-8"))
    order = osis_order(ROOT / "data" / "kjv.jsonl")
    if len(order) != 66:
        print(f"expected 66 books in kjv.jsonl, found {len(order)}", file=sys.stderr)
        return 1
    known = set(json.loads(STRONGS.read_text(encoding="utf-8")))
    dropped: dict[str, int] = {}

    out_lines = []
    books = list(BOOK.finditer(xml))
    if len(books) != 66:
        print(f"expected 66 books in the source, found {len(books)}", file=sys.stderr)
        return 1

    for i, bm in enumerate(books):
        osis = order[i]
        body = bm.group(2)
        chapter = 0
        verse = 0
        starts_at = None
        marks = list(MILESTONE.finditer(body))
        for j, m in enumerate(marks):
            if starts_at is not None:
                chunk = body[starts_at : m.start()]
                tokens = tokenize(attributed(chunk, known, dropped))
                out_lines.append(
                    json.dumps(
                        {"b": osis, "c": chapter, "v": verse, "t": tokens},
                        ensure_ascii=False,
                        separators=(",", ":"),
                    )
                )
                starts_at = None
            if m.group(1):
                chapter = int(m.group(1))
            elif m.group(2):
                verse = int(m.group(2))
                starts_at = m.end()
        if starts_at is not None:
            chunk = body[starts_at:]
            tokens = tokenize(attributed(chunk, known, dropped))
            out_lines.append(
                json.dumps(
                    {"b": osis, "c": chapter, "v": verse, "t": tokens},
                    ensure_ascii=False,
                    separators=(",", ":"),
                )
            )
        _ = j

    header = json.dumps(
        {"format": FORMAT, "source": SOURCE, "tokenization": TOKENIZATION, "verses": len(out_lines)},
        ensure_ascii=False,
        separators=(",", ":"),
    )
    OUT.write_text(header + "\n" + "\n".join(out_lines) + "\n", encoding="utf-8")
    print(f"wrote {OUT.relative_to(ROOT)}: {len(out_lines)} verses")
    if dropped:
        total = sum(dropped.values())
        worst = sorted(dropped.items(), key=lambda kv: -kv[1])[:5]
        print(f"dropped {total} tag(s) in {len(dropped)} code(s) no dictionary has: {worst}")
    return 0

if __name__ == "__main__":
    if len(sys.argv) != 2:
        print("usage: python3 data-prep/rv1909/build-rv1909.py spa-rv1909.usfx.xml", file=sys.stderr)
        raise SystemExit(2)
    raise SystemExit(main(sys.argv[1]))
