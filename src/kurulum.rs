//! Trafik modunun temiz kurulumu ve kaldirilmasi.
//!
//! Padok'un yanindaki `icerik` klasorunden yalniz kendi dosyalarimiz oyuna kopyalanir:
//! oyun modu, cevre yolu pisti ve istege bagli goruntu filtresi. Kopyalanan her yol
//! Belgeler\Assetto Corsa\padok\kurulum.txt dosyasina yazilir; kaldirma yalniz onlari siler.
//! Custom Shaders Patch dagitilmaz: yoksa resmi sayfasi acilir.

use crate::{surus, trafik, yaris::TRAFIK_MODU};
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const CSP_SAYFASI: &str = "https://acstuff.club/patch";
const PIST: &str = "padok_cevreyolu";
const SURUS: &str = "padok-surus";

/// (icerikteki yer, oyundaki yer)
fn parcalar() -> [(&'static str, PathBuf); 4] {
    [
        (SURUS, PathBuf::from(surus::BETIK_YERI)),
        (TRAFIK_MODU, Path::new("extension/lua/new-modes").join(TRAFIK_MODU)),
        (PIST, Path::new("content/tracks").join(PIST)),
        ("ppfilters/padok.ini", PathBuf::from("system/cfg/ppfilters/padok.ini")),
    ]
}

/// Padok.exe'nin yanindaki icerik klasoru; gelistirirken PADOK_ICERIK ile degistirilebilir.
pub fn kaynak() -> Option<PathBuf> {
    let k = match std::env::var_os("PADOK_ICERIK") {
        Some(k) => PathBuf::from(k),
        None => std::env::current_exe().ok()?.parent()?.join("icerik"),
    };
    k.join("surum.txt").is_file().then_some(k)
}

fn surum(k: &Path) -> String {
    fs::read_to_string(k.join("surum.txt")).unwrap_or_default().trim().to_string()
}

#[derive(Serialize, Clone, Debug)]
pub struct Durum {
    /// Custom Shaders Patch kurulu mu
    pub csp: bool,
    /// Padok ile gelen icerik bulundu mu
    pub paket: bool,
    /// Kurulu surum (yoksa bos)
    pub kurulu: String,
    /// Paketteki surum
    pub yeni: String,
    /// Trafikte kullanilabilecek, oyuncunun kendi arabalari
    pub araba: usize,
}

pub fn csp_var(oyun: &Path) -> bool {
    oyun.join("dwrite.dll").is_file() && oyun.join("extension/lua").is_dir()
}

fn kayit(belgeler: &Path) -> PathBuf {
    belgeler.join("padok").join("kurulum.txt")
}

pub fn durum(oyun: &Path, belgeler: &Path) -> Durum {
    let k = kaynak();
    let kurulu = fs::read_to_string(kayit(belgeler))
        .ok()
        .and_then(|m| m.lines().next().map(|s| s.trim_start_matches("surum=").to_string()))
        .filter(|_| oyun.join(&parcalar()[1].1).join("mode.lua").is_file())
        .unwrap_or_default();
    let mod_kl = oyun.join(&parcalar()[1].1).join("arabalar");
    let araba = fs::read_dir(&mod_kl)
        .map(|d| d.flatten().filter(|e| e.file_name().to_string_lossy().ends_with("_b.kn5")).count())
        .unwrap_or(0);
    Durum { csp: csp_var(oyun), paket: k.is_some(), yeni: k.as_deref().map(surum).unwrap_or_default(), kurulu, araba }
}

fn kopyala(kay: &Path, hedef: &Path) -> io::Result<()> {
    if kay.is_dir() {
        fs::create_dir_all(hedef)?;
        for e in fs::read_dir(kay)? {
            let e = e?;
            kopyala(&e.path(), &hedef.join(e.file_name()))?;
        }
        Ok(())
    } else {
        if let Some(u) = hedef.parent() {
            fs::create_dir_all(u)?;
        }
        fs::copy(kay, hedef).map(|_| ())
    }
}

/// Kurar ya da gunceller; hazirlanan trafik arabasi sayisini verir.
pub fn kur(oyun: &Path, belgeler: &Path, ilerleme: &(dyn Fn(&str) + Sync)) -> Result<usize, String> {
    let k = kaynak().ok_or("Padok'un yanındaki içerik klasörü bulunamadı. Padok'u indirdiğin klasörün tamamını kullan.")?;
    if !csp_var(oyun) {
        return Err("Trafik modu için Custom Shaders Patch gerekiyor. Önce onu kur.".into());
    }
    let mut liste = vec![format!("surum={}", surum(&k))];
    for (ad, yer) in parcalar() {
        ilerleme(match ad {
            PIST => "Çevre yolu pisti kopyalanıyor",
            TRAFIK_MODU => "Trafik modu kopyalanıyor",
            SURUS => "Sürüş yardımı kopyalanıyor",
            _ => "Görüntü filtresi kopyalanıyor",
        });
        let hedef = oyun.join(&yer);
        // Eski surumden kalan dosyalar karismasin; trafik arabalari yeniden uretilebilir.
        if hedef.is_dir() {
            fs::remove_dir_all(&hedef).map_err(|e| format!("{} silinemedi: {e}", hedef.display()))?;
        }
        kopyala(&k.join(ad), &hedef).map_err(|e| format!("{} kopyalanamadı: {e}", hedef.display()))?;
        liste.push(yer.to_string_lossy().replace('\\', "/"));
    }
    ilerleme("Trafik arabaları senin oyun dosyalarından hazırlanıyor");
    let n = trafik::hazirla(oyun, &oyun.join(&parcalar()[1].1), &|_, _| {})
        .map_err(|e| format!("Trafik arabaları hazırlanamadı: {e}"))?;
    let kyt = kayit(belgeler);
    fs::create_dir_all(kyt.parent().unwrap()).and_then(|()| fs::write(&kyt, liste.join("\n") + "\n"))
        .map_err(|e| format!("Kurulum kaydı yazılamadı: {e}"))?;
    Ok(n)
}

/// Yalnız sürüş betiğini kopyalar (trafik modunu kurmadan da klavye sürüşü kullanılabilsin).
/// Pakettekiyle aynıysa dokunmaz.
pub fn betik_kur(oyun: &Path) -> Result<(), String> {
    let k = kaynak().ok_or("Padok'un yanındaki içerik klasörü bulunamadı.")?;
    if !csp_var(oyun) {
        return Err("Padok sürüşü için Custom Shaders Patch gerekiyor. Önce onu kur.".into());
    }
    let (kay, hedef) = (k.join(SURUS), oyun.join(surus::BETIK_YERI));
    let ayni = ["assist.lua", "manifest.ini", "settings.ini"]
        .iter()
        .all(|d| fs::read(kay.join(d)).ok().is_some_and(|a| fs::read(hedef.join(d)).ok().as_ref() == Some(&a)));
    if ayni {
        return Ok(());
    }
    if hedef.is_dir() {
        fs::remove_dir_all(&hedef).map_err(|e| format!("{} silinemedi: {e}", hedef.display()))?;
    }
    kopyala(&kay, &hedef).map_err(|e| format!("Sürüş betiği kopyalanamadı: {e}"))
}

/// Yalniz kurulum kaydinda yazan ve bizim bildigimiz yerleri siler.
pub fn kaldir(oyun: &Path, belgeler: &Path) -> Result<(), String> {
    let kyt = kayit(belgeler);
    let m = fs::read_to_string(&kyt).map_err(|_| "Padok ile kurulmuş bir trafik modu bulunamadı.")?;
    let bilinen: Vec<String> = parcalar().iter().map(|(_, y)| y.to_string_lossy().replace('\\', "/")).collect();
    for s in m.lines().skip(1) {
        if !bilinen.iter().any(|b| b == s) {
            continue;
        }
        let y = oyun.join(s);
        let r = if y.is_dir() { fs::remove_dir_all(&y) } else if y.exists() { fs::remove_file(&y) } else { Ok(()) };
        r.map_err(|e| format!("{s} silinemedi: {e}"))?;
    }
    fs::remove_file(&kyt).map_err(|e| e.to_string())
}

/// Padok'un oyuna koyduğu her şeyi siler; kurulum kaydı olmasa da bilinen yerlere bakar.
pub fn hepsini_kaldir(oyun: &Path, belgeler: &Path) -> Result<(), String> {
    if kayit(belgeler).is_file() {
        kaldir(oyun, belgeler)?;
    }
    for (_, yer) in parcalar() {
        let y = oyun.join(&yer);
        let r = if y.is_dir() { fs::remove_dir_all(&y) } else if y.is_file() { fs::remove_file(&y) } else { Ok(()) };
        r.map_err(|e| format!("{} silinemedi: {e}", yer.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn kur_ve_kaldir_yalniz_kendi_dosyalarina_dokunur() {
        let g = std::env::temp_dir().join(format!("padok-kurulum-{}", std::process::id()));
        let (oyun, belge, kay) = (g.join("oyun"), g.join("belge"), g.join("icerik"));
        for k in ["extension/lua/new-modes/baska", "content/tracks/magione", "system/cfg/ppfilters"] {
            fs::create_dir_all(oyun.join(k)).unwrap();
        }
        fs::write(oyun.join("dwrite.dll"), "").unwrap();
        fs::write(oyun.join("system/cfg/ppfilters/default.ini"), "x").unwrap();
        fs::create_dir_all(kay.join("padok-trafik")).unwrap();
        fs::create_dir_all(kay.join("padok_cevreyolu/ai")).unwrap();
        fs::create_dir_all(kay.join("ppfilters")).unwrap();
        fs::create_dir_all(kay.join("padok-surus")).unwrap();
        fs::write(kay.join("padok-surus/assist.lua"), "--").unwrap();
        fs::write(kay.join("surum.txt"), "1.2.3\n").unwrap();
        fs::write(kay.join("padok-trafik/mode.lua"), "--").unwrap();
        fs::write(kay.join("padok-trafik/katalog.lua"), "return {}").unwrap();
        fs::write(kay.join("padok_cevreyolu/ai/fast_lane.ai"), "ai").unwrap();
        fs::write(kay.join("ppfilters/padok.ini"), "[COLOR]").unwrap();
        std::env::set_var("PADOK_ICERIK", &kay);
        // eski surumden kalan dosya silinmeli
        fs::create_dir_all(oyun.join("extension/lua/new-modes/padok-trafik")).unwrap();
        fs::write(oyun.join("extension/lua/new-modes/padok-trafik/eski.lua"), "").unwrap();

        assert_eq!(kur(&oyun, &belge, &|_| {}).unwrap(), 0);
        let d = durum(&oyun, &belge);
        assert_eq!((d.kurulu.as_str(), d.yeni.as_str(), d.csp, d.paket), ("1.2.3", "1.2.3", true, true));
        assert!(oyun.join("content/tracks/padok_cevreyolu/ai/fast_lane.ai").is_file());
        assert!(!oyun.join("extension/lua/new-modes/padok-trafik/eski.lua").exists());

        // kayda baskasi bir yol eklese bile silinmez
        let mut m = fs::read_to_string(kayit(&belge)).unwrap();
        m.push_str("content/tracks/magione\n");
        fs::write(kayit(&belge), m).unwrap();
        kaldir(&oyun, &belge).unwrap();
        assert!(!oyun.join("content/tracks/padok_cevreyolu").exists());
        assert!(!oyun.join("system/cfg/ppfilters/padok.ini").exists());
        assert!(oyun.join("system/cfg/ppfilters/default.ini").is_file());
        assert!(!oyun.join("extension/lua/mouse-steering/padok_surus").exists());
        assert!(oyun.join("content/tracks/magione").is_dir());
        assert!(oyun.join("extension/lua/new-modes/baska").is_dir());
        assert_eq!(durum(&oyun, &belge).kurulu, "");
        std::env::remove_var("PADOK_ICERIK");
        fs::remove_dir_all(&g).unwrap();
    }
}
