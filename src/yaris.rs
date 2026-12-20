//! Secimi oyunun okudugu race.ini dosyasina cevirir.

use crate::icerik::{Araba, Icerik, Pist};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fmt::Write};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Mod {
    Antrenman,
    Yaris,
    Hotlap,
    Drift,
    /// Padok Trafik: CSP oyun modu, pistte trafik akar.
    Trafik,
}

/// Oyun moduna race.ini [PADOK_TRAFIK] bolumuyle gecen ayarlar.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct TrafikAyar {
    pub arac: u32,
    /// km/sa: serit hizlarinin ortalamasi
    pub hiz: u32,
    /// yuzde
    pub agir: u32,
    /// makas atan surucu yuzdesi
    pub makas: u32,
    pub karsi: bool,
    pub ses: u32,
}

impl Default for TrafikAyar {
    fn default() -> Self {
        TrafikAyar { arac: 90, hiz: 100, agir: 18, makas: 12, karsi: true, ses: 100 }
    }
}

/// race.ini'de CSP'nin oyun modunu sectigi anahtarin degeri ve mod klasoru.
pub const TRAFIK_MODU: &str = "padok-trafik";

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Rakipler {
    Ayni,
    Benzer,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Zemin {
    Tozlu,
    Yesil,
    Hizli,
    Ideal,
}

impl Zemin {
    /// cfg/templates/tracks.ini icindeki DUSTY, GREEN, FAST, OPTIMUM degerleri:
    /// SESSION_START, SESSION_TRANSFER, RANDOMNESS, LAP_GAIN.
    fn degerler(self) -> [u32; 4] {
        match self {
            Zemin::Tozlu => [86, 50, 1, 30],
            Zemin::Yesil => [95, 90, 2, 132],
            Zemin::Hizli => [98, 80, 2, 700],
            Zemin::Ideal => [100, 100, 0, 1],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Secim {
    pub araba: String,
    /// Her araba icin son secilen kaplama.
    pub kaplamalar: HashMap<String, String>,
    pub pist: String,
    pub duzen: String,
    #[serde(rename = "mod")]
    pub mod_: Mod,
    pub tur: u32,
    pub rakip: u32,
    pub seviye: u32,
    pub rakipler: Rakipler,
    /// Gun icinde dakika: 8:00 = 480.
    pub dakika: u32,
    pub hava: String,
    pub sicaklik: i32,
    pub zemin: Zemin,
    pub trafik: TrafikAyar,
}

impl Default for Secim {
    fn default() -> Self {
        Secim {
            araba: String::new(),
            kaplamalar: HashMap::new(),
            pist: String::new(),
            duzen: String::new(),
            mod_: Mod::Antrenman,
            tur: 3,
            rakip: 7,
            seviye: 88,
            rakipler: Rakipler::Ayni,
            dakika: 13 * 60,
            hava: "3_clear".into(),
            sicaklik: 22,
            zemin: Zemin::Hizli,
            trafik: TrafikAyar::default(),
        }
    }
}

pub struct Surucu {
    pub ad: String,
    pub ulke: String,
    pub kod: String,
}

/// Rastgelelik yalniz rakip renkleri icin; kutuphane gerektirmiyor.
pub struct Zar(pub u64);

impl Zar {
    fn sec(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

pub fn asfalt_sicakligi(hava: f64, dakika: u32, katsayi: f64) -> f64 {
    let t = (f64::from(dakika) / 60.0 - 7.0) * 0.04167;
    let dalga = (-6.0 * t).exp() * (6.0 * t).sin() + 0.25;
    hava * (1.0 + 5.33332 * katsayi * (1.0 - t) * dalga * (0.9 * t).sin())
}

fn oran(a: &Araba) -> Option<f64> {
    Some(a.agirlik? / a.guc.filter(|g| *g > 0.0)?)
}

/// Guc/agirlik orani yakin olan ayni siniftan arabalar.
fn benzerler<'a>(icerik: &'a Icerik, ben: &'a Araba) -> Vec<&'a Araba> {
    let Some(b) = oran(ben) else { return vec![ben] };
    let l: Vec<&Araba> = icerik
        .arabalar
        .iter()
        .filter(|a| a.yarisci == ben.yarisci)
        .filter(|a| oran(a).is_some_and(|o| (o / b - 1.0).abs() < 0.15))
        .collect();
    if l.is_empty() { vec![ben] } else { l }
}

pub fn race_ini(
    s: &Secim,
    icerik: &Icerik,
    surucu: &Surucu,
    isimler: &[(String, String)],
    zar: &mut Zar,
) -> Result<String, String> {
    let araba = icerik.arabalar.iter().find(|a| a.id == s.araba).ok_or("Seçili araba oyunda bulunamadı.")?;
    let pist: &Pist = icerik
        .pistler
        .iter()
        .find(|p| p.id == s.pist && p.duzen == s.duzen)
        .ok_or("Seçili pist oyunda bulunamadı.")?;
    let hava = icerik
        .havalar
        .iter()
        .find(|h| h.id == s.hava)
        .or(icerik.havalar.first())
        .ok_or("Oyunda hava durumu bulunamadı.")?;
    let kaplama = s
        .kaplamalar
        .get(&araba.id)
        .filter(|k| araba.kaplamalar.iter().any(|x| x.id == **k))
        .or(araba.kaplamalar.first().map(|k| &k.id))
        .cloned()
        .unwrap_or_default();

    let yaris = s.mod_ == Mod::Yaris && !pist.yarissiz && !pist.drag;
    let rakip = if pist.drag {
        1
    } else if yaris {
        s.rakip.clamp(1, pist.pit.saturating_sub(1).max(1))
    } else {
        0
    };
    let seviye = s.seviye.clamp(70, 100);
    let tur = s.tur.clamp(1, 99);
    let trafik = s.mod_ == Mod::Trafik && !pist.drag;
    // Gece yalniz trafikte: oyunun kendi modlari gunduz icin ayarli.
    let dakika = if trafik { s.dakika.min(24 * 60 - 1) } else { s.dakika.clamp(8 * 60, 18 * 60) };
    let sicaklik = s.sicaklik.clamp(0, 36);
    let asfalt = asfalt_sicakligi(f64::from(sicaklik), dakika.clamp(8 * 60, 18 * 60), hava.katsayi).round();
    // Gunes acisi 13:00'te 0, saatte 16 derece. Oyun -80..80 disini kabul etmiyor; CSP tam degeri ayri okur.
    let gunes = (f64::from(dakika) / 60.0 - 13.0) * 16.0;
    let [bas, aktar, rast, kazanc] = s.zemin.degerler();
    let hotlap = s.mod_ == Mod::Hotlap && !pist.drag;

    let mut m = String::new();
    let mut b = |t: String| {
        let _ = write!(m, "{}\r\n", t.replace('\n', "\r\n"));
    };
    b(format!(
        "[HEADER]\nVERSION=2\n\n\
         [RACE]\nTRACK={}\nCONFIG_TRACK={}\nMODEL={}\nMODEL_CONFIG=\nCARS={}\nAI_LEVEL={seviye}\n\
         FIXED_SETUP=0\nPENALTIES={}\nSKIN={kaplama}\nDRIFT_MODE=0\nRACE_LAPS={tur}\nJUMP_START_PENALTY=0\n",
        pist.id, pist.duzen, araba.id, rakip + 1, u8::from(!trafik)
    ));
    if trafik {
        let t = &s.trafik;
        b(format!(
            "__CM_CUSTOM_MODE={TRAFIK_MODU}\n\n[PADOK_TRAFIK]\nARAC={}\nHIZ={}\nAGIR={}\nMAKAS={}\nKARSI={}\nSES={}\n",
            t.arac.clamp(6, 160),
            t.hiz.clamp(50, 160),
            t.agir.min(60),
            t.makas.min(60),
            u8::from(t.karsi),
            t.ses.min(200)
        ));
    }
    let g = u8::from(hotlap);
    b(format!(
        "[GHOST_CAR]\nRECORDING={g}\nPLAYING={g}\nSECONDS_ADVANTAGE=0\nLOAD={g}\nFILE=\nENABLED={g}\n\n\
         [REPLAY]\nFILENAME=\nACTIVE=0\n\n\
         [BENCHMARK]\nACTIVE=0\n\n[RESTART]\nACTIVE=0\n\n[OPTIONS]\nUSE_MPH=0\n\n\
         [REMOTE]\nACTIVE=0\nSERVER_IP=\nSERVER_PORT=\nNAME=\nTEAM=\nGUID=\nREQUESTED_CAR=\nPASSWORD=\n"
    ));
    let (en_cok, ilk) = if hotlap || s.mod_ == Mod::Drift { (1, 1) } else { (30, 0) };
    b(format!(
        "[LIGHTING]\nSUN_ANGLE={:.2}\n__CM_UNCLAMPED_SUN_ANGLE={gunes:.2}\nTIME_MULT=1.0\nCLOUD_SPEED=0.200\n\n\
         [WEATHER]\nNAME={}\n\n[TEMPERATURE]\nAMBIENT={sicaklik}\nROAD={asfalt}\n\n\
         [WIND]\nSPEED_KMH_MIN=0\nSPEED_KMH_MAX=0\nDIRECTION_DEG=0\n\n\
         [GROOVE]\nVIRTUAL_LAPS=10\nMAX_LAPS={en_cok}\nSTARTING_LAPS={ilk}\n\n\
         [DYNAMIC_TRACK]\nSESSION_START={bas}\nSESSION_TRANSFER={aktar}\nRANDOMNESS={rast}\nLAP_GAIN={kazanc}\n\n\
         [LAP_INVALIDATOR]\nALLOWED_TYRES_OUT=-1\n",
        gunes.clamp(-80.0, 80.0),
        hava.id
    ));
    b(if pist.drag {
        "[SESSION_0]\nNAME=Drag Race\nTYPE=7\nSPAWN_SET=START\nMATCHES=10\n".into()
    } else if yaris {
        format!(
            "[SESSION_0]\nNAME=Quick Race\nTYPE=3\nLAPS={tur}\nDURATION_MINUTES=0\n\
             SPAWN_SET=START\nSTARTING_POSITION={}\n",
            rakip + 1
        )
    } else {
        match s.mod_ {
            Mod::Hotlap => "[SESSION_0]\nNAME=Hotlap\nTYPE=4\nDURATION_MINUTES=0\nSPAWN_SET=HOTLAP_START\n",
            Mod::Drift => "[SESSION_0]\nNAME=Drift Session\nTYPE=6\nSPAWN_SET=PIT\n",
            _ => "[SESSION_0]\nNAME=Practice\nTYPE=1\nDURATION_MINUTES=0\nSPAWN_SET=PIT\n",
        }
        .into()
    });
    b(format!(
        "[CAR_0]\nMODEL=-\nMODEL_CONFIG=\nSKIN={kaplama}\nSETUP=\nBALLAST=0\nRESTRICTOR=0\n\
         DRIVER_NAME={}\nNATIONALITY={}\nNATION_CODE={}\n",
        surucu.ad, surucu.ulke, surucu.kod
    ));

    let havuz = match s.rakipler {
        Rakipler::Benzer => benzerler(icerik, araba),
        Rakipler::Ayni => vec![araba],
    };
    // Ayni renk ve isim pes pese gelmesin diye karistirilmis siradan veriyoruz.
    let mut isim: Vec<&(String, String)> = isimler.iter().collect();
    for i in (1..isim.len()).rev() {
        isim.swap(i, zar.sec(i + 1));
    }
    let kayma = zar.sec(64);
    for n in 1..=rakip as usize {
        let r = if havuz.len() == 1 { havuz[0] } else { havuz[zar.sec(havuz.len())] };
        let renk = if r.kaplamalar.is_empty() {
            String::new()
        } else {
            r.kaplamalar[(kayma + n) % r.kaplamalar.len()].id.clone()
        };
        let (ad, kod) = isim
            .get((n - 1) % isim.len().max(1))
            .map_or((format!("Rakip {n}"), String::new()), |(a, k)| (a.clone(), k.clone()));
        let ai = seviye.saturating_sub(zar.sec(7) as u32).max(70);
        b(format!(
            "[CAR_{n}]\nMODEL={}\nMODEL_CONFIG=\nSKIN={renk}\nSETUP=\nAI_LEVEL={ai}\nAI_AGGRESSION=0\n\
             BALLAST=0\nRESTRICTOR=0\nDRIVER_NAME={ad}\nNATIONALITY=\nNATION_CODE={kod}\n",
            r.id
        ));
    }
    Ok(m)
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::{icerik::Kaplama, ini::Ini};

    fn icerik() -> Icerik {
        let araba = |id: &str, guc, agirlik| Araba {
            id: id.into(),
            ad: id.into(),
            marka: "M".into(),
            yarisci: false,
            yil: None,
            guc: Some(guc),
            tork: None,
            agirlik: Some(agirlik),
            hiz: None,
            kaplamalar: ["a", "b"].map(|k| Kaplama { id: k.into(), ad: k.into() }).into(),
        };
        let pist = |id: &str, drag, yarissiz| Pist {
            id: id.into(),
            duzen: String::new(),
            ad: id.into(),
            ulke: String::new(),
            uzunluk: None,
            pit: 10,
            drag,
            yarissiz,
        };
        Icerik {
            arabalar: vec![araba("x", 500.0, 1500.0), araba("y", 520.0, 1500.0), araba("yavas", 100.0, 1200.0)],
            pistler: vec![pist("p", false, false), pist("d", true, false), pist("t", false, true)],
            havalar: vec![crate::icerik::Hava { id: "3_clear".into(), ad: "".into(), katsayi: 1.0 }],
        }
    }

    fn uret(s: Secim) -> Ini {
        let k = Surucu { ad: "Ben".into(), ulke: "T".into(), kod: "TUR".into() };
        Ini::oku(&race_ini(&s, &icerik(), &k, &[("Ali".into(), "TUR".into())], &mut Zar(7)).unwrap())
    }

    fn secim(pist: &str, mod_: Mod) -> Secim {
        Secim { araba: "x".into(), pist: pist.into(), mod_, rakip: 50, ..Default::default() }
    }

    #[test]
    fn yaris_pit_sayisini_asmaz() {
        let i = uret(secim("p", Mod::Yaris));
        assert_eq!(i.al("RACE", "CARS").unwrap(), "10");
        assert_eq!(i.al("SESSION_0", "TYPE").unwrap(), "3");
        assert_eq!(i.al("SESSION_0", "STARTING_POSITION").unwrap(), "10");
        assert_eq!(i.al("CAR_9", "MODEL").unwrap(), "x");
        assert!(i.al("CAR_10", "MODEL").is_none());
        assert_eq!(i.al("LIGHTING", "SUN_ANGLE").unwrap(), "0.00");
    }

    #[test]
    fn oturum_tipleri() {
        for (p, m, tip, sayi, yer) in [
            ("p", Mod::Antrenman, "1", "1", "PIT"),
            ("p", Mod::Hotlap, "4", "1", "HOTLAP_START"),
            ("p", Mod::Drift, "6", "1", "PIT"),
            ("d", Mod::Yaris, "7", "2", "START"),
            ("t", Mod::Yaris, "1", "1", "PIT"),
        ] {
            let i = uret(secim(p, m));
            assert_eq!(i.al("SESSION_0", "TYPE").unwrap(), tip, "{p} {m:?}");
            assert_eq!(i.al("RACE", "CARS").unwrap(), sayi, "{p} {m:?}");
            assert_eq!(i.al("SESSION_0", "SPAWN_SET").unwrap(), yer, "{p} {m:?}");
        }
    }

    #[test]
    fn trafik_modu_ve_gece() {
        let mut s = secim("p", Mod::Trafik);
        s.dakika = 22 * 60;
        s.trafik.arac = 500;
        let i = uret(s);
        assert_eq!(i.al("RACE", "__CM_CUSTOM_MODE").unwrap(), "padok-trafik");
        assert_eq!(i.al("RACE", "CARS").unwrap(), "1");
        assert_eq!(i.al("RACE", "PENALTIES").unwrap(), "0");
        assert_eq!(i.al("PADOK_TRAFIK", "ARAC").unwrap(), "160");
        assert_eq!(i.al("PADOK_TRAFIK", "KARSI").unwrap(), "1");
        assert_eq!(i.al("LIGHTING", "SUN_ANGLE").unwrap(), "80.00");
        assert_eq!(i.al("LIGHTING", "__CM_UNCLAMPED_SUN_ANGLE").unwrap(), "144.00");
        assert_eq!(i.al("SESSION_0", "TYPE").unwrap(), "1");
        let mut s = secim("p", Mod::Trafik);
        s.dakika = 3 * 60;
        let i = uret(s);
        assert_eq!(i.al("LIGHTING", "__CM_UNCLAMPED_SUN_ANGLE").unwrap(), "-160.00");
        assert_eq!(i.al("LIGHTING", "SUN_ANGLE").unwrap(), "-80.00");
        // drag pistinde trafik olmaz, diger modlar gece acilmaz
        let mut s = secim("p", Mod::Antrenman);
        s.dakika = 22 * 60;
        let i = uret(s);
        assert!(i.al("RACE", "__CM_CUSTOM_MODE").is_none());
        assert_eq!(i.al("LIGHTING", "SUN_ANGLE").unwrap(), "80.00");
        assert!(uret(secim("d", Mod::Trafik)).al("RACE", "__CM_CUSTOM_MODE").is_none());
    }

    #[test]
    fn benzer_rakipler_yavas_arabayi_almaz() {
        let i = uret(Secim { rakipler: Rakipler::Benzer, ..secim("p", Mod::Yaris) });
        for n in 1..10 {
            assert_ne!(i.al(&format!("CAR_{n}"), "MODEL").unwrap(), "yavas");
        }
    }

    #[test]
    fn bilinmeyen_icerik_reddedilir() {
        let k = Surucu { ad: "".into(), ulke: "".into(), kod: "".into() };
        let s = Secim { araba: "x\r\n[KOTU]".into(), ..secim("p", Mod::Yaris) };
        assert!(race_ini(&s, &icerik(), &k, &[], &mut Zar(1)).is_err());
    }

    /// Content Manager'in 19 Aralik'ta yazdigi degerler: 12 derece, 12:00, kapali hava, asfalt 11.
    #[test]
    fn asfalt_content_manager_ile_ayni() {
        assert_eq!(asfalt_sicakligi(12.0, 720, -0.3).round(), 11.0);
    }
}
