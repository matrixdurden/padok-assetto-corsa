"""Padok Cevre Yolu: tamami yordamsal, bogaz uzerinden kopru + altindan tunelle donen kapali sehir otoyolu.

Koordinat: x dogu, z kuzey, y yukari. Arac +Z'ye bakarken solu +X'tir; sag = (-fz, 0, fx).
d = eksenden uzaklik (m), artisi saga. Oyuncunun yonu d>0 tarafidir.
"""
import json
import os
import struct
import sys
import zlib

import numpy as np
from PIL import Image, ImageDraw

import doku
from kn5 import Sahne

ADIM = 4.0
YARI = 18.9            # dis bariyerin ic yuzu
SERITLER = [doku.SERIT0 + doku.SERIT_G * (k + 0.5) for k in range(4)]
GABARI = 7.2           # tunel ic yuksekligi
Z = np.random.default_rng(2026)

NOKTA = np.array([
    (-1500, 1250), (-900, 1120), (-450, 1100), (0, 1100), (450, 1100), (900, 1120), (1500, 1330), (2150, 1180), (2650, 650), (2480, -80), (2760, -720),
    (2350, -1330), (1600, -1520), (950, -1330), (400, -1290), (0, -1290), (-400, -1290), (-950, -1300), (-1500, -1060), (-2100, -1310),
    (-2720, -900), (-2500, -200), (-2800, 450), (-2300, 1040)], float)


# --- eksen ------------------------------------------------------------------
def yumusat(a, sigma):
    """Kapali egride gauss suzgeci (a: n x k, esit aralikli)."""
    n = len(a)
    f = np.fft.fftfreq(n)
    return np.real(np.fft.ifft(np.fft.fft(a, axis=0) * np.exp(-2 * (np.pi * f * sigma) ** 2)[:, None], axis=0))


def ornekle(p, adim):
    kapali = np.vstack([p, p[:1]])
    u = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(kapali, axis=0), axis=1))])
    n = int(round(u[-1] / adim))
    t = np.linspace(0, u[-1], n, endpoint=False)
    return np.stack([np.interp(t, u, kapali[:, k]) for k in range(p.shape[1])], 1), u[-1]


def eksen():
    p, _ = ornekle(NOKTA, ADIM)
    p = yumusat(p, 210 / ADIM)
    for _ in range(3):
        p, boy = ornekle(p, ADIM)
    n = len(p)
    s = np.arange(n) * boy / n
    kopru = s[np.argmin(np.abs(p[:, 0]) + 1e6 * (p[:, 1] < 0))]
    tunel = s[np.argmin(np.abs(p[:, 0]) + 1e6 * (p[:, 1] > 0))]
    # dusey profil: (s, zemin kotu, yol kotu)
    anahtar = [(kopru - 1500, 17, 17), (kopru - 760, 36, 36), (kopru - 450, 44, 45), (kopru, 44, 47.5), (kopru + 450, 44, 45), (kopru + 760, 36, 36),
               (kopru + 1500, 18, 18), (kopru + 2100, 27, 27), (kopru + 2700, 14, 14), (kopru + 3400, 20, 20),
               (tunel - 1500, 13, 13), (tunel - 1270, 12, 11), (tunel - 420, 12, -19), (tunel, 12, -20.5), (tunel + 420, 12, -19), (tunel + 1270, 12, 11),
               (tunel + 1500, 13, 13), (tunel + 2200, 24, 24), (tunel + 2900, 15, 15), (tunel + 3600, 26, 26)]
    k = np.array(sorted((a % boy, b, c) for a, b, c in anahtar))
    k = np.vstack([k[-1] - [boy, 0, 0], k, k[0] + [boy, 0, 0]])
    prof = np.stack([np.interp(s, k[:, 0], k[:, j]) for j in (1, 2)], 1)
    prof = yumusat(prof, 95 / ADIM)
    P = np.stack([p[:, 0], prof[:, 1], p[:, 1]], 1)
    T = np.roll(P, -1, 0) - np.roll(P, 1, 0)
    F = T * [1, 0, 1]
    F /= np.linalg.norm(F, axis=1, keepdims=True)
    R = np.stack([-F[:, 2], np.zeros(n), F[:, 0]], 1)
    aci = np.unwrap(np.arctan2(F[:, 0], F[:, 2]))
    egri = np.gradient(aci, s)
    return dict(n=n, boy=boy, s=s, P=P, F=F, R=R, zemin=prof[:, 0], kopru=kopru, tunel=tunel, egri=egri,
                egim=(np.roll(P[:, 1], -1) - np.roll(P[:, 1], 1)) / (2 * boy / n))


E = eksen()
N, BOY, S, P, R, F = (E[k] for k in ("n", "boy", "s", "P", "R", "F"))


def daire(a, b):
    return (a - b + BOY / 2) % BOY - BOY / 2


KOPRU_YARI = 560.0
kopru_d = daire(S, E["kopru"])
KOPRU = np.abs(kopru_d) < KOPRU_YARI
DERIN = E["zemin"] - P[:, 1]
TUNEL = DERIN > GABARI + 2.0
YARMA = (DERIN > 1.0) & ~TUNEL


# --- arazi ------------------------------------------------------------------
_g1, _g2 = doku.gurultu(512, 5, 4, np.random.default_rng(8)), doku.gurultu(512, 12, 4, np.random.default_rng(9))


def _ornek(g, x, z, olcek):
    n = g.shape[0]
    u, v = (x / olcek) % 1 * n, (z / olcek) % 1 * n
    i, j = u.astype(int) % n, v.astype(int) % n
    fu, fv = u - np.floor(u), v - np.floor(v)
    a = g[i, j] * (1 - fu) + g[(i + 1) % n, j] * fu
    b = g[i, (j + 1) % n] * (1 - fu) + g[(i + 1) % n, (j + 1) % n] * fu
    return a * (1 - fv) + b * fv


def su_uzaklik(x, z):
    """Bogaz kiyisina isaretli uzaklik; negatif = suyun icinde."""
    orta = 55 * np.sin(z / 620.0) + 30 * np.sin(z / 240.0 + 1)
    yari = 395 + 45 * np.sin(z / 530.0 + 2)
    yari = yari + np.clip(np.abs(z) - 1900, 0, 4000) * 0.35
    return np.abs(x - orta) - yari


def en_yakin(x, z, adim=3):
    """Her nokta icin en yakin eksen dizini ve uzakligi."""
    q = P[::adim][:, [0, 2]]
    x, z = np.ravel(x), np.ravel(z)
    ind, uz = np.empty(len(x), int), np.empty(len(x))
    for a in range(0, len(x), 4000):
        d = (x[a:a + 4000, None] - q[None, :, 0]) ** 2 + (z[a:a + 4000, None] - q[None, :, 1]) ** 2
        k = d.argmin(1)
        ind[a:a + 4000], uz[a:a + 4000] = k * adim, np.sqrt(d[np.arange(len(k)), k])
    return ind, uz


def yukselti(x, z, ind=None, uz=None):
    x, z = np.asarray(x, float), np.asarray(z, float)
    if ind is None:
        ind, uz = en_yakin(x, z)
        ind, uz = ind.reshape(x.shape), uz.reshape(x.shape)
    r = np.hypot(x, z * 1.35)
    dag = np.clip((r - 2900) / 2300, 0, 1) ** 1.4
    dogal = 14 + 34 * _ornek(_g1, x, z, 5200) + 16 * (_ornek(_g2, x, z, 2300) - .5) + dag * (130 + 260 * _ornek(_g1, x + 900, z, 4100))
    # ekseni yumusat: en yakin dizin atladiginda basamak olmasin
    t = np.clip((uz - 34) / 330, 0, 1)
    t = t * t * (3 - 2 * t)
    h = (E["zemin"][ind] - 0.25) * (1 - t) + dogal * t
    k = np.clip(su_uzaklik(x, z) / 95, -1, 1)
    k = np.where(k < 0, k * .9, k)
    kiyi = np.where(k > 0, 1.4 + (h - 1.4) * np.clip(k, 0, 1) ** .55, 1.4 + k * 11)
    return np.where(k >= 1, h, kiyi)


