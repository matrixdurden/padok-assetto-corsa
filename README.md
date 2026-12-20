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
- **Klavyeyle Forza gibi sürüş:** hız arttıkça direksiyon lastiğin tutuş sınırında kalır, araba kayınca ön tekerlekler kendiliğinden karşı yöne döner, gaz ve fren yumuşak gelir, patinajda gaz kısılır.
- **Akıllı manuel vites:** E yükseltir, Q düşürür. Vites atarken gaz bir an kesilir, motoru zorlayacak düşürme devir inince yapılır, durunca frene basılı tutmak geri vitese atar.
- **DLSS 5:** RTX 50 serisi kartlarda NVIDIA'nın nöral işlemesi tek tuşla açılır; DLSS/DLAA ölçekleme de aynı pencerede.
- **Kendiliğinden güncellenir:** GitHub'da yeni sürüm çıkınca Padok indirir, doğrular ve oyun kapalıyken yeniden açılır.

## Kurulum

Gerekenler: Steam'de **Assetto Corsa** ve **[Custom Shaders Patch](https://acstuff.club/patch)** 0.2.x ya da daha yenisi (0.3.1 ile denendi).

PowerShell'i aç ve şunu yapıştır:

```powershell
irm https://raw.githubusercontent.com/matrixdurden/padok-assetto-corsa/main/kur.ps1 | iex
```

Padok `%LOCALAPPDATA%\Programs\Padok` klasörüne kurulur, Başlat menüsüne ve masaüstüne kısayol konur, Padok açılır. Yönetici izni istemez. Sonra:

1. Oturumda **Trafik**'i seç, **Kur**'a bas.
2. **Padok Çevre Yolu'na geç**, saati ayarla (gece de olur), **Sür**.

İstersen [Releases](../../releases) sayfasındaki `Padok-*.zip` dosyasını bir klasöre çıkarıp `Padok.exe`'yi oradan da açabilirsin.

**Güncelleme** kendiliğinden olur: Padok açılışta ve altı saatte bir GitHub'daki son sürümü sorar. Yenisi varsa indirir, SHA-256 özetiyle doğrular, dosyaları değiştirir ve oyun kapalıyken yeniden açılır; oyuna kurduğu içerik de yeni sürüme geçer. Sağ üstteki sürüm yazısına tıklayınca hemen denetler.

**Kaldırmak** için *Ayarlar > Uygulamalar > Padok > Kaldır*. Padok'un oyuna eklediği her şey silinir, oyunun kendi direksiyon ve vites tuşları geri konur, Padok'un DLSS kopyaları kapatılır; sonra kısayollar ve Padok klasörü silinir. Oyun ayarlarının ilk yedeği (`Belgeler\Assetto Corsa\padok\ilk-yedek`) silinmez.

Kurulum yalnız şunları ekler; oyunun kendi dosyalarına dokunmaz:

| Ne | Nereye |
|---|---|
| Trafik modu | `assettocorsa/extension/lua/new-modes/padok-trafik` |
| Çevre yolu | `assettocorsa/content/tracks/padok_cevreyolu` |
| Padok görüntü filtresi (isteğe bağlı) | `assettocorsa/system/cfg/ppfilters/padok.ini` |
| Sürüş yardımı (Padok direksiyonu seçilince) | `assettocorsa/extension/lua/mouse-steering/padok_surus` |
| DLSS dosyalarının kopyası (DLSS açılınca) | `Belgeler\Assetto Corsa\padok\dlss` |

Trafik arabaları kurulum sırasında **senin oyun dosyalarından** hazırlanır: yalnız uzak görünüm modeli ve küçültülmüş dokuları alınır. 40 aracın yüklenmesi 190 saniyeden 2 saniyeye iner. Bu dosyalar bilgisayarından çıkmaz, Padok ile dağıtılmaz.

Yalnız trafik modunu kaldırmak için Trafik ayarlarında *Trafik modunu kaldır*'a bas. Kurulumun eklediği yollar `Belgeler\Assetto Corsa\padok\kurulum.txt` dosyasında yazılıdır ve yalnız onlar silinir. Padok, oyun ayar dosyalarını ilk değiştirmeden önce `Belgeler\Assetto Corsa\padok\ilk-yedek` klasörüne yedekler.

## Klavye ve vites

*Kontroller > Direksiyon > Yöntem* üç seçenek sunar:

- **Padok:** Padok'un sürüş yardımı. Custom Shaders Patch'in fare direksiyonu betiği olarak çalışır ama fare gerektirmez; klavyenin direksiyon, gaz, fren ve vites girdisini yumuşatır. Tepki hızı, hıza göre sınırlama, karşı direksiyon ve çekiş yardımı ayarlanır.
- **Oyunun:** Assetto Corsa'nın kendi klavye direksiyonu.
- **Fare:** direksiyon farenin sağa sola hareketiyle döner.

*Sürüş yardımları > Vites* **Manuel** olunca, Padok direksiyonuyla birlikte vites tuşlarını sürüş yardımı okur: vites atarken gaz 90 ms kesilir, devir sınırını aşacak düşürme devir inene kadar bekletilir, 15 km/sa üstünde 1'den boşa geçilmez. Dururken frene basılı tutmak geri vitese atar; geri viteste fren tuşu gaz olur, gaza basınca birinciye döner. Debriyaj ve ara gaz otomatiktir.

## DLSS 5

*Grafik* penceresinden açılır. DLSS 5 (nöral işleme) RTX 50 serisi ister ve kare hızını yaklaşık yarıya düşürür; *Tekrarlarda* seçeneği yalnız tekrar izlerken açar. *Ölçekleme* DLSS ya da DLAA ile oyunu daha düşük çözünürlükte çizip büyütür.

NVIDIA DLSS dosyalarını ayrıca dağıtmıyor; Padok da internetten indirmez. Bilgisayardaki oyunların (Steam, Epic, GOG) yanında gelen `nvngx_dlss.dll` ve `nvngx_dlssnr.dll` dosyalarını arar, **yalnız NVIDIA imzası geçerli olanları** kabul eder ve en yenisini `Belgeler\Assetto Corsa\padok\dlss` klasörüne kopyalar. DLSS 5 destekleyen bir oyun yoksa Steam'deki ücretsiz War Thunder bu dosyaları getirir. Custom Shaders Patch 0.3 ve Extra FX gerekir; Padok Extra FX'i kendisi açar.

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
  src/            Rust + Tauri 2 başlatıcı (kurulum.rs, trafik.rs, yaris.rs, surus.rs, dlss.rs, guncelle.rs ...)
  ui/             arayüz (HTML/CSS/JS, derleme adımı yok)
  icerik/         oyun modu ve sürüş yardımı (Lua), görüntü filtresi, sürüm
  kur.ps1         tek satırla kurulum; kaldir.ps1 kaldırıcı (pakette)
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
