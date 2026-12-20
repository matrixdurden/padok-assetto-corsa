"""Trafik icin kendi agir araclarimiz: minibus, panelvan, otobus, kamyon, tir.

Yerel eksen: +Z ileri, +X SOL, zemin y=0. Her arac bir KN5 + birkac kaplama dokusu.
"""
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

import doku
from kn5 import Sahne

G = 2048


class Boya:
    """Kaplama atlasi. Satirlar: 0 sol yan, 1 sag yan, 2 on | arka | tavan, 3 bos (duz boya)."""

    def __init__(self, a, renk, koyu):
        self.a, self.renk = a, renk
        self.im = Image.new("RGB", (G, G), renk)
        self.har = Image.new("RGB", (G, G), (150, 170, 70))
        self.c, self.h = ImageDraw.Draw(self.im), ImageDraw.Draw(self.har)
        self.koyu = koyu

    def _dik(self, k, p, renk, har, yuv=0):
        self.c.rounded_rectangle(k, yuv, fill=renk)
        self.h.rounded_rectangle(k, yuv, fill=har)

    # z,y metre -> piksel (yan gorunus)
    def yan(self, z0, z1, y0, y1, renk, har=(150, 170, 70), yuv=0, taraf=(0, 1)):
        L, H = self.a["boy"], self.a["yuk"]
        for t in taraf:
            px = [(L / 2 - z) / L * G if t == 0 else (z + L / 2) / L * G for z in (z0, z1)]
            py = [t * 512 + (1 - y / H) * 512 for y in (y0, y1)]
            self._dik([min(px), min(py), max(px), max(py)], None, renk, har, yuv)

    def cam(self, z0, z1, y0, y1, taraf=(0, 1)):
        self.yan(z0, z1, y0, y1, (14, 17, 20), (255, 245, 235), 9, taraf)

    def kemer(self, z, r):
        """Tekerlek kemeri: yan yuzde koyu yarim daire."""
        L, H = self.a["boy"], self.a["yuk"]
        for t in (0, 1):
            px = (L / 2 - z) / L * G if t == 0 else (z + L / 2) / L * G
            py = t * 512 + (1 - r * .82 / H) * 512
            ry = r * 1.2 / H * 512
            k = [px - r * 1.2 / L * G, py - ry, px + r * 1.2 / L * G, min(py + ry, t * 512 + 511)]
            self.c.ellipse(k, fill=(12, 12, 13)), self.h.ellipse(k, fill=(20, 20, 4))

    def yuz(self, hangi, x0, x1, y0, y1, renk, har=(150, 170, 70), yuv=0):
        """hangi 0 on, 1 arka; x: -1..1 (yarim genislik)"""
        H = self.a["yuk"]
        px = [hangi * 512 + (x + 1) * 256 for x in (x0, x1)]
        py = [1024 + (1 - y / H) * 512 for y in (y0, y1)]
        self._dik([min(px), min(py), max(px), max(py)], None, renk, har, yuv)

    def yazi(self, metin, z, y, boy, renk):
        L, H = self.a["boy"], self.a["yuk"]
        for t in (0, 1):
            f = doku.yazitipi(int(boy / H * 512 * 1.0))
            g = self.c.textlength(metin, font=f)
            # dokudaki yatay/dusey olcek farkini gider
            kat = (G / L) / (512 / H)
            m = Image.new("L", (int(g) + 8, int(boy / H * 512 * 1.3)))
            ImageDraw.Draw(m).text((4, 0), metin, font=f, fill=255)
            m = m.resize((max(1, int(m.width * kat)), m.height))
            px = (L / 2 - z) / L * G if t == 0 else (z + L / 2) / L * G
            self.im.paste(Image.new("RGB", m.size, renk), (int(px - m.width / 2), int(t * 512 + (1 - y / H) * 512 - m.height / 2)), m)

    def yuz_yazi(self, hangi, metin, y, boy, renk):
        H = self.a["yuk"]
        f = doku.yazitipi(int(boy / H * 512))
        kat = (512 / self.a["gen"]) / (512 / H)
        g = int(self.c.textlength(metin, font=f))
        m = Image.new("L", (g + 8, int(boy / H * 512 * 1.3)))
        ImageDraw.Draw(m).text((4, 0), metin, font=f, fill=255)
        m = m.resize((max(1, int(m.width * kat)), m.height))
        self.im.paste(Image.new("RGB", m.size, renk), (int(hangi * 512 + 256 - m.width / 2), int(1024 + (1 - y / H) * 512 - m.height / 2)), m)

    def bitir(self):
        a = np.asarray(self.im.filter(ImageFilter.GaussianBlur(.5)), float)
        kir = doku.gurultu(G, 5, 6, np.random.default_rng(3))[..., None]
        y = np.zeros((G, 1, 1))
        for r in range(3):
            y[r * 512:(r + 1) * 512, 0, 0] = np.clip((np.linspace(0, 1, 512) - .72) / .28, 0, 1)
        a = a * (1 - .38 * y * (.4 + kir)) + np.array([88, 80, 68]) * .38 * y * (.4 + kir)
        return a * (.94 + .1 * kir), np.asarray(self.har, float) * (1 - .6 * y)


