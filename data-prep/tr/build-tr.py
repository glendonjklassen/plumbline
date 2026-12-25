#!/usr/bin/env python3
import difflib
import json
import re
import struct
import sys
import unicodedata
import zipfile
import zlib
from collections import Counter
from pathlib import Path

TOKENIZATION = "tr1894-tok1"
FORMAT = "overlay-kjv-canonical"
SOURCE = (
    "Scrivener 1894 Textus Receptus (eBible.org grctr USFM with its Scrivener readings; public domain); "
    "Strong's tags and verse division: CrossWire TR 3.2, Maurice A. Robinson's parsed text (public domain)"
)

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "data" / "tr1894.jsonl"
KJV = ROOT / "data" / "kjv.jsonl"
STRONGS = ROOT / "data" / "strongs.json"

FLAG_PARA = 8

USFM_BOOKS = {
    "MAT": "Matt", "MRK": "Mark", "LUK": "Luke", "JHN": "John", "ACT": "Acts", "ROM": "Rom",
    "1CO": "1Cor", "2CO": "2Cor", "GAL": "Gal", "EPH": "Eph", "PHP": "Phil", "COL": "Col",
    "1TH": "1Thess", "2TH": "2Thess", "1TI": "1Tim", "2TI": "2Tim", "TIT": "Titus", "PHM": "Phlm",
    "HEB": "Heb", "JAS": "Jas", "1PE": "1Pet", "2PE": "2Pet", "1JN": "1John", "2JN": "2John",
    "3JN": "3John", "JUD": "Jude", "REV": "Rev",
}

ELISION = "\u1fbf\u1fbd\u2019\u02bc'"
GREEK = "\u0370-\u03ff\u1f00-\u1fff"
WORD = re.compile(f"[{GREEK}{ELISION}]+")
LETTER = re.compile(f"[{GREEK}]")
NOTE = re.compile(r"\\f \+ \\fr [^\\]*\\ft ([^\\]*)\\f\*")
NEW_PARAGRAPH = {"p", "m", "nb", "pi", "mi"}
LINE_BREAK = {"q1", "q2", "b"}
NOT_TEXT = {"id", "h", "toc1", "toc2", "toc3", "mt1", "mt2", "ip", "im", "is2", "ib", "d", "s1", "tr"}
SCRIVENER = "SCR"
OMITTED = "—"

CORRECTIONS = {
    ("Matt 15", 25, "προσεκύνηει"): "προσεκύνει",
    ("Matt 16", 28, "ἑστῶτες"): "ἑστηκότων",
    ("Mark 9", 42, "τούτον"): "τούτων",
    ("Luke 8", 43, "ἰατροῖς"): "ἰατροὺς",
    ("Rev 9", 7, "χρυσοῖ"): "χρυσῷ",
}

FORMS = {
    "G1473": ["G1691", "G1698", "G1700", "G3165", "G3427", "G3450", "G2248", "G2249", "G2254", "G2257"],
    "G4771": ["G4571", "G4671", "G4675", "G5209", "G5210", "G5213", "G5216"],
    "G1510": [
        "G1488", "G1498", "G1511", "G1526", "G2070", "G2071", "G2075", "G2076", "G2077", "G2252",
        "G2258", "G2277", "G2468", "G5600", "G5607",
    ],
    "G3778": ["G5023", "G5025", "G5026", "G5124", "G5125", "G5126", "G5127", "G5128", "G5129", "G5130"],
}

NOT_IN_SCRIVENER = {("Acts 24", "παραστῆσαί", "με"): "παραστῆσαι", ("Rev 22", "καὶ", "τὸ"): "καὶ"}


def kjv_addresses():
    order = []
    last = {}
    with KJV.open(encoding="utf-8") as f:
        next(f)
        for line in f:
            o = json.loads(line)
            if o["b"] not in order:
                order.append(o["b"])
            key = (o["b"], o["c"])
            last[key] = max(last.get(key, 0), o["v"])
    nt = order[39:]
    return nt, {k: v for k, v in last.items() if k[0] in nt}


def fold(word):
    plain = "".join(c for c in unicodedata.normalize("NFD", word) if not unicodedata.combining(c))
    plain = plain.lower().replace("ς", "σ").replace("ϛ", "σ")
    return "".join(c for c in plain if c not in ELISION and c != "\u0374" and c != "\u0384")


