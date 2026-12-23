import json
import os
import re
import sys

OSIS = "Gen Exod Lev Num Deut Josh Judg Ruth 1Sam 2Sam 1Kgs 2Kgs 1Chr 2Chr Ezra Neh Esth Job Ps Prov Eccl Song Isa Jer Lam Ezek Dan Hos Joel Amos Obad Jonah Mic Nah Hab Zeph Hag Zech Mal Matt Mark Luke John Acts Rom 1Cor 2Cor Gal Eph Phil Col 1Thess 2Thess 1Tim 2Tim Titus Phlm Heb Jas 1Pet 2Pet 1John 2John 3John Jude Rev".split()
PARATEXT = "GEN EXO LEV NUM DEU JOS JDG RUT 1SA 2SA 1KI 2KI 1CH 2CH EZR NEH EST JOB PSA PRO ECC SNG ISA JER LAM EZK DAN HOS JOL AMO OBA JON MIC NAM HAB ZEP HAG ZEC MAL MAT MRK LUK JHN ACT ROM 1CO 2CO GAL EPH PHP COL 1TH 2TH 1TI 2TI TIT PHM HEB JAS 1PE 2PE 1JN 2JN 3JN JUD REV".split()
P2O = dict(zip(PARATEXT, OSIS))

SYSTEMS = {
    "KJV": ["kjv"],
    "KJVA": ["kjv"],
    "NRSV": ["eng"],
    "NRSVA": ["eng"],
    "MT": ["org"],
    "Leningrad": ["org"],
    "German": ["org", "eng"],
    "Luther": ["org", "eng"],
    "SynodalProt": ["rsc"],
    "Synodal": ["rso"],
    "Vulg": ["vul", "eng"],
    "Calvin": ["org", "eng", "vul"],
    "Segond": ["org", "eng", "vul"],
    "DarbyFr": ["eng", "org", "vul"],
}

ENG_TO_KJV = {("3John", 1, 15): ("3John", 1, 14), ("Rev", 12, 18): ("Rev", 13, 1)}


def strip_c(s):
    s = re.sub(r"/\*.*?\*/", "", s, flags=re.S)
    return re.sub(r"//[^\n]*", "", s)


def sword_counts(src):
    books, vms = {"ntbooks_null": []}, {}
    for name in sorted(os.listdir(src)):
        if not name.endswith(".h"):
            continue
        s = strip_c(open(os.path.join(src, name), encoding="utf-8", errors="replace").read())
        for m in re.finditer(r"struct sbook (\w+)\[\]\s*=\s*\{(.*?)\};", s, flags=re.S):
            rows = re.findall(r'\{\s*"([^"]*)"\s*,\s*"([^"]*)"\s*,\s*"([^"]*)"\s*,\s*(\d+)\s*\}', m.group(2))
            books[m.group(1)] = [(r[1], int(r[3])) for r in rows if r[1]]
        for m in re.finditer(r"int (vm\w*)\[\]\s*=\s*\{(.*?)\};", s, flags=re.S):
            vms[m.group(1)] = [int(x) for x in re.findall(r"\d+", m.group(2))]
    mgr = strip_c(open(os.path.join(src, "versificationmgr.cpp"), encoding="utf-8", errors="replace").read())
    out = {}
    for name, ot, nt, vm in re.findall(r'registerVersificationSystem\("(\w+)",\s*(\w+),\s*(\w+),\s*(\w+)', mgr):
        if name not in SYSTEMS:
            continue
        flat, i, parts = vms[vm], 0, []
        for part in (books[ot], books[nt]):
            rows = []
            for osis, chapters in part:
                rows.append([osis, flat[i : i + chapters]])
                i += chapters
            parts.append(rows)
        if i != len(flat):
            raise SystemExit(f"{name}: the count table has {len(flat)} chapters and its books name {i}")
        out[name] = {"ot": parts[0], "nt": parts[1]}
    missing = sorted(set(SYSTEMS) - set(out))
    if missing:
        raise SystemExit(f"no count table was found for {missing}")
    return out