def govde(s, a, ist, ad="GOVDE"):
    """ist: [(z, alt, ust, yarim_genislik, yuvarlama)] onden arkaya. UV yansitma atlasina gore."""
    L, H, W = a["boy"], a["yuk"], a["gen"] / 2
    ist = sorted(ist, key=lambda q: -q[0])

    def kesit(q):
        z, y0, y1, w, r = q
        o = []
        for cx, cy, b in ((w - r, y1 - r, 0), (-w + r, y1 - r, np.pi / 2), (-w + r, y0 + r * .5, np.pi), (w - r, y0 + r * .5, 1.5 * np.pi)):
            for t in np.linspace(0, np.pi / 2, 5):
                o.append((cx + r * np.cos(b + t), cy + (r if b < 3 else r * .5) * np.sin(b + t), z))
        return np.array(o + o[:1])
    K = np.array([kesit(q) for q in ist])
    n, k = K.shape[:2]
    du = np.gradient(K, axis=0)
    dv = np.roll(K, -1, 1) - np.roll(K, 1, 1)
    dv[:, 0] = dv[:, -1] = K[:, 1] - K[:, -2]
    nor = np.cross(dv, -du)
    nor /= np.maximum(np.linalg.norm(nor, axis=-1, keepdims=True), 1e-9)
    mer = K.mean(1, keepdims=True)
    nor *= np.where(((K - mer) * nor).sum(-1, keepdims=True) * 1 < -1e-6, -1, 1)
    poz, no, uv, idx = [], [], [], []

    def uvle(q, m):
        x, y, z = q.T
        if m[2] > .42:
            return np.stack([((x / W) + 1) * .125, .5 + (1 - y / H) * .25], 1)
        if m[2] < -.6:
            return np.stack([.25 + ((-x / W) + 1) * .125, .5 + (1 - y / H) * .25], 1)
        if abs(m[0]) > .55:
            return np.stack([(L / 2 - z) / L if m[0] > 0 else (z + L / 2) / L, (0 if m[0] > 0 else .25) + (1 - y / H) * .25], 1)
        return np.stack([.5 + (x / W + 1) * .25, .5 + (z / L + .5) * .25], 1)

    def yuzle(q, nn):
        m = np.cross(q[1] - q[0], q[2] - q[0])
        if np.linalg.norm(m) < 1e-9:
            m = np.cross(q[2] - q[0], q[3] - q[0])
        m /= max(np.linalg.norm(m), 1e-9)
        if m @ nn.mean(0) < 0:
            m, q, nn = -m, q[::-1], nn[::-1]
        o = len(poz) * 4
        poz.append(q), no.append(nn), uv.append(uvle(q, m))
        idx.extend([(o, o + 1, o + 2), (o, o + 2, o + 3)])
    for i in range(n - 1):
        for j in range(k - 1):
            yuzle(np.array([K[i, j], K[i, j + 1], K[i + 1, j + 1], K[i + 1, j]]), np.array([nor[i, j], nor[i, j + 1], nor[i + 1, j + 1], nor[i + 1, j]]))
    for i, y in ((0, 1), (n - 1, -1)):
        m = K[i].mean(0)
        nn = np.tile([0, 0, float(y)], (4, 1))
        for j in range(k - 1):
            yuzle(np.array([m, K[i, j], K[i, j + 1], m]), nn)
    s.ekle("govde", ad, np.concatenate(poz), np.concatenate(no), np.concatenate(uv), np.array(idx))


