#!/usr/bin/env python3
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
KJV = ROOT / "data" / "kjv.jsonl"

RETAGGED = {
    "Acts 20:32": "And<2532> now<3568> brethren<80> I_commend<3908> you<5209> to_God<2316> and<2532> to_the_word<3056> of<5485> his<846> grace<5485> which_is_able<1410> to_build<2026> you up<2026> and<2532> to_give<1325> you<5213> an_inheritance<2817> among<1722> all<3956> them_which_are_sanctified<37>",
    "Acts 21:4": "And<2532> finding<429> disciples<3101> we_tarried<1961> there<847> seven<2033> days<2250> who<3748> said<3004> to_Paul<3972> through<1223> the_Spirit<4151> that he should<305> not<3361> go_up<305> to<1519> Jerusalem<2419>",
    "Acts 27:22": "And<2532> now<3568> I_exhort<3867> you<5209> to_be_of_good_cheer<2114> for<1063> there_shall_be<2071> no<3762> loss<580> of any<3762> man’s_life<5590> among<1537> you<5216> but<4133> of_the_ship<4143>",
    "Rom 1:27": "And<5037> likewise<3668> also<2532> the_men<730> leaving<863> the_natural<5446> use<5540> of_the_woman<2338> burned<1572> in<1722> their<846> lust<3715> one<240> toward<1519> another<240> men<730> with<1722> men<730> working<2716> that_which_is_unseemly<808> and<2532> receiving<618> in<1722> themselves<1438> that_recompence<489> of<4106> their<846> error<4106> which<3739> was_meet<1163>",
    "1Cor 7:29": "But<1161> this<5124> I_say<5346> brethren<80> the_time<2540> is_short<4958> it<3063> remaineth<3063,2076> that<2443> both<2532> they_that_have<2192> wives<1135> be<5600> as_though<5613> they_had<2192> none<3361>",
    "2Cor 5:4": "For<1063> we_that_are<5607> in<1722> this_tabernacle<4636> do_groan<4727> being_burdened<916> not<3756> for<1909> that<3739> we_would<2309> be_unclothed<1562> but<235> clothed_upon<1902> that<2443> mortality<2349> might_be_swallowed_up<2666> of<5259> life<2222>",
    "2Cor 13:4": "For<1063> though<2532,1487> he_was_crucified<4717> through<1537> weakness<769> yet<235> he_liveth<2198> by<1537> the_power<1411> of_God<2316> For<1063> we<2249> also<2532> are_weak<770> in<1722> him<846> but<235> we_shall_live<2198> with<4862> him<846> by<1537> the_power<1411> of_God<2316> toward<1519> you<5209>",
    "Rev 8:11": "And<2532> the_name<3686> of_the_star<792> is_called<3004> Wormwood<894> and<2532> the_third_part<5154> of_the_waters<5204> became<1096> wormwood<894> and<2532> many<4183> men<444> died<599> of<1537> the_waters<5204> because<3754> they_were_made_bitter<4087>",
    "Rev 15:3": "And<2532> they_sing<103> the_song<5603> of_Moses<3475> the_servant<1401> of_God<2316> and<2532> the_song<5603> of_the_Lamb<721> saying<3004> Great<3173> and<2532> marvellous<2298> are thy<4675> works<2041> Lord<2962> God<2316> Almighty<3841> just<1342> and<2532> true<228> are thy<4675> ways<3598> thou_King<935> of_saints<40>",
    "Rev 16:14": "For<1063> they_are<1526> the_spirits<4151> of_devils<1142> working<4160> miracles<4592> which<3739> go_forth<1607> unto<1909> the_kings<935> of_the_earth<1093> and<2532> of_the<3625> whole<3650> world<3625> to_gather<4863> them<846> to<1519> the_battle<4171> of<2250> that<1565> great<3173> day<2250> of_God<2316> Almighty<3841>",
    "Rev 17:8": "The_beast<2342> that<3739> thou_sawest<1492> was<2258> and<2532> is<2076> not<3756> and<2532> shall<3195> ascend<305> out_of<1537> the_bottomless_pit<12> and<2532> go<5217> into<1519> perdition<684> and<2532> they_that_dwell<2730> on<1909> the_earth<1093> shall_wonder<2296> whose<3739> names<3686> were<1125> not<3756> written<1125> in<1909> the_book<975> of_life<2222> from<575> the_foundation<2602> of_the_world<2889> when_they_behold<991> the_beast<2342> that<3739,5100> was<2258> and<2532> is<2076> not<3756> and_yet<2539> is<2076>",
    "Rev 18:1": "And<2532> after<3326> these_things<5023> I_saw<1492> another<243> angel<32> come_down<2597> from<1537> heaven<3772> having<2192> great<3173> power<1849> and<2532> the_earth<1093> was_lightened<5461> with<1537> his<846> glory<1391>",
    "Rev 19:16": "And<2532> he_hath<2192> on<1909> his_vesture<2440> and<2532> on<1909> his<846> thigh<3382> a_name<3686> written<1125> KING<935> OF KINGS<935> AND<2532> LORD<2962> OF LORDS<2962>",
}

GROUP = re.compile(r"^([^<]+)(?:<([0-9,]+)>)?$")


def tagging(spec):
    out = []
    for group in spec.split(" "):
        m = GROUP.match(group)
        if not m:
            sys.exit(f"cannot read {group!r}")
        codes = [f"G{n}" for n in m.group(2).split(",")] if m.group(2) else []
        out.extend((word, codes) for word in m.group(1).split("_"))
    return out


def main():
    lines = KJV.read_text(encoding="utf-8").split("\n")
    seen = set()
    changed = 0
    for i, line in enumerate(lines):
        if i == 0 or not line:
            continue
        v = json.loads(line)
        ref = f'{v["b"]} {v["c"]}:{v["v"]}'
        if ref not in RETAGGED:
            continue
        seen.add(ref)
        if json.dumps(v, ensure_ascii=False, separators=(",", ":")) != line:
            sys.exit(f"{ref}: the line would not be written back as it was read")
        want = tagging(RETAGGED[ref])
        words = [t[1] for t in v["t"]]
        if words != [w for w, _ in want]:
            sys.exit(f"{ref}: the words are {words}, the table has {[w for w, _ in want]}")
        if [t[3] for t in v["t"]] == [codes for _, codes in want]:
            continue
        for t, (_, codes) in zip(v["t"], want):
            t[3] = codes
        lines[i] = json.dumps(v, ensure_ascii=False, separators=(",", ":"))
        changed += 1
    missing = sorted(set(RETAGGED) - seen)
    if missing:
        sys.exit(f"not in the corpus: {missing}")
    if changed:
        KJV.write_text("\n".join(lines), encoding="utf-8", newline="\n")
    print(f"retagged {changed} of {len(RETAGGED)} verses")


if __name__ == "__main__":
    main()
