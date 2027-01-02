#!/usr/bin/env python3
import json
import re
import sys
import unicodedata
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SVD = ROOT / "data" / "svd1865.jsonl"
KJV = ROOT / "data" / "kjv.jsonl"

FLAG_ADDED = 1
FLAG_DIVINE = 2
FLAG_TITLE = 4
FLAG_PARA = 8

fails: list[str] = []

def check(ok: bool, msg: str) -> None:
    print(("  ok   " if ok else "  FAIL ") + msg)
    if not ok:
        fails.append(msg)

def load(path: Path) -> tuple[dict, dict]:
    rows = {}
    with path.open() as f:
        header = json.loads(f.readline())
        for line in f:
            v = json.loads(line)
            rows[(v["b"], v["c"], v["v"])] = v["t"]
    return header, rows

def letters(s: str) -> str:
    return "".join(c for c in s if unicodedata.category(c)[0] in ("L", "M"))

def skeleton(s: str) -> str:
    return "".join(c for c in s if unicodedata.category(c) != "Mn")

def main(src: str | None) -> int:
    header, svd = load(SVD)
    _, kjv = load(KJV)

    print("1. addresses are the KJV's")
    check(header["tokenization"] == "svd1865-tok1", f"stamp is svd1865-tok1 (got {header['tokenization']!r})")
    check(len(svd) == len(kjv) == 31102, f"31,102 verses in both (svd {len(svd)}, kjv {len(kjv)})")
    check(set(svd) == set(kjv), "every refKey identical, none extra or missing")
    check(header["verses"] == len(svd), "header verse count matches the body")
    books = {b for b, _, _ in svd}
    chapters = {(b, c) for b, c, _ in svd}
    check(len(books) == 66, f"66 books (got {len(books)})")
    check(len(chapters) == 1189, f"1,189 chapters (got {len(chapters)})")

    print("2. the two splits were merged, not dropped")
    for ref, tail in ((("1Tim", 6, 21), "آمين"), (("3John", 1, 14), "بأسمائهم")):
        toks = svd.get(ref, [])
        text = "".join(a + b + c for a, b, c, _, _ in toks)
        check(skeleton(tail) in skeleton(text), f"{ref[0]} {ref[1]}:{ref[2]} carries the merged clause")

    print("3. the New Testament is a Textus Receptus")
    TR = {
        ("Acts", 8, 37): "the eunuch's confession",
        ("Acts", 15, 34): "Silas remained",
        ("1John", 5, 7): "the Comma Johanneum",
        ("Mark", 16, 9): "the longer ending opens",
        ("Mark", 16, 20): "the longer ending closes",
        ("John", 7, 53): "the Pericope Adulterae opens",
        ("John", 8, 11): "the Pericope Adulterae closes",
        ("Matt", 6, 13): "the doxology",
    }
    for ref, what in TR.items():
        toks = svd.get(ref)
        words = len(toks) if toks else 0
        check(words >= 3, f"{ref[0]} {ref[1]}:{ref[2]} present with real text — {what} ({words} words)")

    print("4. tokens reassemble / 5. words are whole / 6. vocalized")
    marks = 0
    bad_edge = []
    bad_letter = []
    orphan = []
    for ref, toks in svd.items():
        for pre, word, post, codes, flags in toks:
            if not word:
                bad_edge.append((ref, "empty word"))
            if any(unicodedata.category(c).startswith("L") for c in pre + post):
                bad_letter.append((ref, pre, word, post))
            if word and unicodedata.category(word[0]) == "Mn":
                orphan.append((ref, word))
            if word.startswith("-") or word.endswith("-"):
                bad_edge.append((ref, word))
            marks += sum(1 for c in word if unicodedata.category(c) == "Mn")
    check(not bad_letter, f"pre/post hold no letters ({len(bad_letter)} bad, e.g. {bad_letter[:2]})")
    check(not orphan, f"no word begins with a combining mark ({len(orphan)} bad, e.g. {orphan[:2]})")
    check(not bad_edge, f"no word keeps a parenthetical hyphen ({len(bad_edge)} bad, e.g. {bad_edge[:2]})")
    check(marks > 500_000, f"the text is vocalized — {marks:,} combining marks")

    print("7. the divine name")
    divine = [(r, t[1]) for r, ts in svd.items() for t in ts if t[4] & FLAG_DIVINE]
    skeletons = {"".join(c for c in w if unicodedata.category(c) != "Mn") for _, w in divine}
    check(len(divine) == 14, f"14 divine-name tokens (got {len(divine)})")
    check(skeletons == {"يهوه"}, f"only the bare يهوه is flagged (got {skeletons})")
    rabb = sum(1 for ts in svd.values() for t in ts if "الرب" in "".join(c for c in t[1] if unicodedata.category(c) != "Mn") and t[4] & FLAG_DIVINE)
    check(rabb == 0, f"ٱلرَّبّ is never flagged ({rabb} flagged)")

    print("8. superscriptions and paragraphs")
    titles = {r for r, ts in svd.items() for t in ts if t[4] & FLAG_TITLE}
    para = sum(1 for ts in svd.values() if ts and ts[0][4] & FLAG_PARA)
    both = sum(1 for ts in svd.values() for t in ts if (t[4] & FLAG_TITLE) and (t[4] & FLAG_PARA))
    check(len(titles) >= 100, f"psalm superscriptions carried ({len(titles)} verses)")
    check(all(v == 1 for _, _, v in titles), "every superscription sits in verse 1, as kjv.jsonl folds them")
    check(both == 0, f"no token carries both title and paragraph ({both} do)")
    check(0.05 < para / len(svd) < 0.30, f"paragraph rate {para / len(svd):.2f} is near the KJV's 0.10")

    print("9. no Strong's codes, no italics")
    coded = sum(1 for ts in svd.values() for t in ts if t[3])
    added = sum(1 for ts in svd.values() for t in ts if t[4] & FLAG_ADDED)
    check(coded == 0, f"no token carries a Strong's code ({coded} do) — deliberate, see build-svd.py")
    check(added == 0, f"no token is flagged as translator-supplied ({added} are)")

    if src:
        print("10. nothing was lost")
        VERSE = re.compile(r"\\v\s+(\d+)\s*(.*)", re.S)
        CHAPTER = re.compile(r"\\c\s+(\d+)")
        MARKER = re.compile(r"\\\S+\s*")
        SKIP = re.compile(r"\\(id|ide|h|toc\d?|mt\d?|ms\d?|s\d?|sr|r|sp|cl|cp|rem|ip)\b")
        order: list[str] = []
        with KJV.open() as f:
            next(f)
            for line in f:
                b = json.loads(line)["b"]
                if b not in order:
                    order.append(b)
        with zipfile.ZipFile(src) as z:
            names = sorted(n for n in z.namelist() if n.lower().endswith((".usfm", ".sfm")))
            source: dict[tuple[str, int, int], str] = {}
            for i, n in enumerate(names):
                osis = order[i]
                chapter = 0
                verse = 0
                buf: list[str] = []
                pending: list[str] = []
                for line in unicodedata.normalize("NFC", z.read(n).decode("utf-8")).splitlines():
                    if SKIP.match(line):
                        continue
                    if m := CHAPTER.match(line):
                        if verse:
                            source[(osis, chapter, verse)] = "".join(buf)
                        chapter, verse, buf, pending = int(m.group(1)), 0, [], []
                    elif m := VERSE.match(line):
                        if verse:
                            source[(osis, chapter, verse)] = "".join(buf)
                        verse, buf, pending = int(m.group(1)), pending + [" " + m.group(2)], []
                    elif verse:
                        buf.append(" " + MARKER.sub("", line))
                    else:
                        pending.append(" " + MARKER.sub("", line))
                if verse:
                    source[(osis, chapter, verse)] = "".join(buf)
        for extra, target in ((("1Tim", 6, 22), ("1Tim", 6, 21)), (("3John", 1, 15), ("3John", 1, 14))):
            if extra in source:
                source[target] = source.get(target, "") + " " + source.pop(extra)
        missing = [r for r in svd if r not in source]
        check(not missing, f"every built verse is in the source ({len(missing)} not, e.g. {missing[:3]})")
        diff = []
        for ref, toks in svd.items():
            if ref not in source:
                continue
            built = letters("".join(a + b + c for a, b, c, _, _ in toks))
            if built != letters(source[ref]):
                diff.append(ref)
        check(not diff, f"every verse's letters are the source's ({len(diff)} differ, e.g. {diff[:3]})")
    else:
        print("10. nothing was lost — SKIPPED (pass the source zip to run it)")

    print()
    if fails:
        print(f"{len(fails)} FAILED")
        return 1
    print("all checks passed")
    return 0

if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1] if len(sys.argv) > 1 else None))