def kup(s, malz, ad, m, b, uv=(.02, .98)):
    m, b = np.array(m, float), np.array(b, float) / 2
    poz, nor, idx = [], [], []
    for e in range(3):
        for y in (-1, 1):
            n = np.zeros(3)
            n[e] = y
            u, w = [(1, 2), (2, 0), (0, 1)][e]
            k = []
            for p, q in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                v = np.zeros(3)
                v[e], v[u], v[w] = y, p, q
                k.append(m + v * b)
            o = len(poz) * 4
            poz.append(k if y > 0 else k[::-1]), nor.append([n] * 4)
            idx += [(o, o + 1, o + 2), (o, o + 2, o + 3)]
    s.ekle(malz, ad, np.array(poz), np.array(nor), np.tile([uv[0], uv[1]], (len(poz) * 4, 1)), np.array(idx))


def teker(s, ad, konum, r, w, cift=False):
    """Yerel +X dis yuz degil; tekerlek dugumu merkezde, donme ekseni X."""
    k = 22
    a = np.linspace(0, 2 * np.pi, k + 1)
    dis = 1 if konum[0] > 0 else -1
    w = w * (2 if cift else 1)
    xs = np.array([-w / 2, -w / 2 + .03, w / 2 - .03, w / 2])
    rs = np.array([r - .05, r, r, r - .05])
    poz, nor, uv, idx = [], [], [], []
    for i in range(3):
        o = len(poz) and sum(len(p) for p in poz) or 0
        nx = [-.7, 0, .7][i]
        q = np.concatenate([np.stack([np.full(k + 1, xs[j]), np.cos(a) * rs[j], np.sin(a) * rs[j]], 1) for j in (i, i + 1)])
        n = np.tile(np.stack([np.full(k + 1, nx), np.cos(a) * (1 - abs(nx) * .3), np.sin(a) * (1 - abs(nx) * .3)], 1), (2, 1))
        poz.append(q), nor.append(n), uv.append(np.stack([np.tile(a, 2), np.repeat([.02, .06], k + 1)], 1))
        t = np.arange(k)
        idx.append(np.concatenate([np.stack([t, t + 1, t + k + 1], 1), np.stack([t + 1, t + k + 2, t + k + 1], 1)]) + o)
    for y in (-1, 1):  # yanak + jant
        o = sum(len(p) for p in poz)
        q = np.concatenate([[[y * w / 2, 0, 0]], np.stack([np.full(k + 1, y * w / 2), np.cos(a) * (r - .05), np.sin(a) * (r - .05)], 1)])
        poz.append(q), nor.append(np.tile([float(y), 0, 0], (k + 2, 1)))
        uv.append(np.concatenate([[[.5, .5]], np.stack([.5 + .48 * np.cos(a), .5 + .48 * np.sin(a)], 1)]))
        t = np.arange(1, k + 1)
        idx.append(np.stack([np.zeros(k, int), t, t + 1], 1) + o)
    poz, nor, uv, idx = np.concatenate(poz), np.concatenate(nor), np.concatenate(uv), np.concatenate(idx)
    A, B, C = poz[idx[:, 0]], poz[idx[:, 1]], poz[idx[:, 2]]
    t = (np.cross(B - A, C - A) * nor[idx[:, 0]]).sum(1) < 0
    idx[t] = idx[t][:, ::-1]
    s.ekle("teker", f"m_{ad}", poz, nor, uv, idx)
    s.alt_dugum(ad, konum, f"m_{ad}")