def parse_ref(text):
    m = re.fullmatch(r"(\w+) (\d+):(\d+)(?:-(\d+))?", text.strip())
    if not m:
        raise SystemExit(f"a mapping reference could not be read: {text!r}")
    lo = int(m.group(3))
    hi = int(m.group(4)) if m.group(4) else lo
    return m.group(1), int(m.group(2)), lo, hi


def tradition(path):
    d = json.load(open(path, encoding="utf-8"))
    counts = {P2O[b]: [int(x) for x in v] for b, v in d["maxVerses"].items() if b in P2O}
    to_org = {}
    for src, dst in d["mappedVerses"].items():
        if src.split(" ")[0] not in P2O:
            continue
        sb, sc, s1, s2 = parse_ref(src)
        if dst.split(" ")[0] not in P2O:
            for k in range(s2 - s1 + 1):
                to_org[(P2O[sb], sc, s1 + k)] = (None, 0, 0)
            continue
        db, dc, d1, d2 = parse_ref(dst)
        for k in range(s2 - s1 + 1):
            key = (P2O[sb], sc, s1 + k)
            target = (P2O.get(db), dc, d1 + min(k, d2 - d1))
            if key in to_org and target[2] == 0:
                continue
            to_org[key] = target
    return counts, to_org


def kjv_counts(path):
    seen = {}
    for line in open(path, encoding="utf-8"):
        o = json.loads(line)
        if "b" in o:
            book = seen.setdefault(o["b"], {})
            book[o["c"]] = max(book.get(o["c"], 0), o["v"])
    return {b: [m[c] for c in sorted(m)] for b, m in seen.items()}


def invert_eng(counts, to_org, kjv):
    inv = {}
    for explicit in (True, False):
        for b in OSIS:
            for ci, n in enumerate(counts[b]):
                c = ci + 1
                first = 0 if (b, c, 0) in to_org else 1
                for v in range(first, n + 1):
                    x = (b, c, v)
                    if (x in to_org) != explicit:
                        continue
                    k = ENG_TO_KJV.get(x, x)
                    if k[2] > 0 and (k[1] > len(kjv[k[0]]) or k[2] > kjv[k[0]][k[1] - 1]):
                        raise SystemExit(f"the English table names {k}, which the KJV does not have")
                    inv.setdefault(to_org.get(x, x), k)
    return inv


def place(system, order, counts, trads, inv, kjv, overrides):
    placed = {}
    chosen = {}
    for part in ("ot", "nt"):
        for b, chapters in counts[system][part]:
            if b not in kjv:
                continue
            for ci, n in enumerate(chapters):
                c = ci + 1
                pick = None
                for t in order:
                    tc = kjv if t == "kjv" else trads[t][0]
                    if ci < len(tc.get(b, [])) and tc[b][ci] == n:
                        pick = t
                        break
                if pick is None:
                    for t in order:
                        tc = kjv if t == "kjv" else trads[t][0]
                        if ci < len(tc.get(b, [])):
                            pick = t
                            break
                chosen[(b, c)] = pick
                for v in range(1, n + 1):
                    if pick is None:
                        placed[(b, c, v)] = None
                        continue
                    if pick == "kjv":
                        placed[(b, c, v)] = (b, c, v) if v <= kjv[b][ci] else (b, c, kjv[b][ci])
                        continue
                    tc, tm = trads[pick]
                    x = (b, c, min(v, tc[b][ci]))
                    placed[(b, c, v)] = ENG_TO_KJV.get(x, x) if pick == "eng" else inv.get(tm.get(x, x))
    order_of = sorted(placed, key=lambda r: (OSIS.index(r[0]), r[1], r[2]))
    for i, at in enumerate(order_of):
        if placed[at] is not None or i + 1 >= len(order_of):
            continue
        before = placed[order_of[i - 1]] if i else ("", 0, 0)
        after = order_of[i + 1]
        if before is not None and after[0] == at[0] and placed[after] is not None:
            placed[at] = placed[after]
    for b, sc, s1, s2, kc, k1, step in overrides.get(system, []):
        for k in range(s2 - s1 + 1):
            placed[(b, sc, s1 + k)] = (b, kc, k1 + k * step) if kc else None
    return placed, chosen


