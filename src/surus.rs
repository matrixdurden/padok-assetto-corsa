//! Klavye sürüşü: direksiyon yöntemi, vites ve Padok Sürüş betiğinin ayarları.
//!
//! "Padok" direksiyonu, CSP'nin fare direksiyonu betiği olarak çalışan
//! `extension/lua/mouse-steering/padok_surus` betiğidir; manifestindeki MOUSELESS sayesinde
//! fare kapalıyken klavyenin direksiyon, gaz, fren ve vites girdisini devralır.
//! Manuel viteste vites tuşlarını da betik okur: oyunun kendi vites tuşları o sürede boşaltılır,
//! betiğin ayar dosyasına taşınır ve başka bir yönteme geçince geri konur.

use crate::ini::Ini;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const BETIK: &str = "padok_surus";
pub const BETIK_YERI: &str = "extension/lua/mouse-steering/padok_surus";
pub const GENEL: &str = "extension/general.ini";
pub const BETIK_AYAR: &str = "extension/state/lua/mouse_steering/padok_surus__settings.ini";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Surus {
    /// padok | oyun | fare
    pub direksiyon: String,
    /// otomatik | manuel
    pub vites: String,
    /// Direksiyon tepki hızı, 0,5–2
    pub hiz: f64,
    /// Hıza göre sınırlama, 0–1
    pub yardim: f64,
    /// Otomatik karşı direksiyon, 0–1
    pub karsi: f64,
    /// Çekiş yardımı, 0–1
    pub cekis: f64,
    /// Dururken frene basılı tutunca geri vites
    pub geri: bool,
    /// Betik oyun klasöründe kurulu mu
    pub kurulu: bool,
}

/// Okunacak ve yazılacak dosyalar; main.rs bunları cfg klasöründen verir.
pub struct Dosyalar {
    pub controls: Ini,
    pub assists: Ini,
    pub genel: Ini,
    pub betik: Ini,
}

fn sayi(i: &Ini, b: &str, k: &str, yoksa: f64) -> f64 {
    i.al(b, k).and_then(|d| d.parse().ok()).filter(|d: &f64| d.is_finite()).unwrap_or(yoksa)
}

fn tus(i: &Ini, b: &str, k: &str) -> Option<u32> {
    crate::tus_kodu(&i.al(b, k)?)
}

pub fn betik_kurulu(oyun: &Path) -> bool {
    oyun.join(BETIK_YERI).join("assist.lua").is_file()
}

pub fn oku(d: &Dosyalar, oyun: &Path) -> Surus {
    let kurulu = betik_kurulu(oyun);
    let padok = kurulu
        && d.genel.al("CONTROL_MOUSE_STEERING", "USE_SCRIPT").as_deref() == Some("1")
        && d.genel.al("CONTROL_MOUSE_STEERING", "IMPLEMENTATION").as_deref() == Some(BETIK);
    let fare = d.controls.al("KEYBOARD", "MOUSE_STEER").as_deref() == Some("1");
    let b = &d.betik;
    Surus {
        direksiyon: if padok { "padok" } else if fare { "fare" } else { "oyun" }.into(),
        vites: if d.assists.al("ASSISTS", "AUTO_SHIFTER").as_deref() == Some("0") { "manuel" } else { "otomatik" }.into(),
        hiz: sayi(b, "DIREKSIYON", "HIZ", 1.0),
        yardim: sayi(b, "DIREKSIYON", "YARDIM", 1.0),
        karsi: sayi(b, "DIREKSIYON", "KARSI", 1.0),
        cekis: sayi(b, "PEDAL", "CEKIS", 0.7),
        geri: b.al("VITES", "GERI").as_deref() != Some("0"),
        kurulu,
    }
}

/// Manuel vites ve Padok direksiyonu birlikte seçiliyse vites tuşlarını betik okur.
pub fn tuslar_betikte(s: &Surus) -> bool {
    s.direksiyon == "padok" && s.vites == "manuel"
}

/// Vites tuşları: (controls.ini bölümü, betik ayarı)
pub const VITES_TUSLARI: [(&str, &str); 2] = [("GEARUP", "YUKARI"), ("GEARDN", "ASAGI")];