def teker_doku(n=256):
    im = Image.new("RGB", (n, n), (24, 24, 25))
    c = ImageDraw.Draw(im)
    c.ellipse([n * .17, n * .17, n * .83, n * .83], fill=(120, 122, 125))
    c.ellipse([n * .21, n * .21, n * .79, n * .79], fill=(70, 72, 74))
    for k in range(8):
        a = k * np.pi / 4
        x, y = n * (.5 + .20 * np.cos(a)), n * (.5 + .20 * np.sin(a))
        c.ellipse([x - 11, y - 11, x + 11, y + 11], fill=(22, 22, 22))
    c.ellipse([n * .38, n * .38, n * .62, n * .62], fill=(150, 152, 155))
    return im


def isik(s, a, on_y, arka_y, zo, za, x=.78, b=(.34, .16), ab=(.16, .34), tavan=None):
    """Far, stop ve sinyal kutucuklari. Adlar mod tarafindan aranir."""
    W = a["gen"] / 2
    for y in (1, -1):
        kup(s, "far", "ISIK_FAR", (y * W * x, on_y, zo), (b[0], b[1], .03))
        kup(s, "stop", "ISIK_STOP", (y * W * (x + .07), arka_y, za), (ab[0], ab[1], .03))
        t = "SOL" if y > 0 else "SAG"
        kup(s, "sinyal_" + t.lower(), "ISIK_SINYAL_" + t, (y * W * (x + .13), on_y, zo - .005), (.09, b[1], .04))
        kup(s, "sinyal_" + t.lower(), "ISIK_SINYAL_" + t, (y * W * (x + .07), arka_y - ab[1] * .72, za), (ab[0], .10, .03))
    if tavan:
        yk, z = tavan
        for x_ in (-.8, -.4, 0, .4, .8):
            kup(s, "far", "ISIK_TEPE", (x_ * W, yk, z), (.12, .06, .06))


def sahne(ad, boya_im, har):
    s = Sahne(ad)
    s.doku("kaplama.dds", doku.dds(boya_im)), s.doku("kaplama_map.dds", doku.dds(har))
    s.doku("nm.dds", doku.dds(doku.duz((127, 127, 255)))), s.doku("teker.dds", doku.dds(teker_doku()))
    for r, v in (("beyaz", (235, 238, 240)), ("kirmizi", (190, 16, 14)), ("turuncu", (225, 120, 20)), ("siyah", (26, 26, 28))):
        s.doku(r + ".dds", doku.dds(doku.duz(v)))
    s.malzeme("govde", "ksPerPixelMultiMap", {0: ("txDiffuse", "kaplama.dds"), 1: ("txNormal", "nm.dds"), 2: ("txMaps", "kaplama_map.dds"), 3: ("txDetail", "beyaz.dds")},
              dict(ksAmbient=.42, ksDiffuse=.40, ksSpecular=.5, ksSpecularEXP=160, fresnelC=.05, fresnelEXP=3.2, fresnelMaxLevel=.55, nmObjectSpace=0, isAdditive=0, useDetail=0, detailUVMultiplier=0, shadowBiasMult=0))
    s.malzeme("teker", "ksPerPixel", {0: ("txDiffuse", "teker.dds")}, dict(ksAmbient=.4, ksDiffuse=.35, ksSpecular=.1))
    s.malzeme("siyah", "ksPerPixel", {0: ("txDiffuse", "siyah.dds")}, dict(ksAmbient=.4, ksDiffuse=.35, ksSpecular=.1))
    for m, d in (("far", "beyaz"), ("stop", "kirmizi"), ("sinyal_sol", "turuncu"), ("sinyal_sag", "turuncu")):
        s.malzeme(m, "ksPerPixel", {0: ("txDiffuse", d + ".dds")}, dict(ksAmbient=.45, ksDiffuse=.4, ksSpecular=.6, ksSpecularEXP=90))
    return s