def loose(word):
    w = fold(word)
    return w[:-1] if len(w) > 2 and w[-1] in "νσ" else w


def form_entries(strongs):
    names = {}
    for base, forms in FORMS.items():
        for code in forms:
            lemma = fold(strongs[code]["lemma"])
            names.setdefault(lemma, []).append((code, base))
            if lemma[-1] in "ιε":
                names.setdefault(lemma + "ν", []).append((code, base))
    return names


def with_form(word, codes, forms):
    out = list(codes)
    for code, base in forms.get(fold(word), []):
        if code not in out and base in codes:
            out.append(code)
    return out


def split_words(text):
    out = []
    for chunk in text.split():
        spans = [m for m in WORD.finditer(chunk) if LETTER.search(m.group())]
        if not spans:
            if out:
                out[-1]["post"] += (" " if chunk in {"—", "–"} else "") + chunk
            continue
        out.append(
            {"pre": chunk[: spans[0].start()], "word": chunk[spans[0].start() : spans[-1].end()], "post": chunk[spans[-1].end() :]}
        )
    return out


def apply_reading(tokens, at, note, where, problems):
    main, _, rest = note.partition("¦")
    rest = rest.strip()
    if not rest.endswith(SCRIVENER):
        return
    theirs = rest[: -len(SCRIVENER)].strip()
    ours = split_words(main.strip())
    new = split_words(theirs) if theirs != OMITTED else []
    n = len(ours)
    if not n or [fold(t["word"]) for t in tokens[at : at + n]] != [fold(t["word"]) for t in ours]:
        problems.append((where, note))
        return
    removed = tokens[at : at + n]
    if new:
        if not new[0]["pre"]:
            new[0]["pre"] = removed[0]["pre"]
        if not ours[-1]["post"] and not new[-1]["post"]:
            new[-1]["post"] = removed[-1]["post"]
        if removed[0].get("para"):
            new[0]["para"] = True
    elif at > 0 and not tokens[at - 1]["post"]:
        tokens[at - 1]["post"] = removed[-1]["post"]
    if not new and removed[0].get("para") and at + n < len(tokens):
        tokens[at + n]["para"] = True
    tokens[at : at + n] = new


def read_usfm(zip_path, problems):
    chapters = {}
    with zipfile.ZipFile(zip_path) as z:
        for name in sorted(z.namelist()):
            m = re.match(r"\d+-([A-Z0-9]{3})grctr\.usfm$", name)
            if not m or m.group(1) not in USFM_BOOKS:
                continue
            book = USFM_BOOKS[m.group(1)]
            text = z.read(name).decode("utf-8")
            text = re.sub(r"\\sup .*?\\sup\*", "", text, flags=re.S)
            chapter = 0
            tokens = None
            para = False
            in_verse = False
            pending = {}
            for line in text.splitlines():
                m = re.match(r"\\([a-z0-9]+)\b ?(.*)", line)
                if not m:
                    continue
                marker, rest = m.group(1), m.group(2)
                if marker == "c":
                    chapter = int(rest.strip())
                    tokens = chapters.setdefault((book, chapter), [])
                    pending[(book, chapter)] = []
                    in_verse = False
                    continue
                if marker in NOT_TEXT:
                    in_verse = False
                    continue
                if marker in NEW_PARAGRAPH or marker in LINE_BREAK:
                    para = para or marker in NEW_PARAGRAPH
                    m = re.match(r"\\([a-z0-9]+)\b ?(.*)", rest)
                    if m and m.group(1) == "v":
                        marker, rest = "v", m.group(2)
                if marker == "v":
                    _, _, rest = rest.partition(" ")
                    in_verse = True
                if not in_verse or tokens is None:
                    continue
                at = 0
                first = len(tokens)
                for note in NOTE.finditer(rest):
                    tokens.extend(split_words(re.sub(r"\\w ([^|\\]*)\|[^\\]*\\w\*", r"\1", rest[at : note.start()])))
                    pending[(book, chapter)].append((len(tokens), note.group(1)))
                    at = note.end()
                tail = re.sub(r"\\w ([^|\\]*)\|[^\\]*\\w\*", r"\1", rest[at:])
                tokens.extend(split_words(re.sub(r"\\[a-z0-9]+\*?", " ", tail)))
                if para and len(tokens) > first:
                    tokens[first]["para"] = True
                    para = False
            for (b, c), notes in pending.items():
                for at, note in reversed(notes):
                    apply_reading(chapters[(b, c)], at, note, f"{b} {c}", problems)
    return chapters


