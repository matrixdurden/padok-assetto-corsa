//! DLSS 5 (nöral işleme) ve DLSS ölçekleme ayarları.
//!
//! CSP, DLSS'i NVIDIA'nın `nvngx_dlss.dll` ve DLSS 5 için `nvngx_dlssnr.dll` dosyalarıyla çalıştırır.
//! NVIDIA bu dosyaları ayrıca dağıtmaz; Padok da internetten indirmez. Bilgisayardaki oyunların
//! yanında gelen kopyalar aranır, yalnız NVIDIA imzası geçerli olanlar kabul edilir ve en yenisi
//! Belgeler\Assetto Corsa\padok\dlss altına kopyalanıp CSP'ye gösterilir.

use crate::{ini::Ini, PENCERESIZ};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};
use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};

pub const GRAFIK: &str = "extension/graphics_adjustments.ini";
pub const EXTRA_FX: &str = "extension/extra_fx.ini";
const DOSYALAR: [&str; 2] = ["nvngx_dlss.dll", "nvngx_dlssnr.dll"];

#[derive(Serialize, Clone, Debug)]
pub struct Dll {
    pub ad: String,
    pub yol: String,
    pub surum: String,
    /// Bulunduğu oyun klasörü
    pub kaynak: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct Durum {
    pub ekran_karti: String,
    /// RTX 50 serisi: DLSS 5 için gerekli
    pub rtx50: bool,
    pub nvidia: bool,
    pub ayar: Ayar,
    /// Padok'un kullandığı kopyalar (yoksa boş)
    pub dlss: Option<Dll>,
    pub nr: Option<Dll>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Ayar {
    /// DLSS 5: 0 kapalı, 2 tekrarlarda, 4 her zaman
    pub nr: u8,
    /// Ölçekleme: kapali | dlss
    pub olcek: String,
    /// 1 (DLAA), 0.6667, 0.58, 0.5, 0.3333
    pub kalite: f64,
    /// 0 otomatik, 11 K, 12 L, 13 M
    pub preset: u8,
}

pub fn ayar_oku(g: &Ini) -> Ayar {
    let say = |b: &str, k: &str| g.al(b, k).and_then(|d| d.parse::<f64>().ok());
    let nr = say("NEURAL_RENDERING", "ACTIVE").unwrap_or(0.0) as u8;
    let dlss = say("FSR", "ACTIVE") == Some(1.0) && say("FSR", "OLD_IMPLEMENTATION") == Some(3.0);
    Ayar {
        nr: match nr { 0 => 0, 1..=2 => 2, _ => 4 },
        olcek: if dlss { "dlss" } else { "kapali" }.into(),
        kalite: say("FSR", "QUALITY_DLSS").unwrap_or(0.6667),
        preset: say("FSR", "DLSS_PRESET").unwrap_or(0.0) as u8,
    }
}

pub fn ekran_karti() -> String {
    let Ok(sinif) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}")
    else {
        return String::new();
    };
    let adlar: Vec<String> = sinif
        .enum_keys()
        .flatten()
        .filter_map(|k| sinif.open_subkey(&k).ok()?.get_value::<String, _>("DriverDesc").ok())
        .collect();
    // Dizüstünde iki kart olabilir: NVIDIA olanı öne al.
    adlar.iter().find(|a| a.contains("NVIDIA")).or(adlar.first()).cloned().unwrap_or_default()
}

fn rtx50(ad: &str) -> bool {
    let a = ad.to_uppercase();
    a.split(|c: char| !c.is_ascii_alphanumeric())
        .collect::<Vec<_>>()
        .windows(2)
        .any(|w| w[0] == "RTX" && w[1].len() == 4 && w[1].starts_with('5'))
}

pub fn surum_sirasi(s: &str) -> Vec<u32> {
    s.split(['.', ',', ' ']).filter_map(|p| p.trim().parse().ok()).collect()
}

/// Oyunların kurulu olduğu klasörler: Steam kitaplıkları, Epic ve GOG.
fn oyun_klasorleri() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(ac) = crate::oyun_klasoru() {
        if let Some(common) = ac.parent() {
            v.push(common.to_path_buf());
        }
    }
    if let Some(steam) = crate::steam_klasoru() {
        let vdf = crate::icerik::metin_oku(&steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
        for s in vdf.lines() {
            let p: Vec<&str> = s.split('"').collect();
            if p.get(1) == Some(&"path") {
                v.push(PathBuf::from(p[3].replace(r"\\", r"\")).join(r"steamapps\common"));
            }
        }
    }
    for kok in [r"C:\Program Files\Epic Games", r"C:\Program Files (x86)\GOG Galaxy\Games", r"C:\GOG Games"] {
        v.push(PathBuf::from(kok));
    }
    v.sort();
    v.dedup();
    v.into_iter().filter(|p| p.is_dir()).collect()
}

fn ara(kl: &Path, derinlik: u32, bulunan: &mut Vec<PathBuf>) {
    let Ok(d) = fs::read_dir(kl) else { return };
    for e in d.flatten() {
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() && !t.is_symlink() && derinlik > 0 {
            ara(&e.path(), derinlik - 1, bulunan);
        } else if t.is_file() {
            let ad = e.file_name().to_string_lossy().to_lowercase();
            if DOSYALAR.contains(&ad.as_str()) {
                bulunan.push(e.path());
            }
        }
    }
}

#[derive(Deserialize)]
struct Imza {
    yol: String,
    gecerli: bool,
    imza: Option<String>,
    surum: Option<String>,
}

/// Dosyaların Authenticode imzasını ve sürümünü Windows'a sordurur.
fn imzalar(yollar: &[PathBuf]) -> Vec<Imza> {
    if yollar.is_empty() {
        return Vec::new();
    }
    let liste: Vec<String> =
        yollar.iter().map(|p| format!("'{}'", p.to_string_lossy().replace('\'', "''"))).collect();
    let betik = format!(
        "[Console]::OutputEncoding=[Text.Encoding]::UTF8; @(foreach($p in @({})){{ $s=Get-AuthenticodeSignature -LiteralPath $p; \
         [pscustomobject]@{{yol=$p; gecerli=($s.Status -eq 'Valid'); imza=[string]$s.SignerCertificate.Subject; \
         surum=[string](Get-Item -LiteralPath $p).VersionInfo.FileVersion}} }}) | ConvertTo-Json -Compress",
        liste.join(",")
    );
    let Ok(c) = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &betik])
        .creation_flags(PENCERESIZ)
        .output()
    else {
        return Vec::new();
    };
    let m = String::from_utf8_lossy(&c.stdout);
    let m = m.trim().trim_start_matches('\u{feff}');
    serde_json::from_str::<Vec<Imza>>(m)
        .or_else(|_| serde_json::from_str::<Imza>(m).map(|i| vec![i]))
        .unwrap_or_default()
}

fn nvidia_imzali(i: &Imza) -> bool {
    i.gecerli && i.imza.as_deref().is_some_and(|s| s.contains("O=NVIDIA Corporation"))
}

/// Bilgisayardaki imzalı DLSS dosyalarının her birinden en yenisi.
pub fn bul() -> (Option<Dll>, Option<Dll>) {
    let mut yollar = Vec::new();
    for k in oyun_klasorleri() {
        ara(&k, 5, &mut yollar);
    }
    let mut en: [Option<Dll>; 2] = [None, None];
    for i in imzalar(&yollar).into_iter().filter(nvidia_imzali) {
        let p = PathBuf::from(&i.yol);
        let ad = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let Some(n) = DOSYALAR.iter().position(|d| *d == ad) else { continue };
        let surum = i.surum.unwrap_or_default().replace(", ", ".").replace(',', ".");
        let kaynak = p
            .ancestors()
            .find(|a| a.parent().and_then(|u| u.file_name()).is_some_and(|u| u.eq_ignore_ascii_case("common")))
            .and_then(|a| a.file_name())
            .map(|a| a.to_string_lossy().to_string())
            .unwrap_or_else(|| p.parent().map(|u| u.display().to_string()).unwrap_or_default());
        if en[n].as_ref().is_none_or(|e| surum_sirasi(&surum) > surum_sirasi(&e.surum)) {
            en[n] = Some(Dll { ad, yol: i.yol, surum, kaynak });
        }
    }
    let [dlss, nr] = en;
    (dlss, nr)
}

pub fn kopya_klasoru(belgeler: &Path) -> PathBuf {
    belgeler.join("padok").join("dlss")
}

/// Padok'un kopyası varsa ve hâlâ imzalıysa onu verir.
pub fn kopyalar(belgeler: &Path) -> (Option<Dll>, Option<Dll>) {
    let k = kopya_klasoru(belgeler);
    let yollar: Vec<PathBuf> = DOSYALAR.iter().map(|d| k.join(d)).filter(|p| p.is_file()).collect();
    let mut en: [Option<Dll>; 2] = [None, None];
    for i in imzalar(&yollar).into_iter().filter(nvidia_imzali) {
        let ad = Path::new(&i.yol).file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        if let Some(n) = DOSYALAR.iter().position(|d| *d == ad) {
            let kaynak = fs::read_to_string(k.join(format!("{ad}.kaynak"))).unwrap_or_default().trim().to_string();
            en[n] = Some(Dll { ad, yol: i.yol, surum: i.surum.unwrap_or_default(), kaynak });
        }
    }
    let [dlss, nr] = en;
    (dlss, nr)
}

pub fn durum(belgeler: &Path, g: &Ini) -> Durum {
    let ekran_karti = ekran_karti();
    let (dlss, nr) = kopyalar(belgeler);
    Durum {
        rtx50: rtx50(&ekran_karti),
        nvidia: ekran_karti.contains("NVIDIA"),
        ekran_karti,
        ayar: ayar_oku(g),
        dlss,
        nr,
    }
}

/// Bulunan dosyaları Padok'un klasörüne kopyalar (daha yeniyse).
pub fn kopyala(belgeler: &Path, bulunan: &[Dll]) -> Result<(), String> {
    let k = kopya_klasoru(belgeler);
    fs::create_dir_all(&k).map_err(|e| format!("DLSS klasörü oluşturulamadı: {e}"))?;
    let (eski_dlss, eski_nr) = kopyalar(belgeler);
    for d in bulunan {
        let eski = if d.ad == DOSYALAR[0] { &eski_dlss } else { &eski_nr };
        if eski.as_ref().is_some_and(|e| surum_sirasi(&e.surum) >= surum_sirasi(&d.surum)) {
            continue;
        }
        let hedef = k.join(&d.ad);
        let gecici = hedef.with_extension("padok-tmp");
        fs::copy(&d.yol, &gecici)
            .and_then(|_| fs::rename(&gecici, &hedef))
            .map_err(|e| format!("{} kopyalanamadı: {e}", d.ad))?;
        let _ = fs::write(k.join(format!("{}.kaynak", d.ad)), &d.kaynak);
    }
    Ok(())
}

/// Ayarı graphics_adjustments.ini ve extra_fx.ini'ye uygular.
pub fn uygula(g: &mut Ini, fx: &mut Ini, a: &Ayar, dlss: Option<&Dll>, nr: Option<&Dll>) -> Result<(), String> {
    let nr_acik = a.nr > 0;
    let olcek = a.olcek == "dlss";
    if nr_acik {
        let d = nr.ok_or("DLSS 5 dosyası (nvngx_dlssnr.dll) bulunamadı.")?;
        g.yaz("NEURAL_RENDERING", "ACTIVE", &a.nr.min(4).to_string());
        g.yaz("NEURAL_RENDERING", "DLSS_NR_DLL", &d.yol);
    } else {
        g.yaz("NEURAL_RENDERING", "ACTIVE", "0");
    }
    if olcek {
        let d = dlss.ok_or("DLSS dosyası (nvngx_dlss.dll) bulunamadı.")?;
        let kalite = [1.0, 0.6667, 0.58, 0.5, 0.3333]
            .into_iter()
            .min_by(|x: &f64, y: &f64| (x - a.kalite).abs().total_cmp(&(y - a.kalite).abs()))
            .unwrap();
        g.yaz("FSR", "ACTIVE", "1");
        g.yaz("FSR", "OLD_IMPLEMENTATION", "3");
        g.yaz("FSR", "QUALITY_DLSS", &kalite.to_string());
        g.yaz("FSR", "DLSS_PRESET", &(if [11, 12, 13].contains(&a.preset) { a.preset } else { 0 }).to_string());
        g.yaz("FSR", "DLSS_DLL", &d.yol);
    } else if g.al("FSR", "OLD_IMPLEMENTATION").as_deref() == Some("3") {
        g.yaz("FSR", "ACTIVE", "0");
    }
    if nr_acik || olcek {
        // DLSS, CSP'nin Extra FX işlem hattında çalışır.
        fx.yaz("BASIC", "ENABLED", "1");
    }
    Ok(())
}

/// Kaldırırken: Padok'un kopyalarını gösteren ayarları kapatır.
pub fn birak(g: &mut Ini, belgeler: &Path) {
    let k = kopya_klasoru(belgeler).to_string_lossy().to_lowercase();
    let bizim = |g: &Ini, b: &str, a: &str| g.al(b, a).is_some_and(|y| y.to_lowercase().starts_with(&k));
    if bizim(g, "NEURAL_RENDERING", "DLSS_NR_DLL") {
        g.yaz("NEURAL_RENDERING", "ACTIVE", "0");
        g.yaz("NEURAL_RENDERING", "DLSS_NR_DLL", "");
    }
    if bizim(g, "FSR", "DLSS_DLL") {
        g.yaz("FSR", "ACTIVE", "0");
        g.yaz("FSR", "DLSS_DLL", "");
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    /// Bu bilgisayarda: cargo test -- --ignored gercek_arama --nocapture
    #[test]
    #[ignore]
    fn gercek_arama() {
        let t = std::time::Instant::now();
        let (d, n) = bul();
        println!("{:?}\n{:?}\n{} sn, kart: {}", d, n, t.elapsed().as_secs_f32(), ekran_karti());
        assert!(d.is_some() && n.is_some());
    }

    #[test]
    fn kart_adi() {
        assert!(rtx50("NVIDIA GeForce RTX 5060 Laptop GPU"));
        assert!(rtx50("NVIDIA GeForce RTX 5090"));
        assert!(!rtx50("NVIDIA GeForce RTX 4090"));
        assert!(!rtx50("AMD Radeon RX 7900 XTX"));
    }

    #[test]
    fn surum_karsilastirma() {
        assert!(surum_sirasi("310.9.16.0") > surum_sirasi("310.4.0.0"));
        assert!(surum_sirasi("310.10.0") > surum_sirasi("310.9.16"));
    }

    #[test]
    fn ayar_yazma_ve_okuma() {
        let dll = |ad: &str| Dll { ad: ad.into(), yol: format!("C:/d/{ad}"), surum: "310.9.16".into(), kaynak: "x".into() };
        let (d, n) = (dll("nvngx_dlss.dll"), dll("nvngx_dlssnr.dll"));
        let mut g = Ini::oku("");
        let mut fx = Ini::oku("[BASIC]\nENABLED=0\n");
        let a = Ayar { nr: 4, olcek: "dlss".into(), kalite: 0.58, preset: 0 };
        uygula(&mut g, &mut fx, &a, Some(&d), Some(&n)).unwrap();
        assert_eq!(ayar_oku(&g), a);
        assert_eq!(fx.al("BASIC", "ENABLED").as_deref(), Some("1"));
        assert_eq!(g.al("FSR", "DLSS_DLL").as_deref(), Some("C:/d/nvngx_dlss.dll"));
        let kapali = Ayar { nr: 0, olcek: "kapali".into(), kalite: 0.58, preset: 0 };
        uygula(&mut g, &mut fx, &kapali, None, None).unwrap();
        assert_eq!(ayar_oku(&g).nr, 0);
        assert_eq!(ayar_oku(&g).olcek, "kapali");
        assert!(uygula(&mut g, &mut fx, &a, None, None).is_err());
    }
}