# --- araclar ---------------------------------------------------------------------------------
SIYAH, CAMSI = (24, 25, 27), (14, 17, 20)


def tampon_izgara(b, a, y0, y1, w=.5):
    b.yuz(0, -1, 1, 0, y0 * .95, SIYAH, (60, 60, 10))
    b.yuz(0, -w, w, y0, y1, (34, 36, 38), (90, 120, 30), 8)
    for k in np.linspace(y0 + .03, y1 - .03, 5):
        b.yuz(0, -w + .04, w - .04, k - .008, k + .008, (120, 124, 128))
    b.yuz(0, -.24, .24, y0 * .5, y0 * .5 + .13, (232, 234, 236), yuv=3), b.yuz(1, -.24, .24, .62, .75, (232, 234, 236), yuv=3)


def minibus(renk, serit, panel):
    a = dict(boy=5.9, gen=2.02, yuk=2.75)
    b = Boya(a, renk, SIYAH)
    b.yan(-2.95, 2.95, 0, .46, SIYAH, (50, 60, 10))
    if panel:
        b.cam(1.02, 2.0, 1.28, 1.98)
        b.yan(-2.8, .75, 1.95, 1.98, tuple(int(q * .7) for q in renk))
    else:
        for z0, z1 in ((1.02, 2.0), (-.25, .85), (-1.5, -.4), (-2.75, -1.65)):
            b.cam(z0, z1, 1.28, 2.02)
    if serit:
        b.yan(-2.95, 2.4, .98, 1.12, serit)
        b.yan(-2.95, 2.4, .90, .94, serit)
    for z in (.92, -.33, 2.08):
        b.yan(z - .012, z + .012, .5, 2.1, tuple(int(q * .55) for q in renk))
    b.yan(-2.2, .7, .86, .88, tuple(int(q * .6) for q in renk))
    b.yuz(0, -.86, .86, 1.30, 2.12, CAMSI, (255, 245, 235), 16), b.yuz(1, -.8, .8, 1.36, 2.1, CAMSI, (255, 245, 235), 14)
    b.yuz(1, -.01, .01, .5, 2.3, (60, 60, 60)), b.yuz(1, -1, 1, 0, .5, SIYAH, (50, 60, 10))
    tampon_izgara(b, a, .52, .78, .46)
    if panel:
        b.yazi(panel, -1.0, 1.5, .34, (240, 240, 240) if sum(renk) < 380 else (30, 60, 120))
    elif serit:
        b.yuz_yazi(0, "SAHİL - MERKEZ", 2.42, .15, (30, 30, 30))
    b.kemer(1.98, .35), b.kemer(-1.72, .35)
    s = sahne("minibus", *b.bitir())
    govde(s, a, [(2.95, .42, .80, .88, .10), (2.88, .30, 1.02, .97, .12), (2.35, .28, 1.22, 1.0, .12), (2.12, .28, 1.32, 1.0, .12), (1.45, .28, 2.22, 1.0, .18), (1.15, .28, 2.52, .99, .24), (.6, .28, 2.66, .99, .26), (-2.8, .28, 2.66, .99, .24), (-2.95, .34, 2.56, .96, .24)])
    for x in (.90, -.90):
        teker(s, "WHEEL_%sF" % ("L" if x > 0 else "R"), (x, .35, 1.98), .35, .22), teker(s, "WHEEL_%sR" % ("L" if x > 0 else "R"), (x, .35, -1.72), .35, .22)
        kup(s, "siyah", "AYNA", (x * 1.22, 1.42, 1.75), (.18, .32, .10))
    isik(s, a, .90, 1.15, 2.90, -2.955, .76, (.36, .20), (.14, .5))
    return a, b, s