# --- yardimcilar --------------------------------------------------------------
s3 = Sahne("padok_cevreyolu")
KATMAN = {}


def parca(i):
    return int(S[i % N] // 400)


def serit_ag(malz, ad, profil, secim=None, uv_boy=18.0, ters=False, uv_yatay=False, merkez=None, sag=None, dikey_uv=None, tekrar=1, **sec):
    """Kesiti (d, h, u) eksen boyunca surukler. `secim`: bool dizi; ad icinde {} varsa 400 m'lik parcalara boler."""
    M, Sg = (P if merkez is None else merkez), (R if sag is None else sag)
    prof = np.asarray(profil, float)
    vtur = round(BOY / uv_boy) / BOY
    par = np.array([parca(i) for i in range(N)])
    for p in np.unique(par):
        ids = np.where(par == p)[0]
        if secim is not None:
            ids = ids[secim[ids]]
        if not len(ids):
            continue
        # ardisik obekler
        for ob in np.split(ids, np.where(np.diff(ids) > 1)[0] + 1):
            i = np.concatenate([ob, [ob[-1] + 1]])
            if secim is not None and not secim[(ob[-1] + 1) % N] and len(ob) < 2:
                continue
            m, r = M[i % N], Sg[i % N]
            v = np.concatenate([S[ob], [S[ob[-1]] + BOY / N]]) * vtur
            for a, b in zip(prof[:-1], prof[1:]):
                if np.allclose(a[:2], b[:2]):
                    continue
                q0 = m + r * a[0] + [0, 1, 0] * np.array([1.0]) * a[1]
                q1 = m + r * b[0] + [0, 1, 0] * np.array([1.0]) * b[1]
                poz = np.stack([q0, q1], 1).reshape(-1, 3)
                ny, nd = (b[0] - a[0]), -(b[1] - a[1])
                boy = np.hypot(ny, nd)
                isr = -1 if ters else 1
                nor = np.repeat((r * nd + np.array([0, ny, 0])) / boy * isr, 2, 0)
                uv = np.stack([np.tile([a[2], b[2]], len(i)), np.repeat(v, 2)], 1)
                if uv_yatay:
                    uv = uv[:, ::-1]
                k = np.arange(len(i) - 1) * 2
                idx = np.stack([np.stack([k, k + 1, k + 2], 1), np.stack([k + 1, k + 3, k + 2], 1)], 1).reshape(-1, 3)
                s3.ekle(malz, ad.format(p), *yonle(poz, nor, uv, idx), **sec)


def yonle(poz, nor, uv, idx):
    """Ucgen sarimini normale uydurur."""
    a, b, c = poz[idx[:, 0]], poz[idx[:, 1]], poz[idx[:, 2]]
    t = np.einsum("ij,ij->i", np.cross(b - a, c - a), nor[idx[:, 0]]) < 0
    idx = idx.copy()
    idx[t] = idx[t][:, ::-1]
    return poz, nor, uv, idx


KUP = []
for e in range(3):
    for y in (-1, 1):
        n = np.zeros(3)
        n[e] = y
        u, w = [(2, 1), (0, 2), (0, 1)][e]
        k = []
        for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            q = np.zeros(3)
            q[e], q[u], q[w] = y, a, b
            k.append(q)
        KUP.append((n, np.array(k), e))


def kutu(malz, ad, merkez, boyut, ileri=(0, 0, 1), uv_m=4.0, yuzler=(0, 1, 2), uv_kaydir=(0, 0), uv_tam=False, **sec):
    """Merkezi ve (sag, yukari, ileri) boyutu verilen kutu."""
    f = np.asarray(ileri, float)
    f = f / np.linalg.norm(f)
    yk = np.array([0, 1.0, 0]) if abs(f[1]) < .9 else np.array([1.0, 0, 0])
    r = np.cross(f, yk)
    r /= np.linalg.norm(r)
    y = np.cross(r, f)
    B = np.stack([r, y, f])
    b = np.asarray(boyut, float) / 2
    poz, nor, uv, idx = [], [], [], []
    for n, k, e in KUP:
        if e not in yuzler:
            continue
        u, w = [(2, 1), (0, 2), (0, 1)][e]
        o = len(poz) * 4
        poz.append((k * b) @ B + merkez)
        nor.append(np.repeat((n @ B)[None], 4, 0))
        uv.append(np.stack([(k[:, u] + 1) / 2, (1 - k[:, w]) / 2], 1) if uv_tam
                  else np.stack([(k[:, u] + 1) * b[u] / uv_m + uv_kaydir[0], (1 - k[:, w]) * b[w] / uv_m + uv_kaydir[1]], 1))
        idx += [(o, o + 1, o + 2), (o, o + 2, o + 3)]
    s3.ekle(malz, ad, *yonle(np.concatenate(poz), np.concatenate(nor), np.concatenate(uv), np.array(idx)), **sec)


def boru(malz, ad, yol, r, kenar=6, uv_m=2.0, **sec):
    yol = np.asarray(yol, float)
    t = np.gradient(yol, axis=0)
    t /= np.linalg.norm(t, axis=1, keepdims=True)
    a = np.cross(t, [0, 1, 0])
    a /= np.maximum(np.linalg.norm(a, axis=1, keepdims=True), 1e-6)
    b = np.cross(a, t)
    q = np.linspace(0, 2 * np.pi, kenar + 1)
    nor = a[:, None] * np.cos(q)[None, :, None] + b[:, None] * np.sin(q)[None, :, None]
    poz = yol[:, None] + nor * r
    u = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(yol, axis=0), axis=1))]) / uv_m
    uv = np.stack([np.broadcast_to(q / 6.28, poz.shape[:2]), np.broadcast_to(u[:, None], poz.shape[:2])], -1)
    n, k = len(yol), kenar + 1
    i = (np.arange(n - 1)[:, None] * k + np.arange(kenar)).ravel()
    idx = np.concatenate([np.stack([i, i + 1, i + k], 1), np.stack([i + 1, i + k + 1, i + k], 1)])
    s3.ekle(malz, ad, *yonle(poz.reshape(-1, 3), nor.reshape(-1, 3), uv.reshape(-1, 2), idx), **sec)


def i_bul(s):
    return int(round((s % BOY) / (BOY / N))) % N


def nokta(i, d, h=0.0):
    return P[i % N] + R[i % N] * d + np.array([0, h, 0])


