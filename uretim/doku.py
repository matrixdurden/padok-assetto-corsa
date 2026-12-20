"""Yordamsal dokular. Hepsi burada uretilir, disaridan gorsel alinmaz."""
import io
import os
import struct

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

Z = np.random.default_rng(34)


def yazitipi(boy):
    for ad in ("bahnschrift.ttf", "arialbd.ttf", "DejaVuSans-Bold.ttf"):
        yol = os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts", ad)
        try:
            f = ImageFont.truetype(yol if os.path.exists(yol) else ad, boy)
            if "bahn" in ad:
                f.set_variation_by_axes([700, 100])
            return f
        except OSError:
            continue
    return ImageFont.load_default(boy)


def dds(im, alfa=False):
    """BC1/BC3 + tam mip zinciri."""
    if isinstance(im, np.ndarray):
        im = Image.fromarray(np.clip(im, 0, 255).astype("u1"))
    im = im.convert("RGBA" if alfa else "RGB").convert("RGBA")
    bic = "DXT5" if alfa else "DXT1"
    g, y = im.size
    sev, veri, bas = 0, [], None
    kapsama = (np.asarray(im)[..., 3] > 127).mean() if alfa else 0
    while True:
        k = im if sev == 0 else im.resize((max(1, g >> sev), max(1, y >> sev)), Image.BOX)
        if alfa and sev and 0.02 < kapsama < 0.98:
            # uzakta agac/cit yapraklari erimesin: alfa kapsamasini koru
            a = np.asarray(k).copy()
            es = np.quantile(a[..., 3], 1 - kapsama)
            a[..., 3] = np.clip(a[..., 3] * (128 / max(es, 20)), 0, 255)
            k = Image.fromarray(a)
        kg, ky = k.size
        tam = Image.new("RGBA", (max(4, kg), max(4, ky)))
        tam.paste(k.resize(tam.size) if tam.size != k.size else k)
        b = io.BytesIO()
        tam.save(b, "DDS", pixel_format=bic)
        b = b.getvalue()
        if bas is None:
            bas = bytearray(b[:128])
        veri.append(b[128:])
        sev += 1
        if kg == 1 and ky == 1:
            break
    blok = 16 if alfa else 8
    struct.pack_into("<I", bas, 8, 0x1 | 0x2 | 0x4 | 0x1000 | 0x20000 | 0x80000)
    struct.pack_into("<I", bas, 20, max(1, g // 4) * max(1, y // 4) * blok)
    struct.pack_into("<I", bas, 28, sev)
    struct.pack_into("<I", bas, 108, 0x1000 | 0x8 | 0x400000)
    return bytes(bas) + b"".join(veri)


def gurultu(n, olcek, oktav=4, z=Z):
    """Doseli (tileable) deger gurultusu, 0..1."""
    o, g, top = np.zeros((n, n)), 1.0, 0.0
    for k in range(oktav):
        m = max(2, olcek << k)
        if m > n:
            break
        a = z.random((m, m))
        t = np.linspace(0, m, n, endpoint=False)
        i = t.astype(int)
        f = t - i
        f = f * f * (3 - 2 * f)
        j = (i + 1) % m
        ust = a[i][:, i] * (1 - f) + a[i][:, j] * f
        alt = a[j][:, i] * (1 - f) + a[j][:, j] * f
        o += g * (ust * (1 - f[:, None]) + alt * f[:, None])
        top += g
        g *= 0.55
    return o / top


def normal_harita(y, guc=2.0):
    dx = (np.roll(y, -1, 1) - np.roll(y, 1, 1)) * guc
    dy = (np.roll(y, -1, 0) - np.roll(y, 1, 0)) * guc
    b = np.sqrt(dx * dx + dy * dy + 1)
    return np.stack([(-dx / b + 1) * 127.5, (-dy / b + 1) * 127.5, (1 / b) * 255], -1)


def renkle(g, a, b):
    return np.asarray(a, float) * (1 - g[..., None]) + np.asarray(b, float) * g[..., None]


# --- yol -------------------------------------------------------------------
GENIS = 18.5  # bir yonun kaplama genisligi (m): 0.4 .. 18.9
SERIT0, SERIT_G = 1.4, 3.5


def asfalt(n=2048, boy=18.0):
    g = gurultu(n, 4, 6)
    ince = Z.random((n, n))
    t = 58 + (g - 0.5) * 20 + (ince - 0.5) * 15
    x = (np.arange(n) + 0.5) / n * GENIS + 0.4  # merkezden uzaklik
    # teker izleri koyu ve parlak, serit ortasi yag izi
    for s in range(4):
        m = SERIT0 + SERIT_G * (s + 0.5)
        for d, k, gen in ((-0.85, 7, 0.32), (0.85, 7, 0.32), (0, 4, 0.25)):
            t -= k * np.exp(-((x - m - d) / gen) ** 2)[None] * (0.7 + 0.6 * g)
    t += np.where(x > SERIT0 + 4 * SERIT_G, 9, 0)[None]
    # boyuna ek derzi ve catlak yamasi
    for m in (SERIT0 + 2 * SERIT_G + 0.18,):
        t -= 14 * np.exp(-((x - m) / 0.02) ** 2)[None]
    im = np.repeat(t[..., None], 3, -1) * [1.0, 1.0, 1.03]
    boya = np.zeros((n, n))
    y = (np.arange(n) + 0.5) / n * boy
    for k in range(5):
        c = SERIT0 + SERIT_G * k
        gen = 0.10 if 0 < k < 4 else 0.13
        kol = np.clip((gen - np.abs(x - c)) / 0.012, 0, 1)
        sat = np.ones(n) if k in (0, 4) else ((y % 18.0) < 6.0).astype(float)
        boya = np.maximum(boya, sat[:, None] * kol[None])
    asin = np.clip(1.25 - 0.75 * gurultu(n, 24, 5) - 0.25 * ince, 0, 1)
    b = (boya * asin)[..., None]
    renk = np.where((x < SERIT0 + 0.3)[None, :, None], [214, 178, 70], [205, 205, 200])
    return im * (1 - b) + renk * b


def asfalt_ayrinti(n=1024):
    z = np.random.default_rng(5)
    h = np.zeros((n, n))
    tas = Image.new("L", (n, n), 60)
    c = ImageDraw.Draw(tas)
    for _ in range(26000):
        x, y, r = z.integers(0, n), z.integers(0, n), z.uniform(1.5, 4.6)
        p = int(z.uniform(90, 255))
        for dx in (0, -n, n):
            for dy in (0, -n, n):
                if -9 < x + dx < n + 9 and -9 < y + dy < n + 9:
                    c.ellipse([x + dx - r, y + dy - r * z.uniform(0.7, 1), x + dx + r, y + dy + r], fill=p)
    h = np.asarray(tas.filter(ImageFilter.GaussianBlur(0.8)), float) / 255
    return np.repeat((150 + (h - h.mean()) * 105)[..., None], 3, -1), normal_harita(h, 2.2)


def beton(n=1024):
    g, i = gurultu(n, 3, 6), Z.random((n, n))
    t = 142 + (g - 0.5) * 46 + (i - 0.5) * 9
    akinti = gurultu(n, 32, 3)[0]
    t -= (np.linspace(1, 0.1, n)[:, None]) * np.clip(akinti - 0.5, 0, 1)[None] * 90
    for k in range(0, n, n // 4):
        t[:, k:k + 4] *= 0.62
    return renkle(np.clip(t / 255, 0, 1), (0, 0, 0), (250, 246, 236))


def metal(n=256):
    g = gurultu(n, 4, 5)
    return renkle(g, (118, 122, 126), (160, 164, 167))


def duz(renk, n=16):
    return np.ones((n, n, 3)) * renk


def zemin(n=2048):
    a, b, i = gurultu(n, 5, 7), gurultu(n, 11, 6), Z.random((n, n))
    t = renkle(a, (46, 58, 27), (92, 96, 52))
    top = np.clip((b - 0.56) * 7, 0, 1)[..., None]
    t = t * (1 - top) + renkle(a, (98, 82, 60), (126, 108, 82)) * top
    return t * (0.72 + 0.56 * i[..., None])


def kent_zemin(n=1024):
    a, i = gurultu(n, 4, 6), Z.random((n, n))
    t = renkle(a, (70, 70, 68), (112, 109, 103)) * (0.9 + 0.2 * i[..., None])
    for k in range(0, n, n // 8):
        t[k:k + 3] *= 0.7
        t[:, k:k + 3] *= 0.7
    return t


def kaya(n=1024):
    a, b = gurultu(n, 4, 8), gurultu(n, 16, 5)
    return renkle(np.clip(a * 0.7 + b * 0.5 - 0.1, 0, 1), (66, 58, 48), (150, 138, 118))


# --- cepheler: 16 sutun x 16 kat ------------------------------------------
def cephe(tur, n=1024):
    """(gunduz, gece, harita) dondurur; gece yalniz yanan pencereleri tasir."""
    z = np.random.default_rng(100 + tur)
    h = n // 16
    g, ek, har = np.zeros((n, n, 3)), np.zeros((n, n, 3)), np.zeros((n, n, 3))
    doku = gurultu(n, 6, 5, z)
    duvar = [(52, 66, 80), (38, 40, 44), (196, 182, 156), (168, 112, 84), (204, 204, 198), (150, 152, 150)][tur]
    cam = [(42, 70, 96), (30, 36, 42), (48, 58, 68), (44, 52, 60), (50, 66, 80), (60, 78, 92)][tur]
    g[:] = np.asarray(duvar) * (0.86 + 0.28 * doku[..., None])
    har[:] = (30, 60, 10)
    # (sol, sag, ust, alt) pencere paylari, hucre kesri
    pay = [(.03, .03, .04, .10), (.05, .05, .05, .08), (.22, .22, .24, .24), (.26, .26, .20, .28), (.0, .0, .30, .24), (.10, .10, .18, .22)][tur]
    sicak = [(255, 196, 120), (255, 214, 150), (255, 232, 196), (214, 232, 255), (255, 178, 92)]
    oran = [.34, .30, .38, .40, .42, .36][tur]
    for kat in range(16):
        katta = z.random() < 0.16 and tur in (0, 1, 4, 5)  # bazi ofis katlari boydan boya yanar
        for s in range(16):
            x0, x1 = int((s + pay[0]) * h), int((s + 1 - pay[1]) * h)
            y0, y1 = int((kat + pay[2]) * h), int((kat + 1 - pay[3]) * h)
            par = z.uniform(0.78, 1.2)
            dik = np.linspace(1.25, 0.8, y1 - y0)[:, None, None]
            g[y0:y1, x0:x1] = np.asarray(cam) * par * dik
            har[y0:y1, x0:x1] = (235, 225, 190)
            if tur in (2, 3):  # cerceve, perde, balkon
                g[y0:y0 + 2, x0:x1] = g[y1 - 2:y1, x0:x1] = 225
                g[y0:y1, x0:x0 + 2] = g[y0:y1, x1 - 2:x1] = 225
                g[y0:y1, (x0 + x1) // 2 - 1:(x0 + x1) // 2 + 1] = 215
                if z.random() < .5:
                    p = int((x1 - x0) * z.uniform(.15, .4))
                    g[y0 + 2:y1 - 2, x0 + 2:x0 + p] = (196, 190, 178)
                if s % 4 in (1, 2):
                    g[y1 + 2:y1 + 6, s * h:(s + 1) * h] *= 0.55
                    g[y1 + 6:(kat + 1) * h, s * h:(s + 1) * h] *= 0.9
            if katta or z.random() < oran:
                r = np.asarray(sicak[3 if katta else z.choice(5, p=[.3, .25, .25, .12, .08])], float)
                guc = z.uniform(.35, 1.0)
                ig = np.linspace(1.0, 0.45, y1 - y0)[:, None, None] * guc * r
                ek[y0:y1, x0:x1] = ig * (0.85 + 0.3 * doku[y0:y1, x0:x1, None])
                if tur in (2, 3):
                    ek[y0:y1, (x0 + x1) // 2 - 1:(x0 + x1) // 2 + 1] *= 0.2
                    if z.random() < .4:
                        ek[y0:y1, x0:x0 + (x1 - x0) // 3] *= 0.35
    if tur == 4:
        for s in range(0, 16, 2):
            g[:, s * h:s * h + 5] = np.asarray(duvar) * 0.9
            ek[:, s * h:s * h + 5] = 0
    return g, ek, har


def cati(n=256):
    return renkle(gurultu(n, 4, 5), (78, 76, 73), (120, 117, 112))


# --- agac ------------------------------------------------------------------
AGAC_TUR = 8  # 0-4 genis yaprakli, 5 servi, 6-7 cam


def agac(tur, n=1024):
    """Dal kumelerinden agac: her kume kendi icinde ustten aydinlik, altta golgeli."""
    z = np.random.default_rng(900 + tur)
    im = Image.new("RGBA", (n, n), (46, 58, 30, 0))
    c = ImageDraw.Draw(im)
    govde = (66, 54, 42, 255)

    def yapraklar(x, y, r, ton, adet, yassi=.8, boy=(2.0, 4.6)):
        a = z.uniform(0, 2 * np.pi, adet)
        q = np.sqrt(z.uniform(0, 1, adet)) * (1 + .25 * np.sin(a * 5 + z.uniform(0, 6)))
        px, py = x + r * q * np.cos(a), y + r * yassi * q * np.sin(a)
        sira = np.argsort(-py)  # alttakiler once
        for j in sira:
            k = .52 + .50 * (y + r * yassi - py[j]) / (2 * r * yassi) + .20 * (px[j] - n / 2) / n + z.uniform(-.16, .16)
            b = z.uniform(*boy) * n / 1024
            e = z.uniform(.45, 1)
            c.ellipse([px[j] - b, py[j] - b * e, px[j] + b, py[j] + b * e], fill=tuple(int(np.clip(v * k, 0, 255)) for v in ton) + (255,))

    if tur < 5:
        ton = [(104, 130, 62), (118, 130, 66), (90, 116, 62), (128, 132, 72), (100, 124, 56)][tur]
        gen, ust, alt = [(.40, .05, .66), (.34, .03, .70), (.44, .12, .68), (.30, .04, .72), (.38, .08, .60)][tur]
        c.polygon([(n * .484, n), (n * .516, n), (n * .503, n * (ust + .08)), (n * .497, n * (ust + .08))], fill=govde)
        kumeler = []
        for _ in range(34):
            t = z.uniform(0, 1)
            y = ust + .06 + (alt - ust - .10) * t
            w = gen * np.sin(np.pi * np.clip(.16 + .74 * t, 0, 1)) ** .8
            x = .5 + w * z.uniform(-1, 1) * .92
            kumeler.append((x, y, z.uniform(.050, .098)))
        for x, y, r in kumeler:  # dallar
            c.line([(n * .5, n * min(.80, y + .16)), (n * (.5 + (x - .5) * .5), n * (y + .07)), (n * x, n * y)], fill=govde, width=max(2, int(n * .005)), joint="curve")
        for x, y, r in sorted(kumeler, key=lambda q: -q[1]):
            m = .66 + .42 * (alt - y) / (alt - ust)
            yapraklar(n * x, n * y, n * r, [v * m for v in ton], int(520 * (r / .075) ** 2))
    elif tur == 5:  # servi
        c.rectangle([n * .488, n * .9, n * .512, n], fill=govde)
        for t in np.linspace(1, 0, 46):
            w = .085 * np.sin(np.pi * min(1, t * .90 + .06)) ** .6
            for s in (-1, 1, 0):
                yapraklar(n * (.5 + s * w * .55 + z.uniform(-.008, .008)), n * (.03 + .90 * t), n * max(.012, w * .62), (68, 94, 54), 90, 1.5, (1.6, 3.4))
    else:  # cam: kat kat dallar
        c.polygon([(n * .484, n), (n * .516, n), (n * .503, n * .06), (n * .497, n * .06)], fill=govde)
        ton = [(70, 96, 58), (80, 104, 66)][tur - 6]
        for t in np.linspace(1, 0, 24):
            w = (.04 + .22 * t) * z.uniform(.8, 1.1)
            y = .05 + .80 * t
            for s in (-1, 1):
                for u in np.linspace(.15, 1, 6):
                    yapraklar(n * (.5 + s * w * u), n * (y + .045 * u * u + z.uniform(-.006, .006)), n * (.030 - .012 * u + .010 * t), ton, 85, .62, (1.5, 3.4))
    return im


# --- tabelalar ------------------------------------------------------------
def ok(c, x, y, b, renk):
    c.polygon([(x - b * .16, y - b), (x + b * .16, y - b), (x + b * .16, y), (x + b * .5, y), (x, y + b * .6), (x - b * .5, y), (x - b * .16, y)], fill=renk)


TABELA = [
    [("Asma Köprü", "Karşı Yaka", 0), ("Şehir Merkezi", "Sahil Yolu", 1)],
    [("Boğaz Tüneli", "Karşı Yaka", 0), ("Sanayi", "Liman", 1)],
    [("Çevre Yolu", "Kuzey", 0), ("Üniversite", "Hastane", 1)],
    [("Çevre Yolu", "Güney", 0), ("Havalimanı", "Otogar", 1)],
]


def tabela_atlas(n=2048):
    """4 satir, her satirda 2 levha."""
    im = Image.new("RGB", (n, n), (90, 94, 98))
    c = ImageDraw.Draw(im)
    h, w = n // 4, n // 2
    for r, satir in enumerate(TABELA):
        for k, (a, b, tur) in enumerate(satir):
            x, y = k * w, r * h
            zem = (0, 92, 58) if tur == 0 else (16, 62, 140)
            c.rectangle([x, y, x + w - 1, y + h - 1], fill=(120, 124, 128))
            c.rounded_rectangle([x + 10, y + 10, x + w - 11, y + h - 11], 34, fill=(240, 242, 240))
            c.rounded_rectangle([x + 20, y + 20, x + w - 21, y + h - 21], 26, fill=zem)
            c.text((x + 64, y + 60), a, font=yazitipi(118), fill=(250, 250, 250))
            c.text((x + 64, y + 210), b, font=yazitipi(84), fill=(236, 240, 238))
            for q in range(2):
                ok(c, x + w * (.36 + .34 * q), y + 400, 64, (250, 250, 250))
    return im


REKLAM = [("PADOK", "gece sürüşü başlasın", (18, 18, 26), (255, 92, 40)), ("ÇAY MOLASI", "12 km sonra", (150, 20, 26), (255, 240, 220)),
          ("YAVAŞLA", "sevdiklerin bekliyor", (240, 190, 20), (20, 20, 20)), ("Mavi Hat", "köprüden önce son sohbet", (12, 52, 110), (120, 220, 255))]


def reklam_atlas(n=1024):
    im = Image.new("RGB", (n, n))
    c = ImageDraw.Draw(im)
    h = n // 4
    for r, (a, b, zem, yaz) in enumerate(REKLAM):
        c.rectangle([0, r * h, n, (r + 1) * h], fill=zem)
        c.ellipse([n * .72, r * h - 60, n * 1.15, (r + 1) * h + 60], fill=tuple(min(255, int(q * 1.5 + 14)) for q in zem))
        c.text((50, r * h + 28), a, font=yazitipi(124), fill=yaz)
        c.text((56, r * h + 176), b, font=yazitipi(46), fill=yaz)
    return im


def dalga(n=512):
    return normal_harita(gurultu(n, 6, 6), 9.0)