def otobus(renk, serit, yazi):
    a = dict(boy=12.0, gen=2.55, yuk=3.25)
    b = Boya(a, renk, SIYAH)
    b.yan(-6, 6, 0, .42, SIYAH, (50, 60, 10))
    b.yan(-5.85, 5.8, 1.25, 2.55, CAMSI, (255, 245, 235), 10)
    for z in np.arange(-4.6, 5.4, 1.42):
        b.yan(z - .03, z + .03, 1.25, 2.55, (34, 36, 38))
    b.yan(-6, 6, .80, 1.08, serit)
    for z in (4.9, .1, -3.4):
        b.yan(z - .62, z + .62, .34, 2.6, (30, 32, 34), (200, 200, 150), 8, (1,))
        for q in (-.31, .31):
            b.yan(z + q - .26, z + q + .26, .48, 2.5, (46, 56, 64), (255, 245, 235), 6, (1,))
    b.yazi(yazi, -1.4, 2.88, .30, (245, 245, 245) if sum(renk) < 380 else serit)
    b.yuz(0, -.94, .94, 1.0, 2.58, CAMSI, (255, 245, 235), 18), b.yuz(1, -.82, .82, 1.7, 2.6, CAMSI, (255, 245, 235), 12)
    b.yuz(0, -.72, .72, 2.68, 3.02, (12, 12, 12)), b.yuz_yazi(0, "34B  " + yazi.upper(), 2.84, .24, (255, 150, 30))
    b.yuz(1, -.5, .5, .75, 1.45, (40, 42, 44), (70, 90, 20), 6), b.yuz(1, -1, 1, 0, .42, SIYAH, (50, 60, 10))
    tampon_izgara(b, a, .44, .70, .4)
    b.kemer(3.35, .48), b.kemer(-2.9, .48)
    s = sahne("otobus", *b.bitir())
    govde(s, a, [(6, .40, 2.95, 1.18, .16), (5.9, .30, 3.08, 1.255, .16), (5.5, .28, 3.15, 1.275, .16), (-5.8, .28, 3.15, 1.275, .16), (-6, .36, 3.05, 1.22, .16)])
    kup(s, "siyah", "KLIMA", (0, 3.22, -1.5), (1.9, .22, 3.4))
    for x in (1.13, -1.13):
        y = "L" if x > 0 else "R"
        teker(s, f"WHEEL_{y}F", (x, .48, 3.35), .48, .30), teker(s, f"WHEEL_{y}R", (x * .90, .48, -2.9), .48, .27, True)
        kup(s, "siyah", "AYNA", (x * 1.27, 2.35, 5.95), (.16, .42, .12))
    isik(s, a, .78, 1.15, 5.99, -6.01, .76, (.42, .20), (.16, .5))
    return a, b, s


def kabin(b, a, renk, zt):
    b.yan(zt - 1.15, zt - .18, 1.70, 2.42, CAMSI, (255, 245, 235), 10)
    b.yan(zt - 2.4, zt, 0, .55, SIYAH, (50, 60, 10))
    b.yan(zt - 1.28, zt - 1.25, .6, 2.6, tuple(int(q * .5) for q in renk))
    b.yuz(0, -.92, .92, 1.62, 2.5, CAMSI, (255, 245, 235), 16)
    tampon_izgara(b, a, .62, 1.42, .62)