# --- malzemeler -----------------------------------------------------------------
def malzemeler():
    D, M = s3.doku, s3.malzeme
    a, anm = doku.asfalt_ayrinti()
    D("asfalt.dds", doku.dds(doku.asfalt()))
    D("asfalt_ayrinti.dds", doku.dds(a)), D("asfalt_ayrinti_nm.dds", doku.dds(anm))
    D("maske.dds", doku.dds(doku.duz((255, 0, 0))))
    b = doku.beton()
    D("beton.dds", doku.dds(b)), D("metal.dds", doku.dds(doku.metal()))
    D("zemin.dds", doku.dds(doku.zemin())), D("kent.dds", doku.dds(doku.kent_zemin())), D("kaya.dds", doku.dds(doku.kaya()))
    D("duz_nm.dds", doku.dds(doku.duz((127, 127, 255)))), D("beyaz.dds", doku.dds(doku.duz((255, 255, 255))))
    D("fayans.dds", doku.dds(fayans())), D("cati.dds", doku.dds(doku.cati())), D("su_nm.dds", doku.dds(doku.dalga()))
    D("su.dds", doku.dds(doku.duz((12, 26, 34)))), D("kirmizi.dds", doku.dds(doku.duz((150, 40, 34))))
    D("tabela.dds", doku.dds(doku.tabela_atlas())), D("reklam.dds", doku.dds(doku.reklam_atlas()))
    coklu = dict(txDiffuse=None)
    del coklu
    M("asfalt", "ksMultilayer_fresnel_nm", {0: ("txDiffuse", "asfalt.dds"), 1: ("txMask", "maske.dds"), 2: ("txDetailR", "asfalt_ayrinti.dds"),
      3: ("txDetailG", "asfalt_ayrinti.dds"), 4: ("txDetailB", "asfalt_ayrinti.dds"), 5: ("txDetailA", "asfalt_ayrinti.dds"), 21: ("txDetailNM", "asfalt_ayrinti_nm.dds")},
      dict(ksAmbient=.24, ksDiffuse=.22, ksSpecular=.12, ksSpecularEXP=14, multR=.45, multG=.45, multB=.45, multA=.45, magicMult=1.75,
           fresnelC=.0, fresnelEXP=4.5, fresnelMaxLevel=.35, tarmacSpecularMultiplier=1.0, detailNMMult=.45))
    for ad, t, sp in (("beton", "beton.dds", .06), ("zemin", "zemin.dds", 0), ("kent", "kent.dds", .02), ("kaya", "kaya.dds", .02), ("cati", "cati.dds", .02)):
        M(ad, "ksPerPixel", {0: ("txDiffuse", t)}, dict(ksAmbient=.4, ksDiffuse=.4, ksSpecular=sp, ksSpecularEXP=12))
    for ad, t, sp, fr in (("metal", "metal.dds", .5, .3), ("kopru_boya", "kirmizi.dds", .3, .12), ("fayans", "fayans.dds", .4, .2), ("tabela", "tabela.dds", .25, .08)):
        M(ad, "ksPerPixelReflection", {0: ("txDiffuse", t)}, dict(ksAmbient=.42, ksDiffuse=.42, ksSpecular=sp, ksSpecularEXP=60, fresnelC=.04, fresnelEXP=3, isAdditive=0, fresnelMaxLevel=fr))
    M("reklam", "ksPerPixel", {0: ("txDiffuse", "reklam.dds")}, dict(ksAmbient=.4, ksDiffuse=.35, ksSpecular=.05))
    for ad in ("lamba_isik", "tunel_isik", "kopru_isik", "reflektor", "ikaz_isik"):
        M(ad, "ksPerPixel", {0: ("txDiffuse", "beyaz.dds")}, dict(ksAmbient=.5, ksDiffuse=.3))
    M("su", "ksPerPixelMultiMap", {0: ("txDiffuse", "su.dds"), 1: ("txNormal", "su_nm.dds"), 2: ("txMaps", "beyaz.dds"), 3: ("txDetail", "beyaz.dds")},
      dict(ksAmbient=.3, ksDiffuse=.2, ksSpecular=.8, ksSpecularEXP=180, fresnelC=.05, fresnelEXP=5, fresnelMaxLevel=.8, nmObjectSpace=0, isAdditive=0, useDetail=0, detailUVMultiplier=0, shadowBiasMult=0))
    for t in range(6):
        g, e, h = doku.cephe(t)
        D(f"cephe{t}.dds", doku.dds(g)), D(f"cephe{t}_gece.dds", doku.dds(e)), D(f"cephe{t}_map.dds", doku.dds(h))
        yans = [.55, .5, .2, .2, .4, .35][t]
        M(f"cephe{t}", "ksPerPixelMultiMap_emissive", {0: ("txDiffuse", f"cephe{t}.dds"), 1: ("txNormal", "duz_nm.dds"), 2: ("txMaps", f"cephe{t}_map.dds"),
          3: ("txDetail", "beyaz.dds"), 21: ("txEmissive", f"cephe{t}_gece.dds")},
          dict(ksAmbient=.4, ksDiffuse=.38, ksSpecular=.35, ksSpecularEXP=120, fresnelC=.05, fresnelEXP=2.6, fresnelMaxLevel=yans, nmObjectSpace=0, isAdditive=0,
               useDetail=0, detailUVMultiplier=0, shadowBiasMult=0, damageZones=0, dirt=0, sunSpecular=0, sunSpecularEXP=0))
    at = Image.new("RGBA", (4096, 2048))
    for t in range(doku.AGAC_TUR):
        at.paste(doku.agac(t), (1024 * (t % 4), 1024 * (t // 4)))
    D("agac.dds", doku.dds(at, alfa=True))
    M("agac", "ksTree", {0: ("txDiffuse", "agac.dds")}, dict(ksAmbient=.5, ksDiffuse=.26, ksSpecular=0, ksAlphaRef=.4), alfa_test=1)


def fayans(n=512):
    g = np.ones((n, n, 3)) * (206, 204, 194) * (.93 + .14 * doku.gurultu(n, 4, 6)[..., None])
    for k in range(0, n, n // 8):
        g[k:k + 2] *= .7
        g[:, k:k + 2] *= .7
    g[int(n * .80):int(n * .88)] = (60, 110, 150)
    g[int(n * .88):] *= np.linspace(.9, .55, n - int(n * .88))[:, None, None]
    return g


# --- yol govdesi ------------------------------------------------------------------
def yol():
    u0 = lambda d: (abs(d) - .4) / doku.GENIS
    for y in (1, -1):
        serit_ag("asfalt", "1YOL_" + ("A" if y > 0 else "B") + "{}", [(y * .4, 0, 0), (y * (doku.SERIT0 + 7), 0, u0(doku.SERIT0 + 7)), (y * YARI, 0, 1)][::y], golge=0)
        # dis bariyer (New Jersey) ve arkasi; ustunde korkuluk
        d = YARI
        ic = [(d, 0), (d + .05, .08), (d + .22, .33), (d + .30, .95), (d + .50, .95), (d + .62, 0)]
        uz = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(np.array(ic), axis=0).T))]) / 4
        serit_ag("beton", "bariyer_dis_{}", [(y * a, h, 1 - u) for (a, h), u in zip(ic, uz)][::y], secim=~TUNEL, uv_yatay=True, uv_boy=6, ters=False)
        serit_ag("metal", "korkuluk_{}", [(y * (d + .36), 1.28, 0), (y * (d + .36), 1.40, .1), (y * (d + .44), 1.40, .2), (y * (d + .44), 1.28, .3), (y * (d + .36), 1.28, .4)][::y], secim=~TUNEL, uv_boy=4)
        # carpisma duvarlari: kalin, kapali kesit; yuzler disa (yola) bakar. Tek duzlem ya da
        # sirt sirta iki yuz arabayi tutmuyor (oyunda denendi). Gorunen bariyerden yuksek.
        serit_ag("beton", "1WALL_" + ("C" if y > 0 else "D") + "{}", [(y * a, h, u) for a, h, u in
                 ((d + .02, -.5, 0), (d + .02, 2.6, .5), (d + .6, 2.6, .6), (d + .6, -.5, 1))][::y], cizilir=0, golge=0)
        serit_ag("beton", "1WALL_" + ("E" if y > 0 else "F") + "{}", [(y * a, h, u) for a, h, u in
                 ((.05, -.5, 0), (.05, 1.6, .5), (.40, 1.6, .6), (.40, -.5, 1))][::y], cizilir=0, golge=0)
    orta = [(-.40, 0), (-.35, .08), (-.18, .33), (-.10, .95), (.10, .95), (.18, .33), (.35, .08), (.40, 0)]
    serit_ag("beton", "bariyer_orta_{}", [(d, h, 1 - abs(d)) for d, h in orta], uv_yatay=True, uv_boy=6)
    # bariyer reflektorleri
    for i in range(0, N, 4):
        for d in (.2, -.2, YARI + .24, -YARI - .24):
            if TUNEL[i] and abs(d) > 1:
                continue
            kutu("reflektor", f"reflektor_{parca(i)}", nokta(i, d, .72), (.09, .12, .03), F[i], golge=0)


