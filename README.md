# Padok

Assetto Corsa için sade bir başlatıcı ve **Padok Trafik**: köprüsü, tüneli ve gece ışıklarıyla 14,5 km'lik bir çevre yolunda akan trafik. Aralarından geçersin, yakın geçişler ve sollamalarla kombo yaparsın.

![Gece, asma köprü](belgeler/gece-kopru.jpg)

| | |
|---|---|
| ![Gündüz, kombo](belgeler/gunduz-kombo.jpg) | ![Akşam](belgeler/aksam-kopru.jpg) |
| ![Gece şehir](belgeler/gece-sehir.jpg) | ![Tünel](belgeler/tunel.jpg) |

## Neler var

- **Başlatıcı:** araba, renk, pist, oturum (antrenman, yarış, hotlap, drift, trafik), saat, hava ve kontroller tek ekranda. Content Manager gerekmez.
- **Trafik modu:** 20-160 araç, gidiş-dönüş akış. Şeritler farklı hızda akar. Sürücüler sinyal verip şerit değiştirir, önlerine kırınca fren yapıp korna çalar. Selektör ya da korna ile yol istersen kenara çekilirler. Bazıları makas atar. Çarpınca araçlar gerçek fizikle savrulur.
- **Puan:** sollama, yakın geçiş ve kıl payı; çarpana bağlı kombo; en iyi skor saklanır.
- **Padok Çevre Yolu:** 4+4 şerit; asma köprü, 2 km tünel, yarma, şehir, tabelalar, reklam panoları; gece sokak lambaları, aydınlık pencereler ve köprü ışıkları. Yağmurda su birikintisi ve ıslak zemin CSP ile gelir.
- **Araçlar:** binekler senin oyununda zaten olan Kunos arabalarıdır (Alfa, Audi, BMW, Fiat 500, Ford, Mazda, Nissan, Porsche, Toyota...). Türkiye trafiğine uygun renk dağılımı ve sarı taksiler kullanılır. Minibüs, panelvan, otobüs, kamyon ve tır bu projede üretildi.
- **Ses:** yakındaki araçların lastik ve motor sesi (doppler ile), korna, çarpma. Bütün sesler bu projede sentezlendi.
- Herhangi bir pistte de çalışır; o zaman trafik AI çizgisi boyunca tek yönde akar.

## Kurulum

Gerekenler: Steam'de **Assetto Corsa** ve **[Custom Shaders Patch](https://acstuff.club/patch)** 0.2.x ya da daha yenisi (0.3.1 ile denendi).

1. [Releases](../../releases) sayfasından `Padok-*.zip` dosyasını indir ve bir klasöre çıkar.
2. `Padok.exe` dosyasını aç. Oturumda **Trafik**'i seç, **Kur**'a bas.
3. **Padok Çevre Yolu'na geç**, saati ayarla (gece de olur), **Sür**.

Kurulum yalnız şunları ekler; oyunun kendi dosyalarına dokunmaz:

| Ne | Nereye |
|---|---|
| Trafik modu | `assettocorsa/extension/lua/new-modes/padok-trafik` |
| Çevre yolu | `assettocorsa/content/tracks/padok_cevreyolu` |
| Padok görüntü filtresi (isteğe bağlı) | `assettocorsa/system/cfg/ppfilters/padok.ini` |

Trafik arabaları kurulum sırasında **senin oyun dosyalarından** hazırlanır: yalnız uzak görünüm modeli ve küçültülmüş dokuları alınır. 40 aracın yüklenmesi 190 saniyeden 2 saniyeye iner. Bu dosyalar bilgisayarından çıkmaz, Padok ile dağıtılmaz.

**Kaldırmak** için Trafik ayarlarında *Trafik modunu kaldır*'a bas. Kurulumun eklediği yollar `Belgeler\Assetto Corsa\padok\kurulum.txt` dosyasında yazılıdır ve yalnız onlar silinir. Padok, oyun ayar dosyalarını ilk değiştirmeden önce `Belgeler\Assetto Corsa\padok\ilk-yedek` klasörüne yedekler.

## Oyun içinde

| | |
|---|---|
| Korna / selektör | Öndeki araç uygun olunca sağa çekilir |
| `Y` | Durduysan seni emniyet şeridine geri koyar |
| Kombo | Puan yaptıkça 6 saniye içinde yenisini yapmalısın; 60 km/sa altında süre hızla erir, çarpınca kombo gider |

Content Manager ya da başka bir başlatıcı kullanıyorsan modu oradan da seçebilirsin. `race.ini` içinde `[RACE] __CM_CUSTOM_MODE=padok-trafik` yazıyor olmalı. Ayarlar `[PADOK_TRAFIK]` bölümünden okunur: `ARAC`, `HIZ`, `AGIR`, `MAKAS`, `KARSI`, `SES`.

## Geliştirme

```
padok/
  src/            Rust + Tauri 2 başlatıcı (kurulum.rs, trafik.rs, yaris.rs ...)
  ui/             arayüz (HTML/CSS/JS, derleme adımı yok)
  icerik/         oyun modu (Lua), görüntü filtresi, sürüm
  uretim/         pist, araç, doku ve ses üreticileri (Python + numpy + Pillow)
```

```powershell
cargo test --release
cargo build --release
python uretim/paketle.py target/release dagitim/Padok
```

Windows'ta GNU araç zinciriyle derleniyor (`cargo +stable-x86_64-pc-windows-gnu`). Çıktının yanında `WebView2Loader.dll` olmalıdır.

`paketle.py` pisti (`yol.py`), ağır vasıtaları (`arac.py`) ve sesleri (`ses.py`) aynı anda üretip dağıtım klasörünü kurar. `uretim/katalog.py`, trafikte kullanılan Kunos arabalarının yalnız dosya ve parça adlarını ve ölçülerini `icerik/padok-trafik/katalog.lua` dosyasına çıkarır.

## Lisans

Kod ve bu projede üretilen bütün içerik (pist, ağır vasıtalar, dokular, sesler) [MIT](LICENSE) lisanslıdır. Assetto Corsa, Kunos Simulazioni'nin; Custom Shaders Patch, kendi geliştiricilerinin ürünüdür. Bu depo onların dosyalarından hiçbirini içermez.