def kamyon(renk, kasa, yazi, yr):
    a = dict(boy=8.6, gen=2.5, yuk=3.6)
    b = Boya(a, renk, SIYAH)
    b.yan(-4.3, 2.25, 0, 3.6, kasa, (70, 70, 12)), b.yuz(1, -1, 1, 0, 3.6, kasa, (70, 70, 12))
    for z in np.arange(-4.1, 2.2, .52):
        b.yan(z - .012, z + .012, .95, 3.5, tuple(int(q * .86) for q in kasa))
    b.yazi(yazi, -1.0, 2.45, .72, yr)
    b.yuz(1, -.012, .012, 1, 3.5, (70, 70, 70)), b.yuz(1, -.5, -.47, 1, 3.5, (130, 130, 130)), b.yuz(1, .47, .5, 1, 3.5, (130, 130, 130))
    kabin(b, a, renk, 4.3)
    s = sahne("kamyon", *b.bitir())
    govde(s, a, [(4.3, .55, 1.6, 1.12, .12), (4.22, .45, 2.0, 1.20, .14), (4.02, .45, 2.55, 1.22, .16), (3.7, .45, 2.78, 1.22, .18), (2.45, .45, 2.82, 1.22, .16)], "GOVDE_KABIN")
    govde(s, a, [(2.25, .95, 3.55, 1.25, .04), (-4.3, .95, 3.55, 1.25, .04)], "GOVDE_KASA")
    kup(s, "siyah", "SASI", (0, .75, -1), (1.0, .34, 6.4)), kup(s, "siyah", "SASI", (0, .55, -4.22), (2.3, .16, .10))
    for x in (1.04, -1.04):
        y = "L" if x > 0 else "R"
        teker(s, f"WHEEL_{y}F", (x, .5, 3.2), .5, .28), teker(s, f"WHEEL_{y}R", (x * .92, .5, -2.4), .5, .26, True)
        kup(s, "siyah", "AYNA", (x * 1.35, 2.1, 3.95), (.2, .5, .12)), kup(s, "siyah", "DEPO", (x * .9, .62, .8), (.5, .5, 1.5))
    isik(s, a, .82, .78, 4.29, -4.31, .72, (.34, .22), (.4, .16), (2.80, 3.75))
    return a, b, s


def tir(renk, kasa, yazi, yr):
    a = dict(boy=16.2, gen=2.55, yuk=4.0)
    b = Boya(a, renk, SIYAH)
    b.yan(-8.1, 5.35, 0, 4, kasa, (60, 60, 10)), b.yuz(1, -1, 1, 0, 4, kasa, (70, 70, 12))
    b.yan(-8.1, 5.35, 1.16, 1.24, (170, 172, 174))
    for z in np.arange(-7.6, 5.3, 1.3):
        b.yan(z - .02, z + .02, 1.2, 3.95, tuple(int(q * .88) for q in kasa))
    b.yazi(yazi, -1.5, 2.65, 1.05, yr)
    b.yuz(1, -.012, .012, 1.2, 3.95, (70, 70, 70))
    for x in (-.55, .55):
        b.yuz(1, x - .02, x + .02, 1.2, 3.95, (130, 130, 130))
    for x in (-.9, .72):
        b.yuz(1, x, x + .18, 1.24, 1.36, (230, 60, 30))
    b.yan(5.7, 8.1, 0, 4, renk), kabin(b, a, renk, 8.1)
    b.yuz_yazi(0, "PADOK", 3.28, .26, (245, 245, 245) if sum(renk) < 380 else (40, 40, 44))
    s = sahne("tir", *b.bitir())
    govde(s, a, [(8.1, .55, 1.7, 1.14, .12), (8.02, .42, 2.3, 1.22, .14), (7.86, .42, 2.9, 1.24, .16), (7.4, .42, 3.55, 1.24, .22), (6.9, .42, 3.72, 1.24, .2), (5.75, .42, 3.76, 1.24, .14)], "GOVDE_KABIN")
    govde(s, a, [(5.3, 1.16, 3.98, 1.275, .03), (-8.1, 1.16, 3.98, 1.275, .03)], "GOVDE_DORSE")
    kup(s, "siyah", "SASI", (0, .95, -1.5), (1.0, .36, 13)), kup(s, "siyah", "SASI", (0, .55, -8.0), (2.35, .18, .12))
    for x in (1.06, -1.06):
        y = "L" if x > 0 else "R"
        teker(s, f"WHEEL_{y}F", (x, .52, 6.75), .52, .30)
        for k, z in enumerate((3.55, -4.1, -5.4, -6.7)):
            teker(s, f"WHEEL_{y}R{k or ''}", (x * (.94 if k == 0 else .98), .52, z), .52, .27 if k == 0 else .36, k == 0)
        kup(s, "siyah", "AYNA", (x * 1.36, 2.3, 7.8), (.22, .62, .14)), kup(s, "siyah", "DEPO", (x * .95, .72, 5.0), (.55, .62, 1.4))
        kup(s, "siyah", "ETEK", (x * 1.15, .78, -.6), (.04, .72, 5.2))
    isik(s, a, .85, .82, 8.09, -8.11, .74, (.36, .24), (.46, .16), (3.74, 7.3))
    return a, b, s