def kenar():
    """Yolun iki yani: banket, sev, yarma duvari, tunel."""
    acik = ~KOPRU & ~TUNEL & ~YARMA
    dis = np.array([19.5, 23.0, 30.0, 40.0, 52.0, 66.0])
    for y in (1, -1):
        for tur, sec, ds in (("acik", acik, dis), ("yarma", YARMA, dis + [.7, 0, 0, 0, 0, 0]), ("ust", TUNEL, np.concatenate([[0], dis]))):
            ids = np.where(sec)[0]
            if not len(ids):
                continue
            for ob in np.split(ids, np.where(np.diff(ids) > 1)[0] + 1):
                i = np.concatenate([ob, [ob[-1] + 1]]) % N
                nk = P[i][:, None] + R[i][:, None] * (y * ds)[None, :, None]
                h = yukselti(nk[..., 0], nk[..., 2], np.repeat(i[:, None], len(ds), 1), np.repeat(ds[None], len(i), 0))
                if tur == "acik":
                    a = np.clip((ds - 19.5) / 34, 0, 1)
                    h = (P[i, 1][:, None] - .12) * (1 - a) + h * a
                h[:, -1] -= .9  # genis arazi aginin altina dal, dikis gorunmesin
                nk[..., 1] = h
                # fiziksel zemin (cim): duvari asan araba bosluga dusmesin
                agla("zemin", nk, ob, y, "1GRASS_kenar_{}", 14.0)
    # yarma duvarlari + tunel agizlari
    for y in (1, -1):
        for bas in np.arange(0, N, 1):
            if not (YARMA[bas] and bas % 2 == 0):
                continue
            i, j = bas, (bas + 2) % N
            if not (YARMA[j] or TUNEL[j] or YARMA[i]):
                continue
            t0, t1 = E["zemin"][i] + 1.0, E["zemin"][j] + 1.0
            a, b = nokta(i, y * (YARI + .62)), nokta(j, y * (YARI + .62))
            q = np.array([a, b, [b[0], t1, b[2]], [a[0], t0, a[2]]])
            n = -y * R[i]
            uv = np.array([[S[i] / 6, a[1] / 6], [S[i] / 6 + 8 / 6, b[1] / 6], [S[i] / 6 + 8 / 6, t1 / 6], [S[i] / 6, t0 / 6]])
            s3.ekle("beton", f"yarma_{parca(i)}", *yonle(q, np.repeat(n[None], 4, 0), uv, np.array([(0, 1, 2), (0, 2, 3)])))
            kutu("beton", f"yarma_{parca(i)}", (np.array([q[3], q[2]]).mean(0) + y * R[i] * .25), (.7, .5, np.linalg.norm(q[2] - q[3]) + .1), q[2] - q[3])
    w, g = YARI + .62, GABARI
    for y in (1, -1):  # iki ayri tup
        duvar = [(y * .40, .0), (y * .55, g - .9), (y * 1.6, g), (y * (w - 1.2), g), (y * w, g - 1.1), (y * w, 0)]
        uz = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(np.array(duvar), axis=0).T))])
        pr = [(a, h, 1 - h / 8.0) for (a, h), _ in zip(duvar, uz)]
        serit_ag("fayans", "tunel_duvar_{}", pr[:2][::y], secim=TUNEL, uv_yatay=True, uv_boy=8, ters=True)
        serit_ag("fayans", "tunel_duvar_{}", pr[4:][::y], secim=TUNEL, uv_yatay=True, uv_boy=8, ters=True)
        serit_ag("beton", "tunel_tavan_{}", [(a, h, a / 6) for a, h in duvar[1:5]][::y], secim=TUNEL, uv_boy=6, ters=True)
        serit_ag("beton", "tunel_kaldirim_{}", [(y * (YARI + .02), 0, 0), (y * (YARI + .02), .35, .1), (y * w, .35, .3)][::y], secim=TUNEL, uv_boy=6)
        for i in np.where(TUNEL)[0]:
            if i % 3 == 0:
                for d in (5.0, 14.0):
                    kutu("tunel_isik", f"tunel_isik_{parca(i)}", nokta(i, y * d, g - .10), (.35, .10, 5.2), P[(i + 1) % N] - P[i], golge=0)
            if i % 14 == 0:
                q = nokta(i, y * 10, g - .95)
                boru("metal", f"tunel_fan_{parca(i)}", [q - F[i] * 1.6, q + F[i] * 1.6], .55, 10)
    # agiz alinligi
    gec = np.where(TUNEL != np.roll(TUNEL, 1))[0]
    for i in gec:
        yon = -1 if TUNEL[i] else 1  # disa bakan yon
        ust = E["zemin"][i] + 2.2
        taban = P[i, 1] + GABARI - .05
        for d, gn in ((0, 2 * w + 9),):
            m = P[i] * [1, 0, 1] + [0, (ust + taban) / 2, 0] + F[i] * yon * .3
            kutu("beton", f"tunel_agiz_{parca(i)}", m, (gn, ust - taban, 1.2), F[i], uv_m=6)
        kutu("beton", f"tunel_agiz_{parca(i)}", P[i] * [1, 0, 1] + [0, P[i, 1] + GABARI / 2, 0] + F[i] * yon * .3, (1.1, GABARI, 1.2), F[i], uv_m=6)
        for q in range(-17, 18, 2):
            kutu("kopru_isik", f"tunel_agiz_isik_{parca(i)}", P[i] * [1, 0, 1] + R[i] * q + [0, taban + .6, 0] + F[i] * yon * .95, (1.5, .12, .08), F[i], golge=0)


def agla(malz, nk, ob, y, ad, uvm):
    n, k = nk.shape[:2]
    du, dv = np.gradient(nk, axis=0), np.gradient(nk, axis=1)
    nor = np.cross(du, dv)
    nor /= np.linalg.norm(nor, axis=-1, keepdims=True)
    nor[nor[..., 1] < 0] *= -1
    uv = np.stack([nk[..., 0], nk[..., 2]], -1) / uvm
    for bas in range(0, n - 1, 100):
        m = min(101, n - bas)
        i = (np.arange(m - 1)[:, None] * k + np.arange(k - 1)).ravel()
        idx = np.concatenate([np.stack([i, i + 1, i + k], 1), np.stack([i + 1, i + k + 1, i + k], 1)])
        dl = slice(bas, bas + m)
        s3.ekle(malz, ad.format(parca(ob[min(bas, len(ob) - 1)])), *yonle(nk[dl].reshape(-1, 3), nor[dl].reshape(-1, 3), uv[dl].reshape(-1, 2), idx), golge=0)