def read_sword(zip_path, nt, last):
    with zipfile.ZipFile(zip_path) as z:
        base = "modules/texts/ztext/tr/"
        bzs, bzv, bzz = (z.read(base + f"nt.{ext}") for ext in ("bzs", "bzv", "bzz"))
    blocks = {}
    entries = []
    for i in range(len(bzv) // 10):
        blk, off, ln = struct.unpack("<IIH", bzv[i * 10 : i * 10 + 10])
        if ln == 0:
            entries.append("")
            continue
        if blk not in blocks:
            o, cs, _ = struct.unpack("<III", bzs[blk * 12 : blk * 12 + 12])
            blocks[blk] = zlib.decompress(bzz[o : o + cs])
        entries.append(blocks[blk][off : off + ln].decode("utf-8"))
    verses = {}
    at = 2
    for book in nt:
        at += 1
        for (b, c), n in last.items():
            if b != book:
                continue
            at += 1
            for v in range(1, n + 1):
                verses[(b, c, v)] = entries[at]
                at += 1
    if at != len(entries):
        sys.exit(f"the SWORD module holds {len(entries)} entries, the KJV's New Testament needs {at}")
    return verses


W = re.compile(r"<w\b([^>]*)>([^<]*)</w>|<[^>]*>|([\u0370-\u03ff]+)")
VARIANT = re.compile(r'<seg subType="x-(\d)" type="x-variant">(.*?)</seg>', re.S)


def tagged_words(osis):
    scrivener = VARIANT.sub(lambda m: m.group(2) if m.group(1) == "2" else "", osis)
    out = []
    for m in W.finditer(scrivener):
        if m.group(3):
            out.append([m.group(3), []])
            continue
        if m.group(1) is None:
            continue
        codes = [f"G{int(n)}" for n in re.findall(r"strong:G0*(\d+)", m.group(1)) if int(n)]
        word = m.group(2).strip()
        if not word:
            if out:
                out[-1][1].extend(c for c in codes if c not in out[-1][1])
            continue
        out.append([word, codes])
    return out


def place(tokens, tagged, where, stats, report):
    a = [fold(t["word"]) for t in tokens]
    b = [fold(w) for w, _, _ in tagged]
    sm = difflib.SequenceMatcher(a=a, b=b, autojunk=False)
    for op, i1, i2, j1, j2 in sm.get_opcodes():
        if op == "equal":
            for k in range(i2 - i1):
                tokens[i1 + k]["codes"] = tagged[j1 + k][1]
                tokens[i1 + k]["verse"] = tagged[j1 + k][2]
            stats["exact"] += i2 - i1
            continue
        if op == "replace" and i2 - i1 == j2 - j1:
            for k in range(i2 - i1):
                tokens[i1 + k]["codes"] = tagged[j1 + k][1]
                tokens[i1 + k]["verse"] = tagged[j1 + k][2]
                fixed = CORRECTIONS.get((where, tagged[j1 + k][2], tokens[i1 + k]["word"]))
                if fixed is not None and fold(fixed) == fold(tagged[j1 + k][0]):
                    tokens[i1 + k]["word"] = fixed
                    stats["corrected"] += 1
                elif loose(tokens[i1 + k]["word"]) == loose(tagged[j1 + k][0]):
                    stats["spelling"] += 1
                else:
                    stats["differs"] += 1
                    report["differs"].append((where, tagged[j1 + k][2], tokens[i1 + k]["word"], tagged[j1 + k][0]))
            continue
        ours = "".join(a[i1:i2])
        theirs = "".join(b[j1:j2])
        if i2 > i1 and j2 > j1 and (ours == theirs or loose(ours) == loose(theirs)):
            codes = []
            for _, cs, _ in tagged[j1:j2]:
                codes.extend(c for c in cs if c not in codes)
            share = codes if i2 - i1 == 1 else None
            for k in range(i1, i2):
                tokens[k]["codes"] = share if share is not None else tagged[min(j1 + k - i1, j2 - 1)][1]
                tokens[k]["verse"] = tagged[min(j1 + k - i1, j2 - 1)][2]
            stats["joined"] += i2 - i1
            continue
        before = tokens[i1 - 1]["word"] if i1 else ""
        kept = NOT_IN_SCRIVENER.get((where, before, tokens[i1]["word"])) if i2 - i1 == 1 and j2 == j1 else None
        if kept is not None:
            tokens[i1 - 1]["word"] = kept
            tokens[i1]["drop"] = True
            stats["removed"] += 1
            continue
        stats["unpaired"] += i2 - i1
        stats["unpairedSource"] += j2 - j1
        report["gaps"].append(
            (where, " ".join(t["word"] for t in tokens[i1:i2]), " ".join(w for w, _, _ in tagged[j1:j2]))
        )
    verse = None
    for t in tokens:
        if "verse" in t:
            verse = t["verse"]
        elif verse is not None:
            t["verse"] = verse
    verse = None
    for t in reversed(tokens):
        if "verse" in t:
            verse = t["verse"]
        else:
            t["verse"] = verse


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if len(args) != 2:
        sys.exit("usage: build-tr.py grctr_usfm.zip TR.zip [--report]")
    nt, last = kjv_addresses()
    strongs = json.loads(STRONGS.read_text(encoding="utf-8"))
    known = set(strongs)
    forms = form_entries(strongs)
    seen_forms = Counter()
    problems = []
    chapters = read_usfm(args[0], problems)
    sword = read_sword(args[1], nt, last)

    if set(chapters) != set(last):
        sys.exit(f"the text's chapters are not the KJV's: {sorted(set(chapters) ^ set(last))[:8]}")

    stats = Counter()
    report = {"differs": [], "gaps": []}
    dropped = Counter()
    lines = []
    for (b, c), n in last.items():
        tokens = chapters[(b, c)]
        tagged = [(w, codes, v) for v in range(1, n + 1) for w, codes in tagged_words(sword[(b, c, v)])]
        place(tokens, tagged, f"{b} {c}", stats, report)
        for v in range(1, n + 1):
            row = []
            for t in tokens:
                if t["verse"] != v or t.get("drop"):
                    continue
                kept = []
                for code in t.get("codes", []):
                    if code in known:
                        kept.append(code)
                    else:
                        dropped[code] += 1
                both = with_form(t["word"], kept, forms)
                for extra in both[len(kept) :]:
                    seen_forms[(kept[0], extra)] += 1
                kept = both
                flags = FLAG_PARA if t.get("para") else 0
                row.append([t["pre"], unicodedata.normalize("NFC", t["word"]), t["post"], kept, flags])
            if not row:
                sys.exit(f"{b} {c}:{v} has no words")
            lines.append(json.dumps({"b": b, "c": c, "t": row, "v": v}, ensure_ascii=False, separators=(",", ":")))

    header = {"format": FORMAT, "tokenization": TOKENIZATION, "source": SOURCE, "verses": len(lines)}
    OUT.write_text(
        json.dumps(header, ensure_ascii=False, separators=(",", ":")) + "\n" + "\n".join(lines) + "\n",
        encoding="utf-8",
        newline="\n",
    )
    total = sum(stats[name] for name in ("exact", "spelling", "corrected", "joined", "differs", "unpaired"))
    print(f"{len(lines)} verses, {total} words")
    for name in ("exact", "spelling", "corrected", "joined", "removed", "differs", "unpaired", "unpairedSource"):
        print(f"  {name}: {stats[name]}")
    print(f"  codes no dictionary holds: {sum(dropped.values())} {dict(dropped.most_common(8))}")
    print(f"  Scrivener readings that did not fit their place: {len(problems)}")
    print(f"  words that also carry the number of their own form: {sum(seen_forms.values())}")
    if "--report" in sys.argv:
        for (base, form), n in sorted(seen_forms.items()):
            print(f"   form {base} {strongs[base]['lemma']} + {form} {strongs[form]['lemma']}: {n}")
        for p in problems:
            print("   reading", p)
        for name in ("differs", "gaps"):
            print(f"{name}: {len(report[name])}")
            for r in report[name]:
                print("   ", r)
    if problems or stats["differs"] or stats["unpaired"] or stats["unpairedSource"]:
        sys.exit("the text is not Scrivener's word for word; run with --report")


if __name__ == "__main__":
    main()