# (dosya, uretici, [kaplama secenekleri]) - marka yok, hepsi uydurma
FILO = [
    ("minibus", minibus, [((236, 238, 238), (20, 90, 170), None), ((232, 226, 208), (150, 30, 30), None)], 2900, "dizel", 3),
    ("panelvan", minibus, [((240, 240, 240), None, "KARGO HIZLI"), ((34, 52, 92), None, "Su Tesisat"), ((250, 196, 30), None, "gece kurye"), ((170, 172, 176), None, None)], 2400, "dizel", 4),
    ("otobus", otobus, [((196, 28, 34), (240, 240, 240), "Şehir Hattı"), ((238, 238, 236), (24, 120, 84), "Sahil Ekspres"), ((28, 64, 130), (250, 190, 40), "Gece Hattı")], 13000, "dizel", 2),
    ("kamyon", kamyon, [((210, 214, 218), (236, 236, 232), "NAKLİYE", (190, 40, 30)), ((30, 92, 168), (228, 230, 232), "Boğaz Gıda", (30, 92, 168)), ((236, 190, 40), (70, 74, 78), "HAFRİYAT", (236, 190, 40))], 9500, "dizel", 3),
    ("tir", tir, [((24, 26, 30), (236, 237, 238), "PADOK LOJİSTİK", (28, 30, 36)), ((186, 24, 30), (40, 44, 52), "KUZEY HATTI", (236, 238, 240)), ((238, 238, 238), (26, 96, 80), "taze meyve", (250, 226, 120))], 24000, "dizel", 3),
]


def uret(kl):
    os.makedirs(kl, exist_ok=True)
    kat = []
    for ad, f, boyalar, kutle, ses, agirlik in FILO:
        for k, p in enumerate(boyalar):
            if ad == "panelvan" and p[2] is None:
                p = (p[0], None, " ")
            a, b, s = f(*p)
            if k == 0:
                n, u = s.yaz(f"{kl}/{ad}.kn5")
                print(ad, "ag", n, "ucgen", u)
            else:
                open(f"{kl}/{ad}_{k}.dds", "wb").write(doku.dds(b.bitir()[0]))
        kat.append(dict(id=ad, boy=a["boy"], gen=a["gen"], yuk=a["yuk"], kutle=kutle, ses=ses, agirlik=agirlik, kaplama=len(boyalar) - 1))
    with open(f"{kl}/../filo.lua", "w", encoding="utf8", newline="\n") as d:
        d.write("-- uretim/arac.py tarafindan olusturuldu\nreturn {\n" + ",\n".join("  { " + ", ".join(f"{k} = {json.dumps(v)}" for k, v in q.items()) + " }" for q in kat) + "\n}\n")
    return kat


if __name__ == "__main__":
    uret(sys.argv[1])