# --- kopru ------------------------------------------------------------------------
def kopru():
    ac = KOPRU
    serit_ag("metal", "kopru_tabla_{}", [(YARI + .62, 0, 0), (YARI + 2.4, -.2, .1), (YARI + 1.0, -2.6, .3), (0, -3.2, .8), (-YARI - 1.0, -2.6, 1.2), (-YARI - 2.4, -.2, 1.4), (-YARI - .62, 0, 1.5)],
             secim=ac, uv_boy=8, ters=False)
    k0 = i_bul(E["kopru"])
    ayak = 300.0
    tepe = P[k0, 1] + 88
    yan = YARI + 1.6
    for y in (-1, 1):
        i = i_bul(E["kopru"] + y * ayak)
        taban = -14.0
        for q in (-1, 1):
            alt, ust = nokta(i, q * (yan + 3.6)) * [1, 0, 1] + [0, taban, 0], nokta(i, q * (yan + .2)) * [1, 0, 1] + [0, tepe + 2, 0]
            say = 14
            for e in range(say):
                a, b = alt + (ust - alt) * e / say, alt + (ust - alt) * (e + 1) / say
                gn = 5.2 - 1.9 * e / say
                kutu("beton", "kopru_kule", (a + b) / 2, (gn, gn * 1.25, np.linalg.norm(b - a) + .05), b - a, uv_m=9, yuzler=(0, 1))
            kutu("ikaz_isik", "ikaz", ust + [0, 1.2, 0], (.9, 1.2, .9), golge=0)
            kutu("beton", "kopru_kule", nokta(i, q * (yan + 3.6)) * [1, 0, 1] + [0, 1.0, 0], (12, 5, 16), F[i], uv_m=9)
        for h, gn in ((P[i, 1] - 7, 5), (P[i, 1] + 34, 4), (tepe - 4, 5)):
            kutu("beton", "kopru_kule", P[i] * [1, 0, 1] + [0, h, 0], (2 * yan + 4, gn, 3.6), F[i], uv_m=9)
    # ana kablolar + askilar
    s = np.linspace(-KOPRU_YARI, KOPRU_YARI, 225)
    for q in (-1, 1):
        yol_, ask = [], []
        for a in s:
            i = i_bul(E["kopru"] + a)
            b = nokta(i, q * yan)
            if abs(a) <= ayak:
                h = P[k0, 1] + 5 + (tepe - P[k0, 1] - 5) * (a / ayak) ** 2
            else:
                t = (abs(a) - ayak) / (KOPRU_YARI - ayak)
                h = tepe + (b[1] + .5 - tepe) * t - 18 * t * (1 - t)
            yol_.append([b[0], h, b[2]])
            ask.append((i, b, h))
        boru("metal", "kopru_kablo", yol_, .42, 8)
        isik = np.array(yol_) + [0, .62, 0]
        for a in range(0, len(isik) - 1, 1):
            kutu("kopru_isik", "kopru_kablo_isik", (isik[a] + isik[a + 1]) / 2, (.16, .16, 1.7), isik[a + 1] - isik[a], yuzler=(0, 1), golge=0)
        for n, (i, b, h) in enumerate(ask):
            if n % 3 == 0 and h - b[1] > 2:
                boru("metal", "kopru_aski", [[b[0], b[1], b[2]], [b[0], h, b[2]]], .07, 4)
                kutu("kopru_isik", "kopru_aski_isik", b + [0, .5, 0], (.22, .5, .22), F[i], golge=0)


# --- lambalar, tabelalar ------------------------------------------------------------
def donanim():
    ara = int(round(44 / ADIM))
    for i in range(0, N, ara):
        if TUNEL[i] or DERIN[i] > 6:
            continue
        p = parca(i)
        y = 12.5
        a = nokta(i, 0, .9)
        boru("metal", f"direk_{p}", [a, a + [0, 5, 0], a + [0, y - .9, 0]], .13, 6)
        for q in (1, -1):
            kol = [nokta(i, 0, y - .6), nokta(i, q * 1.2, y - .05), nokta(i, q * 4.2, y + .35)]
            boru("metal", f"direk_{p}", kol, .06, 5)
            b = nokta(i, q * 4.9, y + .38)
            kutu("metal", f"direk_{p}", b, (1.5, .16, .42), F[i])
            kutu("lamba_isik", f"LAMBA_{p}", b - [0, .10, 0], (1.15, .05, .32), F[i], golge=0)
    # tabela kopruleri
    s = 420.0
    no = 0
    TAB = []
    while s < BOY - 200:
        i = i_bul(s)
        yakin = [abs(daire(S[i], E["kopru"])) < 640, abs(daire(S[i], E["tunel"])) < 1330]
        if any(yakin):
            s += 120
            continue
        p = parca(i)
        for y in (1, -1):
            for d in (1.0 * 0, YARI + 1.1):
                kutu("metal", f"tak_{p}", nokta(i, y * d, 4.1), (.36, 8.2, .36), F[i], uv_m=2)
            for h in (7.3, 8.1):
                kutu("metal", f"tak_{p}", nokta(i, y * (YARI + 1.1) / 2, h), (YARI + 1.1, .16, .16), F[i], uv_m=2)
            satir = no % 4
            for k in range(2):
                d = y * (5.2 + 8.4 * k)
                m = nokta(i, d, 7.7) - F[i] * y * .28
                kutu("metal", f"tak_{p}", m + F[i] * y * .05, (7.4, 3.55, .06), F[i], uv_m=2)
                tabela(m, -F[i] * y, 7.4, 3.6, (k * .5, satir * .25, .5, .25), f"tabela_{p}")
        no += 1
        TAB.append(s)
        s += 980
    for n, s in enumerate(np.arange(700, BOY, 640)):
        i = i_bul(s)
        if KOPRU[i] or DERIN[i] > -1.5 and (TUNEL[i] or YARMA[i]):
            continue
        y = 1 if n % 2 else -1
        a = nokta(i, y * 30)
        a[1] = P[i, 1]
        kutu("metal", f"pano_{parca(i)}", a + [0, 3.5, 0], (.8, 9, .8), F[i], uv_m=2)
        yn = -(F[i] * y) * .92 - R[i] * y * .38
        kutu("metal", f"pano_{parca(i)}", a + [0, 11, 0] - yn * .35, (16.6, 4.6, .5), yn, uv_m=2)
        tabela(a + [0, 11, 0], yn, 16, 4, (0, (n % 4) * .25, 1, .25), f"reklam_{parca(i)}", "reklam")


def tabela(m, bakis, g, h, uv, ad, malz="tabela"):
    f = bakis / np.linalg.norm(bakis)
    # tabelaya bakan icin sag: yuz normaline gore -R
    r = -np.array([-f[2], 0, f[0]])
    q = np.array([m - r * g / 2 + [0, h / 2, 0], m + r * g / 2 + [0, h / 2, 0], m + r * g / 2 - [0, h / 2, 0], m - r * g / 2 - [0, h / 2, 0]])
    u, v, a, b = uv
    s3.ekle(malz, ad, *yonle(q, np.repeat(f[None], 4, 0), np.array([[u, v], [u + a, v], [u + a, v + b], [u, v + b]]), np.array([(0, 1, 2), (0, 2, 3)])), golge=0)


# --- arazi, su, sehir -----------------------------------------------------------------
def arazi():
    adim = 26.0
    x, z = np.arange(-6100, 6101, adim), np.arange(-4700, 4701, adim)
    X, Zz = np.meshgrid(x, z, indexing="ij")
    ind, uz = en_yakin(X, Zz)
    ind, uz = ind.reshape(X.shape), uz.reshape(X.shape)
    H = yukselti(X, Zz, ind, uz)
    ustte = TUNEL[ind]
    nk = np.stack([X, H, Zz], -1)
    du, dv = np.gradient(nk, axis=0), np.gradient(nk, axis=1)
    nor = np.cross(dv, du)
    nor /= np.linalg.norm(nor, axis=-1, keepdims=True)
    kop = KOPRU[ind] & (su_uzaklik(X, Zz) < 130)
    yakin = (uz < 47) & ~kop
    sil = yakin[:-1, :-1] | yakin[1:, :-1] | yakin[:-1, 1:] | yakin[1:, 1:]
    derin = np.minimum.reduce([H[:-1, :-1], H[1:, :-1], H[:-1, 1:], H[1:, 1:]]) < -8.5
    sil |= derin
    sehir = (uz > 60) & (uz < 700) & (H > 3)
    B = 24
    for a in range(0, len(x) - 1, B):
        for b in range(0, len(z) - 1, B):
            for malz, uvm, mas in (("kent", 24.0, True), ("zemin", 30.0, False)):
                i, j = np.meshgrid(np.arange(a, min(a + B, len(x) - 1)), np.arange(b, min(b + B, len(z) - 1)), indexing="ij")
                i, j = i.ravel(), j.ravel()
                t = ~sil[i, j] & (sehir[i, j] == mas)
                i, j = i[t], j[t]
                if not len(i):
                    continue
                k = np.stack([i * len(z) + j, (i + 1) * len(z) + j, i * len(z) + j + 1, (i + 1) * len(z) + j + 1], 1)
                tek, ters = np.unique(k, return_inverse=True)
                ters = ters.reshape(-1, 4)
                idx = np.concatenate([ters[:, [0, 1, 2]], ters[:, [1, 3, 2]]])
                q = nk.reshape(-1, 3)[tek]
                s3.ekle(malz, f"arazi_{a // B}_{b // B}_{int(mas)}", *yonle(q, nor.reshape(-1, 3)[tek], q[:, [0, 2]] / uvm, idx), golge=0)
    # su
    g = np.arange(-6000, 6001, 250.0)
    for a in range(0, len(g) - 1, 12):
        for b in range(0, len(g) - 1, 12):
            gx, gz = np.meshgrid(g[a:a + 13], g[b:b + 13], indexing="ij")
            if (su_uzaklik(gx, gz) > 320).all():
                continue
            q = np.stack([gx, np.zeros_like(gx), gz], -1)
            n, k = gx.shape
            i = (np.arange(n - 1)[:, None] * k + np.arange(k - 1)).ravel()
            idx = np.concatenate([np.stack([i, i + 1, i + k], 1), np.stack([i + 1, i + k + 1, i + k], 1)])
            q = q.reshape(-1, 3)
            s3.ekle("su", f"su_{a // 12}_{b // 12}", *yonle(q, np.tile([0, 1.0, 0], (len(q), 1)), q[:, [0, 2]] / 12, idx), golge=0)


