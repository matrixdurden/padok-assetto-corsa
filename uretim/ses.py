"""Trafik sesleri: hepsi sentez, ornek kayit yok. 44.1 kHz mono wav."""
import os
import sys
import wave

import numpy as np

H = 44100
Z = np.random.default_rng(71)


def yaz(yol, x, tepe=.85):
    x = x / np.abs(x).max() * tepe
    with wave.open(yol, "wb") as f:
        f.setnchannels(1), f.setsampwidth(2), f.setframerate(H)
        f.writeframes((x * 32767).astype("<i2").tobytes())


def bant(n, egri):
    """Dongusel gurultu: spektrumu `egri(f)` ile bicimlenir, basi sonu kusursuz birlesir."""
    f = np.fft.rfftfreq(n, 1 / H)
    s = egri(np.maximum(f, 1)) * np.exp(2j * np.pi * Z.random(len(f)))
    s[0] = 0
    x = np.fft.irfft(s, n)
    return x / x.std()


def tepe(f, m, q, g=1.0):
    return g * np.exp(-(np.log(f / m) * q) ** 2)


def motor(sn, ates, harm, egim, hisirti, titresim, zarf=None):
    """Ates frekansinin katlari + cevrim ici darbe gurultusu. `ates` tam sayi Hz: dongu dikissiz."""
    n = int(H * sn)
    t = np.arange(n) / H
    x = np.zeros(n)
    for k in range(1, harm * 2 + 1):
        f = ates * k / 2  # yarim katlar: silindir farklari
        g = (1 / (k / 2) ** egim) * (1 if k % 2 == 0 else .32) * Z.uniform(.7, 1.2)
        if zarf:
            g *= zarf(f)
        # tam sayi periyotlu yavas faz oynamasi
        faz = titresim * np.sin(2 * np.pi * t * Z.integers(1, 5) / sn + Z.uniform(0, 6.28))
        x += g * np.sin(2 * np.pi * round(f * sn) / sn * t + Z.uniform(0, 6.28) + faz)
    x /= x.std()
    dar = np.clip(np.sin(2 * np.pi * ates * t), 0, 1) ** 4
    return np.tanh((x + hisirti * bant(n, lambda f: tepe(f, 900, .8) + tepe(f, 2600, .9, .5)) * (.4 + dar)) * .55)


def korna(tonlar, sn, sertlik):
    n = int(H * sn)
    t = np.arange(n) / H
    x = np.zeros(n)
    for f in tonlar:
        for k in range(1, 15):
            x += np.sin(2 * np.pi * f * k * t + Z.uniform(0, 6.28)) * np.exp(-abs(k - 4) / sertlik) * (1 + .03 * np.sin(2 * np.pi * 7 * t))
    z = np.clip(t / .015, 0, 1) * np.clip((sn - t) / .06, 0, 1)
    return np.tanh(x / x.std() * .7) * z


def uret(kl):
    os.makedirs(kl, exist_ok=True)
    n = H * 4
    yaz(f"{kl}/lastik.wav", bant(n, lambda f: tepe(f, 850, 1.1) + tepe(f, 190, 1.0, .55) + tepe(f, 3200, 1.2, .16)))
    yaz(f"{kl}/lastik_agir.wav", bant(n, lambda f: tepe(f, 420, 1.0) + tepe(f, 95, 1.1, .9) + tepe(f, 1700, 1.2, .2)))
    yaz(f"{kl}/ruzgar.wav", bant(n, lambda f: tepe(f, 330, .55) + tepe(f, 1500, .7, .25)))
    yaz(f"{kl}/benzin.wav", motor(2, 84, 14, 1.05, .22, .25, lambda f: 1 + 1.2 * np.exp(-(np.log(f / 300) * 1.4) ** 2)))
    yaz(f"{kl}/dizel.wav", motor(2, 45, 26, .85, .55, .35, lambda f: 1 + 1.5 * np.exp(-(np.log(f / 160) * 1.3) ** 2)))
    yaz(f"{kl}/korna.wav", korna((405, 508), .75, 3.2))
    yaz(f"{kl}/korna_agir.wav", korna((148, 185, 222), 1.25, 4.0))
    # carpma: kisa metalik darbe
    m = int(H * .9)
    t = np.arange(m) / H
    x = bant(m, lambda f: tepe(f, 140, .8, 1.6) + tepe(f, 1300, .8)) * np.exp(-t * 11)
    for f in (212, 367, 611, 1034, 1490):
        x += 1.3 * np.sin(2 * np.pi * f * t) * np.exp(-t * Z.uniform(9, 22))
    yaz(f"{kl}/carpma.wav", np.tanh(x * 1.2))
    # puan tiki + yakin gecis
    m = int(H * .32)
    t = np.arange(m) / H
    yaz(f"{kl}/gecis.wav", (np.sin(2 * np.pi * 880 * t) + .6 * np.sin(2 * np.pi * 1320 * t)) * np.exp(-t * 16) * np.clip(t / .004, 0, 1), .5)


if __name__ == "__main__":
    uret(sys.argv[1])
