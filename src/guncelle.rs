//! GitHub sürümlerinden kendiliğinden güncelleme.
//!
//! Açılışta ve altı saatte bir son sürüm sorulur. Daha yenisi varsa zip indirilir, GitHub'ın
//! verdiği SHA-256 özetiyle doğrulanır ve açılır. Çalışan Padok.exe yeniden adlandırılıp yeni
//! dosyalar yerine konur; oyun kapalıysa Padok yeniden başlar. Eski exe bir sonraki açılışta silinir.
//! İndirme ve açma için Windows'un kendi curl.exe ve tar.exe araçları kullanılır.

use crate::PENCERESIZ;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};

pub const DEPO: &str = "matrixdurden/padok-assetto-corsa";
pub const SURUM: &str = env!("CARGO_PKG_VERSION");

#[derive(Serialize, Clone, Debug)]
pub struct Yeni {
    pub surum: String,
    pub adres: String,
    pub ad: String,
    /// sha256 özeti, küçük harf onaltılık; GitHub vermediyse boş
    pub ozet: String,
    pub notlar: String,
}

pub fn sira(s: &str) -> Vec<u32> {
    s.trim_start_matches(['v', 'V']).split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

fn sistem(ad: &str) -> PathBuf {
    let kok = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    kok.join("System32").join(ad)
}

fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let c = Command::new(sistem("curl.exe"))
        .args(["-fsSL", "--retry", "2", "--connect-timeout", "15", "-H", "User-Agent: Padok"])
        .args(args)
        .creation_flags(PENCERESIZ)
        .output()
        .map_err(|e| format!("curl çalıştırılamadı: {e}"))?;
    if !c.status.success() {
        return Err(format!("GitHub'a ulaşılamadı ({})", String::from_utf8_lossy(&c.stderr).trim()));
    }
    Ok(c.stdout)
}

/// Son sürümü sorar; şu ankinden yeni değilse None.
pub fn denetle() -> Result<Option<Yeni>, String> {
    let adres = format!("https://api.github.com/repos/{DEPO}/releases/latest");
    let j: serde_json::Value = serde_json::from_slice(&curl(&["-H", "Accept: application/vnd.github+json", &adres])?)
        .map_err(|e| format!("Sürüm bilgisi okunamadı: {e}"))?;
    let etiket = j["tag_name"].as_str().unwrap_or_default();
    if etiket.is_empty() || sira(etiket) <= sira(SURUM) {
        return Ok(None);
    }
    let varlik = j["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| a["name"].as_str().is_some_and(|n| n.ends_with("-windows.zip")))
        .ok_or("Yeni sürümde Windows paketi yok.")?;
    let ad = varlik["name"].as_str().unwrap_or_default().to_string();
    let adres = varlik["browser_download_url"].as_str().unwrap_or_default().to_string();
    if !adres.starts_with(&format!("https://github.com/{DEPO}/releases/download/")) {
        return Err("Beklenmeyen indirme adresi.".into());
    }
    let ozet = varlik["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or_default().to_lowercase();
    Ok(Some(Yeni {
        surum: etiket.trim_start_matches('v').to_string(),
        adres,
        ad,
        ozet,
        notlar: j["body"].as_str().unwrap_or_default().chars().take(600).collect(),
    }))
}

fn sha256(p: &Path) -> Result<String, String> {
    let b = fs::read(p).map_err(|e| e.to_string())?;
    Ok(Sha256::digest(&b).iter().map(|x| format!("{x:02x}")).collect())
}

fn kopyala(kay: &Path, hedef: &Path) -> std::io::Result<()> {
    if kay.is_dir() {
        fs::create_dir_all(hedef)?;
        for e in fs::read_dir(kay)? {
            let e = e?;
            kopyala(&e.path(), &hedef.join(e.file_name()))?;
        }
        Ok(())
    } else {
        fs::copy(kay, hedef).map(|_| ())
    }
}

/// Padok.exe'nin olduğu klasör.
pub fn kurulum_klasoru() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_path_buf())
}

