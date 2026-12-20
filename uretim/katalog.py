"""Yerel AC kurulumundaki Kunos araclarindan trafik katalogu (yalniz adlar ve olculer) cikarir.

Hicbir model/doku kopyalanmaz: mod, calisirken oyuncunun kendi dosyalarini acar.
kullanim: katalog.py <assettocorsa klasoru> <cikti.lua>
"""
import glob
import os
import re
import struct
import sys

import numpy as np

# id, agirlik (siklik), ses
SECIM = [
    ("alfa_romeo_giulietta_qv", 10), ("ks_alfa_mito_qv", 7), ("ks_audi_a1s1", 8), ("abarth500", 8), ("ks_toyota_gt86", 4), ("bmw_1m", 5), ("bmw_m3_e30", 4), ("bmw_m3_e92", 5),
    ("ks_alfa_giulia_qv", 8), ("ks_maserati_levante", 5), ("ks_maserati_quattroporte", 5), ("ks_porsche_macan", 6), ("ks_porsche_cayenne", 6), ("ks_porsche_panamera", 5),
    ("ks_mazda_miata", 4), ("ks_ford_mustang_2015", 4), ("bmw_z4", 3), ("ks_nissan_gtr", 2),
]


def oku(yol):
    b = open(yol, "rb").read()
    p = 6

    def u(f):
        nonlocal p
        v = struct.unpack_from("<" + f, b, p)
        p += struct.calcsize("<" + f)
        return v if len(v) > 1 else v[0]

    def s():
        nonlocal p
        n = u("i")
        v = b[p:p + n].decode("utf8", "replace")
        p += n
        return v
    if u("i") > 5:
        u("i")
    for _ in range(u("i")):
        u("i"), s()
        n = u("i")
        p += n
    M = []
    for _ in range(u("i")):
        ad, sh = s(), s()
        u("bbi")
        for _ in range(u("i")):
            s(), u("10f")
        M.append((ad, sh, {k: t for k, _, t in [(s(), u("i"), s()) for _ in range(u("i"))]}))
    ag, dg = [], {}

    def node(T, ust):
        nonlocal p
        c, ad, n, _ = u("i"), s(), u("i"), u("b")
        if c == 1:
            T = np.array(u("16f")).reshape(4, 4) @ T
            dg[ad] = T[3, :3]
        else:
            u("3b")
            if c == 3:
                for _ in range(u("i")):
                    s(), u("16f")
            vc, st = u("i"), 44 if c == 2 else 76
            v = np.frombuffer(b, "<u1", vc * st, p).reshape(vc, st)[:, :12].copy().view("<f4")
            p += vc * st
            say = u("i")
            p += say * 2
            m = u("i")
            u("i"), u("2f")
            if c == 2:
                u("4f"), u("b")
            if vc:
                ag.append((ad, ust, m, v @ T[:3, :3] + T[3, :3]))
        for _ in range(n):
            node(T, ad)
    node(np.eye(4), "")
    return M, ag, dg


def incele(kok, cid):
    kl = f"{kok}/content/cars/{cid}"
    fs = sorted((f for f in glob.glob(kl + "/*.kn5") if "collider" not in f.lower()), key=os.path.getsize, reverse=True)
    if len(fs) < 3:
        return None
    M, ag, dg = oku(fs[1])
    hep = np.concatenate([a[3] for a in ag])
    alt, ust = hep.min(0), hep.max(0)
    # boya: damage_dirt veya en cok ucgenli carpaint malzemesi, skins icinde dosyasi bulunan txDiffuse
    skin = {os.path.basename(f).lower() for f in glob.glob(kl + "/skins/*/*.dds")}
    # rengi tasiyan yuva: yeni Kunos araclarinda txDetail (metal_detail), eskilerde txDiffuse
    boya, dosya, yuva = [], None, None
    for k, (ad, sh, t) in enumerate(M):
        if not sh.startswith("ksPerPixel") or re.search(r"(^|_)int[_ ]|interior|cockpit|leather|plate|rim|tyre|tire|calip|glass|disc|brake|susp", (ad + t.get("txDiffuse", "")).lower()):
            continue
        for yv in ("txDetail", "txDiffuse"):
            d = t.get(yv, "")
            if d.lower() in skin and (yv == "txDiffuse" or "metal_detail" in d.lower()):
                boya.append((sum(len(a[3]) for a in ag if a[2] == k), ad, d, yv))
                break
    boya.sort(reverse=True)
    if boya:
        dosya, yuva = boya[0][2:]
        boya = [b[1] for b in boya if b[2:] == (dosya, yuva)]
    on, stop, arka = [], [], []
    for ad, ust_ad, m, v in ag:
        isim = (ad + " " + ust_ad).lower()
        mz = M[m][0].lower()
        if "damage" in isim + mz or "glass" in mz and "light" not in isim:
            continue
        z = v[:, 2].mean()
        yd = v[:, 0].max() - v[:, 0].min()
        if not re.search(r"light|stop|brake_l|led|fanale|far[io]|lamp", isim) or re.search("disc|disk|cal|int_|cockpit|interior|door", isim):
            continue
        if z > hep[:, 2].max() * .45:
            on.append(ad)
        elif z < hep[:, 2].min() * .45:
            (stop if re.search("brake|stop|cent", isim) else arka).append(ad)
    if not stop:
        stop, arka = arka, []
    w = [dg.get(k) for k in ("WHEEL_LF", "WHEEL_RF", "WHEEL_LR", "WHEEL_RR")]
    r = float(np.mean([abs(x[1]) for x in w if x is not None])) if any(x is not None for x in w) else .32
    return dict(id=cid, dosya=[os.path.basename(f) for f in fs[:3]], boya=boya, doku=dosya, yuva=yuva, on=sorted(set(on)), arka=sorted(set(arka)), stop=sorted(set(stop)),
                alt=float(alt[1]), boy=float(ust[2] - alt[2]), gen=float(ust[0] - alt[0]), yuk=float(ust[1]), orta=float((ust[2] + alt[2]) / 2), teker=r,
                far=[float(np.abs(hep[:, 0]).max() * .72), float(ust[1] * .47), float(ust[2])], kuyruk=float(alt[2]))


def lua(v):
    if isinstance(v, dict):
        return "{ " + ", ".join(f"{k} = {lua(x)}" for k, x in v.items() if x is not None) + " }"
    if isinstance(v, (list, tuple)):
        return "{ " + ", ".join(lua(x) for x in v) + " }"
    if isinstance(v, str):
        return "'" + v.replace("\\", "\\\\").replace("'", "\\'") + "'"
    return f"{v:.3f}".rstrip("0").rstrip(".") if isinstance(v, float) else str(v)


if __name__ == "__main__":
    o = []
    for cid, ag in SECIM:
        d = incele(sys.argv[1], cid)
        if d:
            d["agirlik"] = ag
            o.append("  " + lua(d))
            print(cid, "boya", d["boya"], d["yuva"], d["doku"], "| on", d["on"][:4], "| arka", d["arka"][:4], "| stop", d["stop"][:4], "|", round(d["boy"], 2), round(d["gen"], 2), round(d["teker"], 2))
    with open(sys.argv[2], "w", encoding="utf8", newline="\n") as f:
        f.write("-- uretim/katalog.py tarafindan olusturuldu: yalniz dosya/parca adlari ve olculer.\nreturn {\n" + ",\n".join(o) + "\n}\n")