/// Yeni ayarları dosyalara uygular. Betiğin kurulu olduğunu çağıran sağlar.
pub fn uygula(d: &mut Dosyalar, s: &Surus) {
    let bizim = d.genel.al("CONTROL_MOUSE_STEERING", "IMPLEMENTATION").as_deref() == Some(BETIK);
    match s.direksiyon.as_str() {
        "padok" => {
            d.genel.yaz("CONTROL_MOUSE_STEERING", "USE_SCRIPT", "1");
            d.genel.yaz("CONTROL_MOUSE_STEERING", "IMPLEMENTATION", BETIK);
            d.controls.yaz("KEYBOARD", "MOUSE_STEER", "0");
        }
        yontem => {
            // Başka bir fare betiği seçilmişse ona dokunma.
            if bizim {
                d.genel.yaz("CONTROL_MOUSE_STEERING", "USE_SCRIPT", "0");
            }
            d.controls.yaz("KEYBOARD", "MOUSE_STEER", if yontem == "fare" { "1" } else { "0" });
        }
    }
    if s.vites == "manuel" {
        d.assists.yaz("ASSISTS", "AUTO_SHIFTER", "0");
        d.assists.yaz("ASSISTS", "AUTO_CLUTCH", "1");
        d.assists.yaz("ASSISTS", "AUTO_BLIP", "1");
    } else {
        d.assists.yaz("ASSISTS", "AUTO_SHIFTER", "1");
    }

    for (bolum, ayar) in VITES_TUSLARI {
        let oyunda = tus(&d.controls, bolum, "KEY");
        let betikte = tus(&d.betik, "VITES", ayar);
        if tuslar_betikte(s) {
            if let Some(k) = oyunda {
                d.betik.yaz("VITES", ayar, &k.to_string());
                d.controls.yaz(bolum, "KEY", "-1");
            }
        } else if let (None, Some(k)) = (oyunda, betikte) {
            d.controls.yaz(bolum, "KEY", &format!("0x{k:02X}"));
            d.betik.yaz("VITES", ayar, "-1");
        }
    }

    let b = &mut d.betik;
    let ondalik = |x: f64, en_az: f64, en_cok: f64| format!("{}", (x.clamp(en_az, en_cok) * 100.0).round() / 100.0);
    b.yaz("DIREKSIYON", "HIZ", &ondalik(s.hiz, 0.5, 2.0));
    b.yaz("DIREKSIYON", "YARDIM", &ondalik(s.yardim, 0.0, 1.0));
    b.yaz("DIREKSIYON", "KARSI", &ondalik(s.karsi, 0.0, 1.0));
    b.yaz("PEDAL", "CEKIS", &ondalik(s.cekis, 0.0, 1.0));
    b.yaz("VITES", "GERI", if s.geri { "1" } else { "0" });
    b.yaz("VITES", "OTOMATIK", if s.vites == "manuel" { "0" } else { "1" });
    b.yaz("VITES", "AKILLI", "1");
    b.yaz("TEST", "SENARYO", "0");
}

/// Kaldırırken: oyunun kendi direksiyonuna ve vites tuşlarına dön.
pub fn birak(d: &mut Dosyalar, oyun: &Path) {
    let mut s = oku(d, oyun);
    if s.direksiyon == "padok" {
        s.direksiyon = "oyun".into();
    }
    // Vites tuşlarını geri koymak için uygula'yı, otomatik/manuel seçimini koruyarak çağır.
    let vites = d.assists.al("ASSISTS", "AUTO_SHIFTER");
    uygula(d, &s);
    if let Some(v) = vites {
        d.assists.yaz("ASSISTS", "AUTO_SHIFTER", &v);
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    fn dosyalar() -> Dosyalar {
        Dosyalar {
            controls: Ini::oku("[KEYBOARD]\nMOUSE_STEER=0\n[GEARUP]\nKEY=0x45 ; E\n[GEARDN]\nKEY=0x51 ; Q\n"),
            assists: Ini::oku("[ASSISTS]\nAUTO_SHIFTER=1\nAUTO_CLUTCH=0\n"),
            genel: Ini::oku(""),
            betik: Ini::oku(""),
        }
    }

    #[test]
    fn manuelde_vites_tuslari_betige_gecer_ve_geri_gelir() {
        let oyun = Path::new("C:/yok");
        let mut d = dosyalar();
        let mut s = oku(&d, oyun);
        assert_eq!((s.direksiyon.as_str(), s.vites.as_str()), ("oyun", "otomatik"));
        s.direksiyon = "padok".into();
        s.vites = "manuel".into();
        uygula(&mut d, &s);
        assert_eq!(d.controls.al("GEARUP", "KEY").as_deref(), Some("-1"));
        assert_eq!(d.betik.al("VITES", "YUKARI").as_deref(), Some("69"));
        assert_eq!(d.betik.al("VITES", "ASAGI").as_deref(), Some("81"));
        assert_eq!(d.assists.al("ASSISTS", "AUTO_SHIFTER").as_deref(), Some("0"));
        assert_eq!(d.assists.al("ASSISTS", "AUTO_CLUTCH").as_deref(), Some("1"));
        assert_eq!(d.genel.al("CONTROL_MOUSE_STEERING", "IMPLEMENTATION").as_deref(), Some(BETIK));

        // ikinci kez uygulamak tuşları kaybetmez
        uygula(&mut d, &s);
        assert_eq!(d.betik.al("VITES", "YUKARI").as_deref(), Some("69"));

        s.direksiyon = "fare".into();
        uygula(&mut d, &s);
        assert_eq!(d.controls.al("GEARUP", "KEY").as_deref(), Some("0x45"));
        assert_eq!(d.controls.al("GEARDN", "KEY").as_deref(), Some("0x51"));
        assert_eq!(d.controls.al("KEYBOARD", "MOUSE_STEER").as_deref(), Some("1"));
        assert_eq!(d.genel.al("CONTROL_MOUSE_STEERING", "USE_SCRIPT").as_deref(), Some("0"));
    }

    #[test]
    fn baska_fare_betigine_dokunmaz() {
        let mut d = dosyalar();
        d.genel = Ini::oku("[CONTROL_MOUSE_STEERING]\nUSE_SCRIPT=1\nIMPLEMENTATION=wooting\n");
        let s = oku(&d, Path::new("C:/yok"));
        uygula(&mut d, &s);
        assert_eq!(d.genel.al("CONTROL_MOUSE_STEERING", "USE_SCRIPT").as_deref(), Some("1"));
    }
}