/// Önceki güncellemeden kalan eski dosyaları siler.
pub fn temizle() {
    let Some(k) = kurulum_klasoru() else { return };
    // Güncellemeden hemen sonra eski Padok henüz kapanıyor olabilir: bir süre yeniden dene.
    std::thread::spawn(move || {
        for _ in 0..30 {
            let mut kalan = false;
            if let Ok(d) = fs::read_dir(&k) {
                for e in d.flatten() {
                    if e.file_name().to_string_lossy().ends_with(".eski") {
                        let p = e.path();
                        let r = if p.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
                        kalan |= r.is_err();
                    }
                }
            }
            if !kalan {
                return;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}

/// İndirir, doğrular ve dosyaları yerine koyar. Yeniden başlatmayı çağıran yapar.
pub fn indir_ve_kur(y: &Yeni, ilerleme: &dyn Fn(&str)) -> Result<(), String> {
    let hedef = kurulum_klasoru().ok_or("Padok'un klasörü bulunamadı.")?;
    let is = std::env::temp_dir().join(format!("padok-guncelleme-{}", std::process::id()));
    let _ = fs::remove_dir_all(&is);
    fs::create_dir_all(&is).map_err(|e| e.to_string())?;
    let sonuc = (|| {
        ilerleme(&format!("Padok {} indiriliyor", y.surum));
        let zip = is.join("paket.zip");
        curl(&["-o", &zip.to_string_lossy(), &y.adres])?;
        if !y.ozet.is_empty() && sha256(&zip)? != y.ozet {
            return Err("İndirilen dosya doğrulanamadı; güncelleme yapılmadı.".to_string());
        }
        ilerleme("Güncelleme açılıyor");
        let acik = is.join("acik");
        fs::create_dir_all(&acik).map_err(|e| e.to_string())?;
        let c = Command::new(sistem("tar.exe"))
            .arg("-xf")
            .arg(&zip)
            .arg("-C")
            .arg(&acik)
            .creation_flags(PENCERESIZ)
            .status()
            .map_err(|e| e.to_string())?;
        if !c.success() {
            return Err("Paket açılamadı.".into());
        }
        let kok = [acik.join("Padok"), acik.clone()]
            .into_iter()
            .find(|k| k.join("Padok.exe").is_file() && k.join("icerik/surum.txt").is_file())
            .ok_or("Pakette Padok.exe bulunamadı.")?;

        ilerleme("Dosyalar değiştiriliyor");
        // Çalışan exe silinemez ama yeniden adlandırılabilir.
        let exe = hedef.join("Padok.exe");
        let eski_exe = hedef.join("Padok.exe.eski");
        let _ = fs::remove_file(&eski_exe);
        fs::rename(&exe, &eski_exe).map_err(|e| format!("Padok.exe değiştirilemedi: {e}"))?;
        let icerik = hedef.join("icerik");
        let eski_icerik = hedef.join("icerik.eski");
        let _ = fs::remove_dir_all(&eski_icerik);
        if icerik.exists() {
            if let Err(e) = fs::rename(&icerik, &eski_icerik) {
                let _ = fs::rename(&eski_exe, &exe);
                return Err(format!("İçerik klasörü değiştirilemedi: {e}"));
            }
        }
        let kopya = (|| -> std::io::Result<()> {
            for e in fs::read_dir(&kok)? {
                let e = e?;
                let h = hedef.join(e.file_name());
                // Kullanımdaki bir dosyanın (dll) üzerine yazılamaz; yeniden adlandırmak olur.
                if h.is_file() {
                    let eski = hedef.join(format!("{}.eski", e.file_name().to_string_lossy()));
                    let _ = fs::remove_file(&eski);
                    fs::rename(&h, &eski)?;
                }
                kopyala(&e.path(), &h)?;
            }
            Ok(())
        })();
        if let Err(e) = kopya {
            // Geri al: eski exe ve içerik yerine.
            let _ = fs::remove_file(&exe);
            let _ = fs::rename(&eski_exe, &exe);
            let _ = fs::remove_dir_all(&icerik);
            let _ = fs::rename(&eski_icerik, &icerik);
            return Err(format!("Yeni dosyalar kopyalanamadı, eski sürüm geri kondu: {e}"));
        }
        kayit_surumu(&y.surum);
        Ok(())
    })();
    let _ = fs::remove_dir_all(&is);
    sonuc
}

/// Denetim masasındaki "Uygulamalar" listesinde görünen sürümü günceller (kurulum betiğiyle kurulduysa).
fn kayit_surumu(surum: &str) {
    use winreg::{enums::*, RegKey};
    if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Padok", KEY_SET_VALUE)
    {
        let _ = k.set_value("DisplayVersion", &surum.to_string());
    }
}

/// Yeni exe'yi başlatır.
pub fn yeniden_baslat() -> Result<(), String> {
    let k = kurulum_klasoru().ok_or("Padok'un klasörü bulunamadı.")?;
    Command::new(k.join("Padok.exe")).current_dir(&k).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn surum_sirasi() {
        assert!(sira("v1.1.0") > sira("1.0.9"));
        assert!(sira("1.10.0") > sira("1.9.3"));
        assert!(sira("v1.1.0") <= sira("1.1.0"));
    }
}
