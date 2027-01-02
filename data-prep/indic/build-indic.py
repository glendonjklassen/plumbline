#!/usr/bin/env python3
import json
import re
import sys
import unicodedata
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

FLAG_DIVINE = 2
FLAG_TITLE = 4
FLAG_PARA = 8

class Spec:

    def __init__(self, code: str, out: str, tokenization: str, label: str, divine: str, source: str):
        self.code = code
        self.out = ROOT / "data" / out
        self.tokenization = tokenization
        self.label = label
        self.divine = divine
        self.source = source

LANGS = {
    "pa": Spec(
        "pa",
        "pan-fbi.jsonl",
        "pan-fbi-tok1",
        "ਪਵਿੱਤਰ ਬਾਈਬਲ",
        "ਯਹੋਵਾਹ",
        "ਪਵਿੱਤਰ ਬਾਈਬਲ (Free Bibles India, Punjabi; CC BY-SA 4.0)",
    ),
    "hi": Spec(
        "hi",
        "hin-fbi.jsonl",
        "hin-fbi-tok1",
        "पवित्र बाइबल",
        "यहोवा",
        "पवित्र बाइबल (Free Bibles India, Hindi; CC BY-SA 4.0)",
    ),
}

MERGES = {
    ("3John", 1, 15): ("3John", 1, 14, "append"),
    ("Rev", 12, 18): ("Rev", 13, 1, "prepend"),
}

POST = ".,;:!?)]»\u201d\u2019\u0964\u0965\u2013\u2014"
PRE = "([«\u201c\u201e\u2018"

SPANS = re.compile(r"\\\+?f\s.*?\\\+?f\*|\\\+?bdit\b.*?\\\+?bdit\*", re.S)
MARKER = re.compile(r"\\\+?[a-z]+\d*\*?\s?")

ID = re.compile(r"\\id\s+(\S+)")
CHAPTER = re.compile(r"\\c\s+(\d+)")
VERSE = re.compile(r"\\v\s+(\d+)\s")
TITLE = re.compile(r"\\(?:d|qa)\s+(.*)", re.S)
PARA = re.compile(r"\\(p|m|pi\d?|nb|pc|pr)\b")
SKIP = re.compile(r"\\(id|ide|h|toc\d?|mt\d?|ms\d?|mr|s\d?|sr|r|sp|cl|cp|rem|is\d?|ip[a-z]*|io\d?|iot|ib|b)\b")

def osis_order(kjv: Path) -> list[str]:
    order: list[str] = []
    with kjv.open(encoding="utf-8") as f:
        next(f)
        for line in f:
            b = json.loads(line)["b"]
            if b not in order:
                order.append(b)
    return order

def has_letter(s: str) -> bool:
    return any(unicodedata.category(c).startswith("L") for c in s)

def tokenize(text: str, spec: Spec, lead_flags: int, title: bool) -> list:
    tokens: list = []
    first = True
    carry = ""
    for raw in text.split():
        pre = carry
        carry = ""
        post = ""
        word = raw
        while word and word[0] in PRE:
            pre += word[0]
            word = word[1:]
        while word and word[-1] in POST:
            post = word[-1] + post
            word = word[:-1]
        if not has_letter(word):
            carry = pre + word + post
            continue
        flags = 0
        if title:
            flags |= FLAG_TITLE
        if first:
            flags |= lead_flags
            first = False
        if word == spec.divine:
            flags |= FLAG_DIVINE
        tokens.append([pre, word, post, [], flags])
    if carry:
        if tokens:
            tokens[-1][2] += carry
        else:
            tokens.append(["", carry, "", [], lead_flags])
    return tokens

def parse_book(body: str) -> dict[tuple[int, int], tuple[str, bool, str]]:
    body = SPANS.sub(" ", body)
    out: dict[tuple[int, int], tuple[str, bool, str]] = {}
    chapter = 0
    verse = 0
    buf: list[str] = []
    para = False
    pending_para = False
    title = ""
    pending_title = ""

    def flush() -> None:
        if verse:
            out[(chapter, verse)] = (" ".join(buf).strip(), para, title)

    for line in body.splitlines():
        parts = VERSE.split(line)
        head = parts[0]
        if m := CHAPTER.search(head):
            flush()
            buf, verse, para, title = [], 0, False, ""
            chapter = int(m.group(1))
            pending_para = False
            pending_title = ""
        elif m := TITLE.match(head.strip()):
            pending_title = (pending_title + " " + MARKER.sub(" ", m.group(1))).strip()
        elif SKIP.match(head.strip()):
            pass
        elif PARA.match(head.strip()):
            rest = MARKER.sub(" ", head).strip()
            if verse:
                buf.append(rest if rest else "")
            elif rest:
                pending_title = (pending_title + " " + rest).strip()
            pending_para = True
        elif verse and (rest := MARKER.sub(" ", head).strip()):
            buf.append(rest)
        for i in range(1, len(parts), 2):
            flush()
            verse = int(parts[i])
            buf = [MARKER.sub(" ", parts[i + 1]).strip()]
            para = pending_para
            title = pending_title
            pending_para = False
            pending_title = ""
    flush()
    return out

