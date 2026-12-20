"""Dagitim klasorunu uretir: Padok.exe + icerik (mod, pist, filtre, kendi araclarimiz, sesler).

    python uretim/paketle.py <padok.exe klasoru> <cikti klasoru>

Kunos dosyalarindan hicbir sey pakete girmez; trafik arabalari kurulumda oyuncunun
kendi oyun dosyalarindan hazirlanir (src/trafik.rs).
"""
import os
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

from PIL import Image

BURASI = os.path.dirname(os.path.abspath(__file__))
KOK = os.path.dirname(BURASI)


def calistir(betik, *arg):
    r = subprocess.run([sys.executable, os.path.join(BURASI, betik), *arg], capture_output=True, text=True, encoding="utf8")
    if r.returncode:
        raise SystemExit(f"{betik} basarisiz:\n{r.stdout[-2000:]}\n{r.stderr[-4000:]}")
    return r.stdout.strip().splitlines()[-1:]


def main(exe_kl, cikti):
    if os.path.exists(cikti):
        shutil.rmtree(cikti)
    ic = os.path.join(cikti, "icerik")
    mod, pist = os.path.join(ic, "padok-trafik"), os.path.join(ic, "padok_cevreyolu")
    shutil.copytree(os.path.join(KOK, "icerik", "padok-trafik"), mod, ignore=shutil.ignore_patterns("deneme.lua", "arabalar"))
    os.makedirs(os.path.join(mod, "arabalar"))
    # birbirinden bagimsiz uc uretim ayni anda
    with ThreadPoolExecutor(3) as h:
        isler = [h.submit(calistir, "yol.py", pist), h.submit(calistir, "arac.py", os.path.join(mod, "arabalar")),
                 h.submit(calistir, "ses.py", os.path.join(mod, "ses"))]
        for i in isler:
            print(*i.result())
    Image.open(os.path.join(KOK, "icerik", "pist-onizleme.jpg")).save(os.path.join(pist, "ui", "preview.png"))
    shutil.copytree(os.path.join(KOK, "icerik", "ppfilters"), os.path.join(ic, "ppfilters"))
    shutil.copy2(os.path.join(KOK, "icerik", "surum.txt"), ic)
    shutil.copytree(os.path.join(KOK, "icerik", "padok-surus"), os.path.join(ic, "padok-surus"))
    shutil.copy2(os.path.join(KOK, "kaldir.ps1"), cikti)
    shutil.copy2(os.path.join(KOK, "LICENSE"), os.path.join(cikti, "LICENSE.txt"))
    for f in ("padok.exe", "WebView2Loader.dll"):
        shutil.copy2(os.path.join(exe_kl, f), os.path.join(cikti, "Padok.exe" if f == "padok.exe" else f))
    shutil.copy2(os.path.join(KOK, "README.md"), cikti) if os.path.exists(os.path.join(KOK, "README.md")) else None
    boy = sum(os.path.getsize(os.path.join(a, f)) for a, _, fs in os.walk(cikti) for f in fs)
    print(f"paket hazir: {cikti} ({boy / 2**20:.0f} MB)")


if __name__ == "__main__":
    main(*sys.argv[1:3])
