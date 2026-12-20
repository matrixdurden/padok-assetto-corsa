"""KN5 (surum 6) yazici ve ag toplayici. Bagimlilik: numpy."""
import struct
from collections import OrderedDict

import numpy as np


def _s(m):
    b = m.encode("utf8")
    return struct.pack("<i", len(b)) + b


class Malzeme:
    def __init__(self, ad, shader, dokular, ozellik=None, karisim=0, alfa_test=0, derinlik=0):
        self.ad, self.shader, self.dokular = ad, shader, dokular
        self.karisim, self.alfa_test, self.derinlik = karisim, alfa_test, derinlik
        self.ozellik = OrderedDict(
            ksAmbient=0.4, ksDiffuse=0.4, ksSpecular=0.1, ksSpecularEXP=20.0, ksEmissive=0.0, ksAlphaRef=0.0
        )
        self.ozellik.update(ozellik or {})

    def bayt(self):
        o = _s(self.ad) + _s(self.shader) + struct.pack("<bbi", self.karisim, self.alfa_test, self.derinlik)
        o += struct.pack("<i", len(self.ozellik))
        for k, v in self.ozellik.items():
            o += _s(k) + struct.pack("<f9f", float(v), *([0.0] * 9))
        o += struct.pack("<i", len(self.dokular))
        for yuva, (ad, dosya) in self.dokular.items():
            o += _s(ad) + struct.pack("<i", yuva) + _s(dosya)
        return o


def dugum_bayt(ad, matris, cocuk):
    return struct.pack("<i", 1) + _s(ad) + struct.pack("<ib", cocuk, 1) + np.asarray(matris, "<f4").tobytes()


def ag_bayt(ad, v, idx, malzeme, golge=1, gorunur=1, saydam=0, cizilir=1, katman=0, lod=(0.0, 0.0)):
    v = np.asarray(v, "<f4")
    idx = np.asarray(idx, "<u2")
    assert len(v) <= 65535 and v.shape[1] == 11, (ad, v.shape)
    alt, ust = v[:, :3].min(0), v[:, :3].max(0)
    m = (alt + ust) / 2
    r = float(np.linalg.norm(v[:, :3] - m, axis=1).max())
    return b"".join([
        struct.pack("<i", 2), _s(ad), struct.pack("<ib", 0, 1),
        struct.pack("<3b", golge, gorunur, saydam),
        struct.pack("<i", len(v)), v.tobytes(),
        struct.pack("<i", len(idx)), idx.tobytes(),
        struct.pack("<iiff", malzeme, katman, *lod),
        struct.pack("<4fb", *m, r, cizilir),
    ])


def matris(konum, ileri=(0, 0, 1), yukari=(0, 1, 0)):
    """Satir duzeninde; AC'de arac +Z'ye bakar, +X soldadir."""
    f = np.asarray(ileri, float)
    f = f / np.linalg.norm(f)
    x = np.cross(yukari, f)
    x /= np.linalg.norm(x)
    y = np.cross(f, x)
    M = np.eye(4)
    M[0, :3], M[1, :3], M[2, :3], M[3, :3] = x, y, f, konum
    return M


class Sahne:
    """Uclari (malzeme, ad) anahtariyla biriktirir, 65k sinirini asanlari boler."""

    def __init__(self, kok):
        self.kok, self.dokular, self.malzemeler, self.parca = kok, OrderedDict(), OrderedDict(), OrderedDict()
        self.dugumler, self.secenek = [], {}

    def doku(self, ad, veri):
        self.dokular[ad] = veri
        return ad

    def malzeme(self, *a, **k):
        m = Malzeme(*a, **k)
        self.malzemeler[m.ad] = m
        return m.ad

    def ekle(self, malz, ad, poz, nor, uv, idx, **secenek):
        poz, nor, uv = (np.asarray(x, "f8").reshape(-1, n) for x, n in ((poz, 3), (nor, 3), (uv, 2)))
        idx = np.asarray(idx, "i8").reshape(-1, 3)
        # teget: normale dik, yatay
        t = np.stack([nor[:, 2], np.zeros(len(nor)), -nor[:, 0]], 1)
        b = np.linalg.norm(t, axis=1, keepdims=True)
        t = np.where(b > 1e-3, t / np.maximum(b, 1e-9), [[1.0, 0, 0]])
        v = np.concatenate([poz, nor, uv, t], 1)
        self.parca.setdefault((malz, ad), []).append((v, idx))
        self.secenek[(malz, ad)] = secenek

    def dugum(self, ad, konum, ileri=(0, 0, 1)):
        self.dugumler.append((ad, matris(konum, ileri), None))

    def alt_dugum(self, ad, konum, aglar_onek):
        """Adi `aglar_onek` ile baslayan aglari kendi dugumune tasir (tekerlek gibi donen parcalar icin)."""
        self.dugumler.append((ad, matris(konum), aglar_onek))

    def yaz(self, yol):
        sira = {ad: i for i, ad in enumerate(self.malzemeler)}
        aglar = []
        for (malz, ad), par in self.parca.items():
            yig, say, no = [], 0, 0
            grup = []
            for v, i in par:
                for v2, i2 in bol(v, i):
                    if say + len(v2) > 65000:
                        grup.append(yig)
                        yig, say = [], 0
                    yig.append((v2, i2 + say))
                    say += len(v2)
            grup.append(yig)
            for no, g in enumerate(grup):
                if not g:
                    continue
                v = np.concatenate([x[0] for x in g])
                i = np.concatenate([x[1] for x in g])
                aglar.append((ad if len(grup) == 1 else f"{ad}_{no}", v, i.ravel(), sira[malz], self.secenek[(malz, ad)]))
        govde, ucgen = [], 0
        sahipli = {}
        for ad, _, onek in self.dugumler:
            if onek:
                sahipli[ad] = [a for a in aglar if a[0].startswith(onek)]
        sahip = {id(a) for l in sahipli.values() for a in l}
        serbest = [a for a in aglar if id(a) not in sahip]
        govde.append(dugum_bayt(self.kok, np.eye(4), len(self.dugumler) + len(serbest)))
        for ad, M, onek in self.dugumler:
            ic = sahipli.get(ad, [])
            govde.append(dugum_bayt(ad, M, len(ic)))
            for a, v, i, m, sec in ic:
                govde.append(ag_bayt(a, v, i, m, **sec))
                ucgen += len(i) // 3
        for a, v, i, m, sec in serbest:
            govde.append(ag_bayt(a, v, i, m, **sec))
            ucgen += len(i) // 3
        with open(yol, "wb") as f:
            f.write(b"sc6969" + struct.pack("<ii", 6, 0))
            f.write(struct.pack("<i", len(self.dokular)))
            for ad, veri in self.dokular.items():
                f.write(struct.pack("<i", 1) + _s(ad) + struct.pack("<i", len(veri)) + veri)
            f.write(struct.pack("<i", len(self.malzemeler)))
            for m in self.malzemeler.values():
                f.write(m.bayt())
            for g in govde:
                f.write(g)
        return len(aglar), ucgen


def bol(v, i, sinir=65000):
    if len(v) <= sinir:
        return [(v, i)]
    o, bas = [], 0
    while bas < len(i):
        # ucgenleri sirayla al, tekil kose sayisi sinirini asma
        son = min(len(i), bas + sinir // 3)
        par = i[bas:son]
        tek, ters = np.unique(par, return_inverse=True)
        o.append((v[tek], ters.reshape(-1, 3)))
        bas = son
    return o