def read_source(src: str) -> list[tuple[str, str]]:
    p = Path(src)
    if p.is_dir():
        names = sorted(str(f.relative_to(p)) for f in p.rglob("*") if f.suffix.lower() in (".usfm", ".sfm"))
        return [(n, (p / n).read_text(encoding="utf-8")) for n in names]
    with zipfile.ZipFile(src) as z:
        names = sorted(n for n in z.namelist() if n.lower().endswith((".usfm", ".sfm")))
        return [(n, z.read(n).decode("utf-8")) for n in names]

def main(code: str, src: str) -> int:
    spec = LANGS.get(code)
    if spec is None:
        print(f"unknown language {code!r}; expected one of {', '.join(LANGS)}", file=sys.stderr)
        return 2

    order = osis_order(ROOT / "data" / "kjv.jsonl")
    if len(order) != 66:
        print(f"expected 66 books in kjv.jsonl, found {len(order)}", file=sys.stderr)
        return 1

    books = read_source(src)
    if len(books) != 66:
        print(f"expected 66 USFM files in {src}, found {len(books)}", file=sys.stderr)
        return 1

    out_lines: list[str] = []
    counts = {"title": 0, "para": 0, "divine": 0, "merged": 0, "verses": 0}
    for i, (name, raw) in enumerate(books):
        osis = order[i]
        verses = parse_book(raw)
        prepend: dict[tuple[int, int], list] = {}
        append: dict[tuple[int, int], list] = {}
        rows: list[tuple[int, int, list]] = []
        for (c, v), (text, para, title) in sorted(verses.items()):
            title_tokens = tokenize(title, spec, 0, True) if title else []
            lead = 0 if title_tokens else (FLAG_PARA if para else 0)
            tokens = title_tokens + tokenize(text, spec, lead, False)
            if target := MERGES.get((osis, c, v)):
                _, tc, tv, how = target
                if tokens:
                    tokens[0][4] &= ~FLAG_PARA
                (prepend if how == "prepend" else append).setdefault((tc, tv), []).extend(tokens)
                counts["merged"] += 1
                continue
            rows.append((c, v, tokens))
        for c, v, tokens in rows:
            head = prepend.get((c, v), [])
            if head:
                if tokens and tokens[0][4] & FLAG_PARA:
                    tokens[0][4] &= ~FLAG_PARA
                    head[0][4] |= FLAG_PARA
            tokens = head + tokens + append.get((c, v), [])
            counts["title"] += sum(1 for t in tokens if t[4] & FLAG_TITLE)
            counts["para"] += 1 if tokens and tokens[0][4] & FLAG_PARA else 0
            counts["divine"] += sum(1 for t in tokens if t[4] & FLAG_DIVINE)
            counts["verses"] += 1
            out_lines.append(
                json.dumps({"b": osis, "c": c, "v": v, "t": tokens}, ensure_ascii=False, separators=(",", ":"))
            )
        _ = name

    header = json.dumps(
        {
            "format": "overlay-kjv-canonical",
            "source": spec.source,
            "tokenization": spec.tokenization,
            "verses": len(out_lines),
        },
        ensure_ascii=False,
        separators=(",", ":"),
    )
    spec.out.write_text(header + "\n" + "\n".join(out_lines) + "\n", encoding="utf-8")
    print(f"wrote {spec.out.relative_to(ROOT)}: {len(out_lines)} verses")
    print(
        f"  title tokens {counts['title']}, paragraph verses {counts['para']} "
        f"({100 * counts['para'] / counts['verses']:.0f}%), "
        f"divine-name tokens {counts['divine']}, split verses merged {counts['merged']}"
    )
    return 0

if __name__ == "__main__":
    if len(sys.argv) != 3:
        print("usage: python3 data-prep/indic/build-indic.py pa Punjabi_Bible-master\n       python3 data-prep/indic/build-indic.py hi Hindi_Bible-master", file=sys.stderr)
        raise SystemExit(2)
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
