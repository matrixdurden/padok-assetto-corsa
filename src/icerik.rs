//! Oyunun content klasorunu tarar: arabalar, pistler, hava durumlari.

use crate::ini::Ini;
use serde::Serialize;
use serde_json::Value;
use std::{fs, path::Path};

#[derive(Serialize, Clone)]
pub struct Kaplama {
    pub id: String,
    pub ad: String,
}

#[derive(Serialize, Clone)]
pub struct Araba {
    pub id: String,
    pub ad: String,
    pub marka: String,
    pub yarisci: bool,
    pub yil: Option<i64>,
    pub guc: Option<f64>,
    pub tork: Option<f64>,
    pub agirlik: Option<f64>,
    pub hiz: Option<f64>,
    pub kaplamalar: Vec<Kaplama>,
}

#[derive(Serialize, Clone)]
pub struct Pist {
    pub id: String,
    /// Tek duzenli pistlerde bos.
    pub duzen: String,
    pub ad: String,
    pub ulke: String,
    pub uzunluk: Option<f64>,
    pub pit: u32,
    pub drag: bool,
    /// Tirmanis ya da drift pisti: rakipli yaris kurulamaz.
    pub yarissiz: bool,
}

#[derive(Serialize, Clone)]
pub struct Hava {
    pub id: String,
    pub ad: String,
    pub katsayi: f64,
}

#[derive(Serialize, Clone, Default)]
pub struct Icerik {
    pub arabalar: Vec<Araba>,
    pub pistler: Vec<Pist>,
    pub havalar: Vec<Hava>,
}

pub fn metin_oku(yol: &Path) -> Option<String> {
    let b = fs::read(yol).ok()?;
    Some(match String::from_utf8(b) {
        Ok(s) => s,
        // Eski dosyalar bazen Windows-1252 ile kaydedilmis.
        Err(e) => e.into_bytes().iter().map(|&c| c as char).collect(),
    })
}

/// Oyunun JSON'lari kurallara tam uymuyor: metin icinde ham satir sonu,
/// fazladan virgul. Ikisini de duzeltip oyle okuyoruz.
fn json_oku(yol: &Path) -> Option<Value> {
    json_coz(&metin_oku(yol)?)
}

fn json_coz(ham: &str) -> Option<Value> {
    let mut cikti = String::with_capacity(ham.len());
    let (mut metinde, mut kacis) = (false, false);
    for c in ham.trim_start_matches('\u{feff}').chars() {
        if metinde {
            if c.is_control() {
                cikti.push(' ');
                kacis = false;
                continue;
            }
            match c {
                _ if kacis => kacis = false,
                '\\' => kacis = true,
                '"' => metinde = false,
                _ => {}
            }
        } else if c == '"' {
            metinde = true;
        } else if c == ']' || c == '}' {
            let kirpik = cikti.trim_end();
            if kirpik.ends_with(',') {
                cikti.truncate(kirpik.len() - 1);
            }
        }
        cikti.push(c);
    }
    serde_json::from_str(&cikti).ok()
}

/// "550bhp", "1,620 kg", 550 gibi degerlerden ilk sayiyi alir.
fn sayi(v: &Value) -> Option<f64> {
    if let Some(n) = v.as_f64() {
        return Some(n);
    }
    let s = v.as_str()?;
    let s = &s[s.find(|c: char| c.is_ascii_digit())?..];
    let son = s.find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',').unwrap_or(s.len());
    let parca = s[..son].trim_end_matches(['.', ',']);
    // "1,620" ve "2.507" binlik ayiracli; "3.5" ondalikli.
    let ayirac = parca.rfind(['.', ',']);
    match ayirac {
        Some(i) if parca.len() - i == 4 => parca.replace(['.', ','], "").parse().ok(),
        _ => parca.replace(',', ".").parse().ok(),
    }
}

fn yazi(v: &Value, alan: &str) -> String {
    v[alan].as_str().unwrap_or("").trim().to_string()
}

fn klasorler(yol: &Path) -> Vec<String> {
    let mut l: Vec<String> = fs::read_dir(yol)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    l.sort();
    l
}

fn kn5_var(yol: &Path) -> bool {
    fs::read_dir(yol)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| e.path().extension().is_some_and(|u| u.eq_ignore_ascii_case("kn5")))
}

fn araba_oku(kok: &Path, id: &str) -> Option<Araba> {
    let yol = kok.join(id);
    // Sahip olunmayan DLC'lerin klasorunde yalniz tanitim resmi var, model yok.
    if !kn5_var(&yol) {
        return None;
    }
    let v = json_oku(&yol.join("ui/ui_car.json")).unwrap_or(Value::Null);
    let mut kaplamalar: Vec<(i64, Kaplama)> = klasorler(&yol.join("skins"))
        .into_iter()
        .map(|s| {
            let j = json_oku(&yol.join("skins").join(&s).join("ui_skin.json")).unwrap_or(Value::Null);
            let ad = yazi(&j, "skinname");
            let ad = if ad.is_empty() { s.replace('_', " ") } else { ad };
            (-(sayi(&j["priority"]).unwrap_or(0.0) as i64), Kaplama { id: s, ad })
        })
        .collect();
    kaplamalar.sort_by_key(|(oncelik, _)| *oncelik);
    let ad = yazi(&v, "name");
    let ozellik = &v["specs"];
    Some(Araba {
        ad: if ad.is_empty() { id.to_string() } else { ad },
        marka: yazi(&v, "brand"),
        yarisci: yazi(&v, "class").eq_ignore_ascii_case("race"),
        yil: v["year"].as_i64(),
        guc: sayi(&ozellik["bhp"]),
        tork: sayi(&ozellik["torque"]),
        agirlik: sayi(&ozellik["weight"]),
        hiz: sayi(&ozellik["topspeed"]),
        kaplamalar: kaplamalar.into_iter().map(|(_, k)| k).collect(),
        id: id.to_string(),
    })
}