def bolge(x, z):
    """(yogunluk, en az kat, en cok kat, cephe turleri)"""
    m1, m2 = np.hypot(x - 1750, z + 500), np.hypot(x + 1550, z - 650)
    if m1 < 1250:
        return .95, 14, int(62 - 30 * m1 / 1250), (0, 0, 1, 1, 4, 5)
    if m2 < 900:
        return .9, 8, 30, (0, 4, 5, 2, 5)
    return .8, 4, 13, (2, 2, 3, 3, 5)


def sehir():
    dolu = set()
    say = 0
    for _ in range(26000):
        i = Z.integers(0, N)
        y = Z.choice([-1, 1])
        d = 46 + Z.exponential(190)
        if d > 1100:
            continue
        q = nokta(i, y * d)
        x, z = q[0], q[2]
        yog, a, b, turler = bolge(x, z)
        if Z.random() > yog:
            continue
        t = int(Z.choice(turler))
        hucre = [3.0, 3.2, 3.4, 3.3, 3.6, 3.0][t]
        kat = int(Z.integers(a, b + 1) * (1 if d > 90 else .62) * (Z.uniform(.55, 1)))
        kat = max(3, kat)
        gx, gz = (int(Z.integers(5, 10)) * hucre + (6 if kat > 25 else 0) for _ in range(2))
        gx, gz = round(gx / hucre) * hucre, round(gz / hucre) * hucre
        yc = np.hypot(gx, gz) / 2
        uzk = np.hypot(P[::4, 0] - x, P[::4, 2] - z)
        yk = uzk.min()
        if yk < yc + 25 or su_uzaklik(x, z) < 45 + yc:
            continue
        hc = {(int(x // 22) + p, int(z // 22) + r) for p in range(-1, 2 + (yc > 18)) for r in range(-1, 2 + (yc > 18))}
        if hc & dolu:
            continue
        dolu |= {(int(x // 22) + p, int(z // 22) + r) for p in range(0, 1 + (yc > 18)) for r in range(0, 1 + (yc > 18))}
        yon = F[i] + R[i] * Z.uniform(-.12, .12)
        taban = float(yukselti(np.array([x]), np.array([z]))[0]) - 3
        kh = 3.2
        h = kat * kh + 3
        kayd = (Z.integers(0, 16) / 16, Z.integers(0, 16) / 16)
        bina(t, x, taban, z, gx, h, gz, yon, hucre, kh, kayd, i)
        if kat > 28 and Z.random() < .7:
            o = Z.uniform(.5, .75)
            ek = int(kat * Z.uniform(.12, .3)) * kh
            bina(t, x, taban + h, z, round(gx * o / hucre) * hucre, ek, round(gz * o / hucre) * hucre, yon, hucre, kh, kayd, i)
            boru("metal", f"anten_{parca(i)}", [[x, taban + h + ek, z], [x, taban + h + ek + 18, z]], .25, 4)
            kutu("ikaz_isik", "ikaz", np.array([x, taban + h + ek + 18.4, z]), (1, 1, 1), golge=0)
        say += 1
    return say


def bina(t, x, y0, z, gx, h, gz, yon, hucre, kh, kayd, i):
    f = yon * [1, 0, 1]
    f = f / np.linalg.norm(f)
    r = np.array([-f[2], 0, f[0]])
    c = np.array([x, y0, z])
    ad = f"bina_{parca(i)}_{t}"
    for n, w, g, u in ((f, r, gx, gz), (-f, -r, gx, gz), (r, -f, gz, gx), (-r, f, gz, gx)):
        m = c + n * u / 2
        q = np.array([m - w * g / 2, m + w * g / 2, m + w * g / 2 + [0, h, 0], m - w * g / 2 + [0, h, 0]])
        uu, vv = g / hucre / 16, h / kh / 16
        uv = np.array([[0, vv], [uu, vv], [uu, 0], [0, 0]]) + kayd
        s3.ekle(f"cephe{t}", ad, *yonle(q, np.repeat(n[None], 4, 0), uv, np.array([(0, 1, 2), (0, 2, 3)])))
    kutu("cati", f"cati_{parca(i)}", c + [0, h + .25, 0], (gx + .5, .9, gz + .5), f, uv_m=8)
    if min(gx, gz) > 14:
        kutu("cati", f"cati_{parca(i)}", c + f * gz * .12 + [0, h + 1.8, 0], (gx * .3, 3, gz * .28), f, uv_m=8)


def cami(s, d):
    i = i_bul(s)
    m = nokta(i, d)
    y0 = float(yukselti(np.array([m[0]]), np.array([m[2]]))[0]) - 1
    f, r = F[i], R[i]
    b = m * [1, 0, 1]
    kutu("kent", "cami", b + [0, y0 + 8, 0], (38, 16, 38), f, uv_m=14)
    kutu("kent", "cami", b + [0, y0 + 19, 0], (25, 7, 25), f, uv_m=14)

    def kubbe(o, yc, k=20):
        a, e = np.linspace(0, 2 * np.pi, k + 1), np.linspace(0, np.pi / 2, 9)
        n = np.stack([np.cos(e)[:, None] * np.cos(a), np.broadcast_to(np.sin(e)[:, None], (9, k + 1)), np.cos(e)[:, None] * np.sin(a)], -1)
        j = (np.arange(8)[:, None] * (k + 1) + np.arange(k)).ravel()
        idx = np.concatenate([np.stack([j, j + 1, j + k + 1], 1), np.stack([j + 1, j + k + 2, j + k + 1], 1)])
        uv = np.stack(np.broadcast_arrays(a / 1.5, e[:, None]), -1)
        s3.ekle("metal", "cami", *yonle((o + n * yc).reshape(-1, 3), n.reshape(-1, 3), uv.reshape(-1, 2), idx))
    kubbe(b + [0, y0 + 22, 0], 12.5)
    for p in (-1, 1):
        for q in (-1, 1):
            kubbe(b + r * 14 * p + f * 14 * q + [0, y0 + 16, 0], 5, 12)
            t = b + r * 24 * p + f * 24 * q + [0, y0, 0]
            boru("kent", "cami", [t, t + [0, 30, 0], t + [0, 46, 0]], 1.5, 10, 6)
            for h in (30, 41):
                boru("kent", "cami", [t + [0, h, 0], t + [0, h + 1.3, 0]], 2.4, 10, 6)
                boru("kopru_isik", "cami_isik", [t + [0, h + 1.4, 0], t + [0, h + 1.6, 0]], 2.3, 10, golge=0)
            ky, yr = np.linspace(0, 12, 7), np.linspace(1.5, .05, 7)
            for a in range(6):
                boru("metal", "cami", [t + [0, 46 + ky[a], 0], t + [0, 46 + ky[a + 1], 0]], yr[a], 8)


def kule(x, z):
    """TV kulesi: ufuk cizgisine isaret noktasi."""
    y0 = float(yukselti(np.array([x]), np.array([z]))[0]) - 4
    c = np.array([x, y0, z])
    pr = [(0, 15), (30, 9), (90, 6.5), (150, 6), (158, 14), (176, 16), (186, 13), (192, 6), (240, 3), (290, 1.2), (330, .4)]
    for (a, ra), (b, rb) in zip(pr[:-1], pr[1:]):
        k = 20
        an = np.linspace(0, 2 * np.pi, k + 1)
        n = np.stack([np.cos(an), np.full(k + 1, (ra - rb) / (b - a)), np.sin(an)], 1)
        n /= np.linalg.norm(n, axis=1, keepdims=True)
        q = np.concatenate([c + np.stack([np.cos(an) * ra, np.full(k + 1, a), np.sin(an) * ra], 1), c + np.stack([np.cos(an) * rb, np.full(k + 1, b), np.sin(an) * rb], 1)])
        i = np.arange(k)
        idx = np.concatenate([np.stack([i, i + 1, i + k + 1], 1), np.stack([i + 1, i + k + 2, i + k + 1], 1)])
        uv = np.stack([np.tile(an / 3, 2), np.repeat([a / 20, b / 20], k + 1)], 1)
        s3.ekle("cephe0" if 150 <= a < 186 else "beton", "tv_kulesi", *yonle(q, np.concatenate([n, n]), uv, idx))
    for h, rr in ((158, 14.2), (176, 16.2), (192, 6.3), (240, 3.2)):
        an = np.linspace(0, 2 * np.pi, 33)
        boru("kopru_isik", "tv_kulesi_isik", c + np.stack([np.cos(an) * rr, np.full(33, h), np.sin(an) * rr], 1), .35, 5, golge=0)
    kutu("ikaz_isik", "ikaz", c + [0, 331, 0], (1.6, 2, 1.6), golge=0)


def agaclar():
    par = {}
    for _ in range(15000):
        i = Z.integers(0, N)
        if KOPRU[i] or (TUNEL[i] and Z.random() < .5):
            continue
        d = Z.choice([-1, 1]) * (24 + Z.exponential(34))
        q = nokta(i, d)
        if abs(d) > 46 and np.hypot(P[::6, 0] - q[0], P[::6, 2] - q[2]).min() < 24:
            continue
        if DERIN[i] > 1 and not TUNEL[i] and abs(d) < 26 or su_uzaklik(q[0], q[2]) < 25:
            continue
        par.setdefault(parca(i), []).append((q[0], q[2], i, abs(d)))
    n = 0
    for p, l in par.items():
        a = np.array(l)
        # `kenar` ile ayni yukseklik hesabi
        ii = a[:, 2].astype(int)
        h = yukselti(a[:, 0], a[:, 1], ii, a[:, 3])
        k = np.clip((a[:, 3] - 19.5) / 34, 0, 1)
        h = np.where(TUNEL[ii] | YARMA[ii], h, (P[ii, 1] - .12) * (1 - k) + h * k)
        boy = Z.uniform(6.5, 12, len(a))
        tur = Z.choice(8, len(a), p=[.16, .16, .14, .14, .14, .08, .09, .09])
        aci = Z.uniform(0, np.pi, len(a))
        poz, nor, uv, idx = [], [], [], []
        for q in range(3):
            dx, dz = np.cos(aci + q * np.pi / 3) * boy / 2, np.sin(aci + q * np.pi / 3) * boy / 2
            for sx, sy in ((-1, 0), (1, 0), (1, 1), (-1, 1)):
                poz.append(np.stack([a[:, 0] + dx * sx, h - .25 + sy * boy, a[:, 1] + dz * sx], 1))
                nor.append(np.stack([dz * 0 + .25 * sx * np.cos(aci), np.ones(len(a)), .25 * sx * np.sin(aci)], 1) / 1.03)
                uv.append(np.stack([(tur % 4 + (.5 + sx * .495)) / 4, (tur // 4 + .995 - sy * .99) / 2], 1))
        poz, nor, uv = (np.stack(v, 1).reshape(-1, g) for v, g in ((poz, 3), (nor, 3), (uv, 2)))
        o = np.arange(len(a))[:, None, None] * 12
        yz = np.array([(k + a, k + b, k + c) for k in (0, 4, 8) for a, b, c in ((0, 1, 2), (0, 2, 3), (0, 2, 1), (0, 3, 2))])
        s3.ekle("agac", f"agac_{p}", poz, nor, uv, (o + yz).reshape(-1, 3), lod=(0.0, 1600.0))
        n += len(a)
    return n


# --- AI cizgisi, harita, ayar -----------------------------------------------------------
def ai_yaz(yol, d, hiz=36.0, bas=0, son=None):
    q = P + R * d
    if son is not None:
        q = q[np.arange(bas, son) % N]
    n = len(q)
    uz = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))])
    with open(yol, "wb") as f:
        f.write(struct.pack("<4i", 7, n, 0, n))
        for k in range(n):
            f.write(struct.pack("<4fi", *q[k], uz[k], k))
        f.write(struct.pack("<i", n))
        for k in range(n):
            i = (bas + k) % N
            yc = min(9999.0, 1 / max(abs(E["egri"][i]), 1e-4))
            f.write(struct.pack("<18f", hiz, 1, 0, 0, yc, YARI - d, d - .4, 0, 1, 0, 1, 0, BOY / N, F[i, 0], 0, F[i, 2], 0, 0))
        f.write(struct.pack("<i", 0))


def haritalar(kl, harita_ad="Padok Çevre Yolu"):
    pay, en = 20.0, 1400.0
    x, z = P[:, 0], P[:, 2]
    olc = max((x.max() - x.min() + 2 * pay) / en, 1)
    g, y = int((x.max() - x.min() + 2 * pay) / olc) + 1, int((z.max() - z.min() + 2 * pay) / olc) + 1
    ss = 2
    q = np.stack([(x - x.min() + pay) / olc, (z - z.min() + pay) / olc], 1) * ss
    im = Image.new("RGBA", (g * ss, y * ss), (255, 255, 255, 0))
    c = ImageDraw.Draw(im)
    l = [tuple(a) for a in np.vstack([q, q[:2]])]
    c.line(l, fill=(0, 0, 0, 150), width=24, joint="curve")
    c.line(l, fill=(255, 255, 255, 255), width=15, joint="curve")
    im.resize((g, y), Image.LANCZOS).save(f"{kl}/map.png")
    with open(f"{kl}/data/map.ini", "w") as f:
        f.write(f"[PARAMETERS]\nWIDTH={x.max() - x.min() + 2 * pay:.3f}\nHEIGHT={z.max() - z.min() + 2 * pay:.3f}\nMARGIN=20\nSCALE_FACTOR={olc:.6f}\nMAX_SIZE=1600\n"
                f"X_OFFSET={pay - x.min():.3f}\nZ_OFFSET={pay - z.min():.3f}\nDRAWING_SIZE=10\n")
    b = im.copy()
    b.thumbnail((330, 330), Image.LANCZOS)
    cer = Image.new("RGBA", (355, 355), (0, 0, 0, 0))
    cer.paste(b, ((355 - b.width) // 2, (355 - b.height) // 2))
    cer.save(f"{kl}/ui/outline.png")


AYAR = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "ext_config.ini"), encoding="utf8").read


def veri_yaz(kl):
    # WALL burada TANIMLANMAZ: AC "1WALL..." meshlerini ancak yuzey listesinde eslesmezse
    # carpisma duvari sayar; KEY=WALL yazilirsa duvar surulebilir zemine donusur, araba icinden gecer.
    yz = []
    for k, (ad, sur, son, ek, sin) in enumerate([
            ("YOL", .99, 0, "IS_VALID_TRACK=1\nBLACK_FLAG_TIME=0\nDIRT_ADDITIVE=0", (0, 0, 0, 0)),
            ("GRASS", .6, .1, "IS_VALID_TRACK=0\nBLACK_FLAG_TIME=0\nDIRT_ADDITIVE=1", (.03, .5, .4, .6))]):
        yz.append(f"[SURFACE_{k}]\nKEY={ad}\nFRICTION={sur}\nDAMPING={son}\nWAV=\nWAV_PITCH=0\nFF_EFFECT=NULL\n{ek}\nSIN_HEIGHT={sin[0]}\nSIN_LENGTH={sin[1]}\nIS_PITLANE=0\n"
                  f"VIBRATION_GAIN={sin[2]}\nVIBRATION_LENGTH={sin[3]}\n")
    def yaz(a, t):
        os.makedirs(os.path.dirname(f"{kl}/{a}"), exist_ok=True)
        open(f"{kl}/{a}", "w", encoding="utf8", newline="\n").write(t)
    yaz("data/surfaces.ini", "[_SCRIPTING_PHYSICS]\nALLOW_NEW_MODE_SCRIPTS=1\n\n" + "\n".join(yz))
    yaz("data/lighting.ini", "[LIGHTING]\nSUN_PITCH_ANGLE=35\nSUN_HEADING_ANGLE=210\n")
    yaz("data/crew.ini", "[HEADER]\nSIDE=1\n")
    yaz("data/groove.ini", "[HEADER]\nGROOVES_NUMBER=0\n")
    yaz("data/audio_sources.ini", "")
    yaz("data/drs_zones.ini", "")
    yaz("data/sections.ini", "".join(f"[SECTION_{k}]\nIN={a / BOY % 1:.4f}\nOUT={b / BOY % 1:.4f}\nTEXT={t}\n\n" for k, (a, b, t) in enumerate([
        (E["kopru"] - 560, E["kopru"] + 560, "Asma Köprü"), (E["kopru"] + 1500, E["tunel"] - 1600, "Şehir Merkezi"), (E["tunel"] - 1000, E["tunel"] + 1000, "Boğaz Tüneli"),
        (E["tunel"] + 1600, E["kopru"] - 1200, "Batı Yakası")])))
    # kamera: yol boyunca, kopru ve tunelde eksen ustunde
    km, sn = [], np.arange(0, BOY, 420.0)
    for k, s in enumerate(sn):
        i = i_bul(s + 210)
        q = nokta(i, (0 if TUNEL[i] else 25 if not KOPRU[i] else 21.5) * (1 if k % 2 else -1), 5.8 if TUNEL[i] else 6.5)
        km.append(f"[CAMERA_{k}]\nNAME={k}\nPOSITION={q[0]:.2f} ,{q[1]:.2f} ,{q[2]:.2f}\nFORWARD={-F[i][0]:.4f} ,0 ,{-F[i][2]:.4f}\nUP=0 ,1 ,0\nMIN_FOV=8\nMAX_FOV=45\nIN_POINT={s / BOY:.5f}\n"
                  f"OUT_POINT={min(1, (s + 420) / BOY):.5f}\nSHADOW_SPLIT0=15\nSHADOW_SPLIT1=80\nSHADOW_SPLIT2=350\nNEAR_PLANE=0.5\nFAR_PLANE=8000\nMIN_EXPOSURE=0\nMAX_EXPOSURE=10000\nDOF_FACTOR=0\n"
                  "DOF_RANGE=10000\nDOF_FOCUS=0\nDOF_MANUAL=0\nSPLINE=\nSPLINE_ROTATION=0\nFOV_GAMMA=0.5\nSPLINE_ANIMATION_LENGTH=15\nIS_FIXED=0\n")
    yaz("data/cameras.ini", f"[HEADER]\nVERSION=3\nCAMERA_COUNT={len(km)}\nSET_NAME=Yol\n\n" + "\n".join(km))
    yaz("ui/ui_track.json", json.dumps({
        "name": "Padok Çevre Yolu", "description": "Boğazın iki yakasını asma köprü ve tünelle bağlayan, gidiş-dönüş dörder şeritli şehir otoyolu. Padok trafik modu için üretildi.",
        "tags": ["padok", "trafik", "otoyol", "gece"], "geotags": ["41.0", "29.0"], "country": "Turkey", "city": "Kurgusal", "length": str(int(BOY)), "width": "18", "pitboxes": "12", "run": "clockwise",
        "author": "Padok", "version": "1.0"}, ensure_ascii=False, indent=2))
    yaz("ui/tags.txt", "")
    yaz("extension/ext_config.ini", AYAR())
    # trafik modunun okudugu eksen: 8 m'de bir x, y, z + bayrak (1 tunel, 2 kopru)
    with open(f"{kl}/data/padok_yol.csv", "w", newline="\n") as f:
        f.write(f"# padok 1;{BOY:.3f};{';'.join(f'{d:.2f}' for d in SERITLER)};{YARI}\n")
        for i in range(0, N, 2):
            f.write("%.3f;%.3f;%.3f;%d\n" % (*P[i], TUNEL[i] + 2 * KOPRU[i]))


def dugumler():
    # izgara: 3 ve 4. serit, ana yon; cepler emniyet seridinde
    b = i_bul(E["tunel"] + 2350)
    for k in range(24):
        i = b - 2 * (k // 2) - 4
        s3.dugum(f"AC_START_{k}", nokta(i, SERITLER[2 + k % 2], .6), F[i % N])
    for k in range(12):
        i = b - 4 * k + 60
        s3.dugum(f"AC_PIT_{k}", nokta(i, YARI - 1.75, .6), F[i % N])
    s3.dugum("AC_HOTLAP_START_0", nokta(b - 60, SERITLER[2], .6), F[(b - 60) % N])
    for k in range(3):
        i = i_bul(S[(b + 80) % N] + BOY * k / 3)
        s3.dugum(f"AC_TIME_{k}_L", nokta(i, .45, .6), F[i])
        s3.dugum(f"AC_TIME_{k}_R", nokta(i, YARI - .1, .6), F[i])
    return b


def uret(kl):
    global P, R, F, KOPRU, TUNEL, YARMA, DERIN
    for a in ("data", "ui", "ai"):
        os.makedirs(f"{kl}/{a}", exist_ok=True)
    yc = 1 / np.abs(E["egri"]).max()
    print(f"uzunluk {BOY:.0f} m, en dar yaricap {yc:.0f} m, en dik %{np.abs(E['egim']).max() * 100:.1f}, tunel {TUNEL.sum() * ADIM:.0f} m, kopru {KOPRU.sum() * ADIM:.0f} m")
    malzemeler()
    yol(), kenar(), kopru(), donanim(), arazi()
    print("bina", sehir(), "agac", agaclar())
    cami(E["kopru"] + 1280, -150), cami(E["tunel"] + 2900, 170)
    kule(-1650, 60)
    b = dugumler()
    a, u = s3.yaz(f"{kl}/padok_cevreyolu.kn5")
    print("ag", a, "ucgen", u, "MB", round(os.path.getsize(f"{kl}/padok_cevreyolu.kn5") / 1e6, 1))
    # AI cizgisi tur kapisindan baslasin
    kay = (b + 80) % N
    ai_dondur(kl, kay)
    haritalar(kl)
    veri_yaz(kl)


def ai_dondur(kl, kay):
    ai_yaz(f"{kl}/ai/fast_lane.ai", SERITLER[2], bas=kay, son=kay + N)
    ai_yaz(f"{kl}/ai/pit_lane.ai", YARI - 1.75, 20, kay - 200, kay + 40)


if __name__ == "__main__":
    uret(sys.argv[1])