def rows_of(placed):
    out = {}
    run = None
    for (b, c, v), k in sorted(placed.items(), key=lambda kv: (OSIS.index(kv[0][0]), kv[0][1], kv[0][2])):
        kc, kv = (k[1], k[2]) if k else (0, 0)
        if k and k == (b, c, v):
            run = None
            continue
        if run and run[0] == b and run[1][0] == c and run[1][2] == v - 1:
            r = run[1]
            length = r[2] - r[1] + 1
            if kc and r[3] == kc and r[5] == 1 and r[4] + length == kv:
                r[2] = v
                continue
            if r[3] == kc and r[4] == kv and (r[5] == 0 or length == 1):
                r[2] = v
                r[5] = 0
                continue
        row = [c, v, v, kc, kv, 1]
        out.setdefault(b, []).append(row)
        run = (b, row)
    return out


def report(system, placed, kjv):
    hit = set(k for k in placed.values() if k)
    empty = [(b, ci + 1, v) for b in OSIS for ci, n in enumerate(kjv[b]) for v in range(1, n + 1) if (b, ci + 1, v) not in hit]
    books = set(b for b, _, _ in placed)
    empty = [e for e in empty if e[0] in books]
    dropped = [s for s, k in placed.items() if k is None]
    moved = sum(1 for s, k in placed.items() if k and k != s)
    return {
        "moved": moved,
        "dropped": len(dropped),
        "droppedAt": [f"{b} {c}:{v}" for b, c, v in sorted(dropped, key=lambda r: (OSIS.index(r[0]), r[1], r[2]))],
        "unfilled": len(empty),
        "unfilledAt": [f"{b} {c}:{v}" for b, c, v in empty],
    }


def main():
    if len(sys.argv) != 5:
        raise SystemExit("usage: build-versification.py <sword include dir> <paratext mapping dir> <kjv.jsonl> <out dir>")
    sword_dir, trad_dir, kjv_path, out_dir = sys.argv[1:]
    here = os.path.dirname(os.path.abspath(__file__))
    overrides = json.load(open(os.path.join(here, "overrides.json"), encoding="utf-8"))
    counts = sword_counts(sword_dir)
    kjv = kjv_counts(kjv_path)
    trads = {t: tradition(os.path.join(trad_dir, f"{t}.json")) for t in ("eng", "org", "rsc", "rso", "vul")}
    inv = invert_eng(trads["eng"][0], trads["eng"][1], kjv)
    maps = {}
    summary = {}
    for system, order in SYSTEMS.items():
        placed, _ = place(system, order, counts, trads, inv, kjv, overrides)
        maps[system] = rows_of(placed)
        summary[system] = report(system, placed, kjv)
    canons = {
        "format": "plumbline-sword-canons-v1",
        "source": "Verse counts of the SWORD Project's versification systems (CrossWire Bible Society)",
        "systems": counts,
    }
    mapping = {
        "format": "plumbline-versification-maps-v1",
        "source": "Derived from the Copenhagen Alliance versification-specification standard mappings (CC BY-SA 4.0), with reviewed rows from data-prep/versification/overrides.json",
        "license": "CC BY-SA 4.0",
        "kjv": [[b, kjv[b]] for b in OSIS],
        "systems": maps,
    }
    dump = lambda o: json.dumps(o, ensure_ascii=False, separators=(",", ":")) + "\n"
    open(os.path.join(out_dir, "sword-canons.json"), "w", encoding="utf-8").write(dump(canons))
    open(os.path.join(out_dir, "versification-maps.json"), "w", encoding="utf-8").write(dump(mapping))
    for system, s in summary.items():
        print(f"{system}: {s['moved']} verses renumbered, {s['dropped']} outside the KJV's verses, {s['unfilled']} KJV verses with no verse of their own")
        for label, at in (("no verse of their own", s["unfilledAt"]), ("outside", s["droppedAt"])):
            if at:
                print(f"   {label}: " + ", ".join(at[:40]) + (" ..." if len(at) > 40 else ""))


main()