fn pist_oku(kok: &Path, id: &str) -> Vec<Pist> {
    let yol = kok.join(id);
    if !kn5_var(&yol) {
        return vec![];
    }
    let ui = yol.join("ui");
    let mut duzenler: Vec<String> = klasorler(&ui)
        .into_iter()
        .filter(|d| ui.join(d).join("ui_track.json").is_file())
        .collect();
    if duzenler.is_empty() {
        duzenler.push(String::new());
    }
    duzenler
        .into_iter()
        .map(|duzen| {
            let v = json_oku(&ui.join(&duzen).join("ui_track.json")).unwrap_or(Value::Null);
            let ad = yazi(&v, "name");
            // Uzunluk cogu dosyada metre, bazilarinda kilometre.
            let uzunluk = sayi(&v["length"]).map(|u| if u < 100.0 { u * 1000.0 } else { u });
            Pist {
                ad: if ad.is_empty() { id.to_string() } else { ad },
                ulke: yazi(&v, "country"),
                uzunluk,
                pit: sayi(&v["pitboxes"]).map_or(1, |p| p as u32).max(1),
                drag: id == "ks_drag",
                yarissiz: v["tags"].as_array().into_iter().flatten().filter_map(Value::as_str).any(|t| {
                    ["a2b", "hillclimb", "#drift"].contains(&t.to_lowercase().as_str())
                }),
                id: id.to_string(),
                duzen,
            }
        })
        .collect()
}

fn hava_adi(id: &str, asil: String) -> String {
    match id {
        "1_heavy_fog" => "Yoğun sis".into(),
        "2_light_fog" => "Hafif sis".into(),
        "3_clear" => "Açık".into(),
        "4_mid_clear" => "Çoğunlukla açık".into(),
        "5_light_clouds" => "Az bulutlu".into(),
        "6_mid_clouds" => "Bulutlu".into(),
        "7_heavy_clouds" => "Kapalı".into(),
        _ if asil.is_empty() => id.into(),
        _ => asil,
    }
}

pub fn tara(oyun: &Path) -> Icerik {
    let c = oyun.join("content");
    let arabalar_kok = c.join("cars");
    let mut arabalar: Vec<Araba> =
        klasorler(&arabalar_kok).iter().filter_map(|id| araba_oku(&arabalar_kok, id)).collect();
    arabalar.sort_by_key(|a| (a.marka.to_lowercase(), a.ad.to_lowercase()));

    let pist_kok = c.join("tracks");
    let mut pistler: Vec<Pist> =
        klasorler(&pist_kok).iter().flat_map(|id| pist_oku(&pist_kok, id)).collect();
    pistler.sort_by_key(|p| (p.drag, p.ad.to_lowercase()));

    let hava_kok = c.join("weather");
    let havalar = klasorler(&hava_kok)
        .into_iter()
        .filter_map(|id| {
            let i = Ini::oku(&metin_oku(&hava_kok.join(&id).join("weather.ini"))?);
            Some(Hava {
                ad: hava_adi(&id, i.al("LAUNCHER", "NAME").unwrap_or_default()),
                katsayi: i
                    .al("LAUNCHER", "TEMPERATURE_COEFF")
                    .and_then(|k| k.parse().ok())
                    .unwrap_or(1.0),
                id,
            })
        })
        .collect();

    Icerik { arabalar, pistler, havalar }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn bozuk_json() {
        let v = json_coz("\u{feff}{\"a\": \"bir\r\n\tiki \\\"x\\\"\", \"b\": [1, 2, ], }").unwrap();
        assert_eq!(v["a"], "bir   iki \"x\"");
        assert_eq!(v["b"][1], 2);
    }

    #[test]
    fn sayilar() {
        let s = |m: &str| sayi(&Value::from(m));
        assert_eq!(s("550bhp"), Some(550.0));
        assert_eq!(s("1,620 kg"), Some(1620.0));
        assert_eq!(s("2.507 m"), Some(2507.0));
        assert_eq!(s("3.5s 0-100"), Some(3.5));
        assert_eq!(s("---"), None);
    }

    /// Kurulu oyun varsa gercek veriyle de dener.
    #[test]
    fn gercek_kurulum() {
        let Some(oyun) = crate::oyun_klasoru() else { return };
        let i = tara(&oyun);
        assert!(i.arabalar.len() > 10 && i.pistler.len() > 5 && !i.havalar.is_empty());
        for a in &i.arabalar {
            assert!(!a.marka.is_empty(), "{} markasiz", a.id);
            assert!(!a.kaplamalar.is_empty(), "{} kaplamasiz", a.id);
            assert!(a.guc.is_some(), "{} gucu yok", a.id);
        }
        // LaFerrari nin agirligi oyunun kendi dosyasinda da bos ("--kg").
        assert!(i.arabalar.iter().filter(|a| a.agirlik.is_none()).count() <= 3);
        for p in &i.pistler {
            assert!(p.uzunluk.is_some(), "{} {} uzunlugu yok", p.id, p.duzen);
            println!("{} / {} / {:?} / pit {}", p.ad, p.duzen, p.uzunluk, p.pit);
        }
    }
}
