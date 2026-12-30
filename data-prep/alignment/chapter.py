#!/usr/bin/env python3
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BIBLE = ROOT / "data" / "kjv.jsonl"
HERE = ROOT / "data-prep" / "alignment"
ORIGINALS = [
    {"name": "GREEK", "text": ROOT / "data" / "tr1894.jsonl", "out": HERE / "kjv-tr1894"},
    {"name": "HEBREW", "text": ROOT / "data" / "wlc.jsonl", "out": HERE / "kjv-wlc"},
]
ITALIC = 1


def books_of(path):
    held = set()
    with open(path, encoding="utf-8") as lines:
        next(lines)
        for line in lines:
            held.add(line[6 : line.index('"', 6)])
    return held


def original_of(book):
    for original in ORIGINALS:
        if book in books_of(original["text"]):
            return original
    sys.exit(f"no original text holds {book}")


def chapter_of(path, book, chapter):
    verses = {}
    with open(path, encoding="utf-8") as lines:
        next(lines)
        for line in lines:
            v = json.loads(line)
            if v["b"] == book and v["c"] == chapter:
                verses[v["v"]] = v["t"]
    return verses


def out_path(original, book, chapter):
    return original["out"] / book / f"{chapter:02d}.jsonl"


def numbers(token):
    return ",".join(code[1:] for code in token[3])


def show(book, chapter):
    original = original_of(book)
    bible = chapter_of(BIBLE, book, chapter)
    greek = chapter_of(original["text"], book, chapter)
    for verse in sorted(greek):
        if verse not in bible:
            continue
        print(f"## {book} {chapter}:{verse}")
        print(f"{original['name']}: " + " ".join(f"{i}:{t[1]}<{numbers(t)}>" for i, t in enumerate(greek[verse])))
        print(
            "ENGLISH: "
            + " ".join(
                f"{i}:{t[1]}{'*' if t[4] & ITALIC else ''}" + (f"<{numbers(t)}>" if t[3] else "")
                for i, t in enumerate(bible[verse])
            )
        )
        print()


def check(book, chapter):
    original = original_of(book)
    bible = chapter_of(BIBLE, book, chapter)
    greek = chapter_of(original["text"], book, chapter)
    want = [v for v in sorted(greek) if v in bible]
    path = out_path(original, book, chapter)
    if not path.exists():
        sys.exit(f"{path} does not exist")
    problems = []
    notes = []
    rows = []
    for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip():
            continue
        try:
            rows.append(json.loads(line))
        except json.JSONDecodeError as e:
            problems.append(f"line {n}: not JSON: {e}")
    refs = [row.get("ref") for row in rows]
    expected = [f"{book} {chapter}:{v}" for v in want]
    if refs != expected:
        missing = [r for r in expected if r not in refs]
        extra = [r for r in refs if r not in expected]
        problems.append(f"verses are not the chapter's verses in order; missing {missing}, unexpected {extra}")
    clean = []
    for row in rows:
        ref = row.get("ref")
        if ref not in expected:
            continue
        verse = int(ref.rsplit(":", 1)[1])
        g_count = len(greek[verse])
        e_tokens = bible[verse]
        seen_g = []
        seen_e = []
        groups = []
        for group in row.get("groups", []):
            g = sorted(group.get("g", []))
            e = sorted(group.get("e", []))
            h = sorted(group.get("h", []))
            if not g:
                problems.append(f"{ref}: a group has no original word")
            if any(not isinstance(i, int) or i < 0 or i >= g_count for i in g):
                problems.append(f"{ref}: original index out of range in {g}")
            if any(not isinstance(i, int) or i < 0 or i >= len(e_tokens) for i in e):
                problems.append(f"{ref}: English index out of range in {e}")
                continue
            if any(i not in e for i in h):
                problems.append(f"{ref}: h {h} is not within e {e}")
            if len(e) >= 2 and not h:
                problems.append(f"{ref}: group g {g} has {len(e)} English words and no h")
            for i in e:
                if e_tokens[i][4] & ITALIC:
                    notes.append(f"{ref}: italic word {i}:{e_tokens[i][1]} is in a group")
            seen_g.extend(g)
            seen_e.extend(e)
            entry = {"g": g, "e": e}
            if len(e) >= 2:
                entry["h"] = h
            groups.append(entry)
        if sorted(seen_g) != list(range(g_count)):
            lost = [i for i in range(g_count) if seen_g.count(i) != 1]
            problems.append(f"{ref}: original words not covered exactly once: {lost}")
        twice = sorted({i for i in seen_e if seen_e.count(i) > 1})
        if twice:
            problems.append(f"{ref}: English words in more than one group: {twice}")
        left = [f"{i}:{t[1]}" for i, t in enumerate(e_tokens) if not t[4] & ITALIC and i not in seen_e]
        if left:
            notes.append(f"{ref}: English words in no group: {' '.join(left)}")
        groups.sort(key=lambda entry: entry["g"])
        clean.append({"ref": ref, "groups": groups})
    for note in notes:
        print(f"note: {note}")
    if problems:
        for problem in problems:
            print(f"PROBLEM: {problem}")
        sys.exit(1)
    body = "".join(json.dumps(row, ensure_ascii=False, separators=(",", ":")) + "\n" for row in clean)
    path.write_text(body, encoding="utf-8", newline="\n")
    print(f"ok: {book} {chapter}, {len(clean)} verses, {len(notes)} notes")


def main():
    if len(sys.argv) != 4 or sys.argv[1] not in ("show", "check"):
        sys.exit("usage: chapter.py show|check <Book> <chapter>")
    book, chapter = sys.argv[2], int(sys.argv[3])
    (show if sys.argv[1] == "show" else check)(book, chapter)


if __name__ == "__main__":
    main()
