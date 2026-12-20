#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dlss;
mod guncelle;
mod icerik;
mod ini;
mod kurulum;
mod surus;
mod trafik;
mod yaris;

use icerik::{metin_oku, tara, Icerik};
use ini::Ini;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{
    http::{Response, StatusCode},
    AppHandle, Emitter, Manager, State,
};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};
use yaris::{race_ini, Secim, Surucu, Zar};

pub const PENCERESIZ: u32 = 0x0800_0000;

struct Uygulama {
    oyun: PathBuf,
    belgeler: PathBuf,
    icerik: Mutex<Icerik>,
    /// Ayni anda iki kez baslatmayi engeller.
    calisiyor: Mutex<bool>,
    guncelleme: Mutex<GuncellemeDurum>,
}

#[derive(Serialize, Clone, Default)]
struct GuncellemeDurum {
    /// bos | denetleniyor | guncel | indiriliyor | hazir | hata
    asama: String,
    mesaj: String,
    surum: String,
    yeni: String,
}

impl Uygulama {
    fn cfg(&self, ad: &str) -> PathBuf {
        self.belgeler.join("cfg").join(ad)
    }
    fn kendi(&self) -> PathBuf {
        self.belgeler.join("padok")
    }
    fn ini(&self, ad: &str) -> Ini {
        Ini::oku(&metin_oku(&self.cfg(ad)).unwrap_or_default())
    }
    /// Oyun dosyasini yazar. Ilk yazmadan once asli padok/ilk-yedek altina kopyalanir.
    fn cfg_yaz(&self, ad: &str, metin: &str) -> Result<(), String> {
        let hedef = self.cfg(ad);
        let yedek = self.kendi().join("ilk-yedek").join(ad);
        if hedef.exists() && !yedek.exists() {
            fs::create_dir_all(yedek.parent().unwrap())
                .and_then(|()| fs::copy(&hedef, &yedek).map(|_| ()))
                .map_err(|e| format!("{ad} yedeklenemedi, bu yüzden değiştirilmedi: {e}"))?;
        }
        atomik_yaz(&hedef, metin).map_err(|e| format!("{ad} yazılamadı: {e}"))
    }
}

fn atomik_yaz(hedef: &Path, metin: &str) -> std::io::Result<()> {
    fs::create_dir_all(hedef.parent().unwrap())?;
    let gecici = hedef.with_extension("padok-tmp");
    fs::write(&gecici, metin)?;
    fs::rename(&gecici, hedef)
}

pub fn steam_klasoru() -> Option<PathBuf> {
    let k = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam").ok()?;
    Some(PathBuf::from(k.get_value::<String, _>("SteamPath").ok()?.replace('/', "\\")))
}

pub fn oyun_klasoru() -> Option<PathBuf> {
    // Kurulum testleri icin baska bir oyun klasoru verilebilir.
    if let Some(o) = std::env::var_os("PADOK_OYUN") {
        return Some(PathBuf::from(o)).filter(|o| o.join("acs.exe").is_file());
    }
    let steam = steam_klasoru()?;
    let mut kitapliklar = vec![steam.clone()];
    let vdf = metin_oku(&steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    kitapliklar.extend(vdf.lines().filter_map(|s| {
        let p: Vec<&str> = s.split('"').collect();
        (p.get(1) == Some(&"path")).then(|| PathBuf::from(p[3].replace(r"\\", r"\")))
    }));
    kitapliklar
        .into_iter()
        .map(|k| k.join(r"steamapps\common\assettocorsa"))
        .find(|o| o.join("acs.exe").is_file())
}

fn islem_var(filtre: &str) -> bool {
    Command::new("tasklist")
        .args(["/FO", "CSV", "/NH", "/FI", filtre])
        .creation_flags(PENCERESIZ)
        .output()
        .is_ok_and(|c| c.stdout.first() == Some(&b'"'))
}

fn steam_acik() -> bool {
    islem_var("IMAGENAME eq steam.exe")
}

/// Steam kapaninca kayit defterindeki degerler kaldigi icin islemi de dogruluyoruz.
fn steam_girisli() -> bool {
    let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam\ActiveProcess") else {
        return false;
    };
    let pid: u32 = k.get_value("pid").unwrap_or(0);
    let kullanici: u32 = k.get_value("ActiveUser").unwrap_or(0);
    pid != 0 && kullanici != 0 && islem_var(&format!("PID eq {pid}"))
}

// ---- Kontroller ve yardimlar ----

/// Arayuzun degistirebilecegi tuslar: bolum, alan.
const TUSLAR: &[(&str, &str)] = &[
    ("KEYBOARD", "GAS"),
    ("KEYBOARD", "BRAKE"),
    ("KEYBOARD", "LEFT"),
    ("KEYBOARD", "RIGHT"),
    ("GEARUP", "KEY"),
    ("GEARDN", "KEY"),
    ("HANDBRAKE", "KEY"),
    ("ACTION_CHANGE_CAMERA", "KEY"),
    ("GLANCELEFT", "KEY"),
    ("GLANCERIGHT", "KEY"),
    ("GLANCEBACK", "KEY"),
    ("ACTION_HEADLIGHTS", "KEY"),
    ("ACTION_HEADLIGHTS_FLASH", "KEY"),
    ("ACTION_HORN", "KEY"),
    ("DRS", "KEY"),
    ("KERS", "KEY"),
    ("ABSUP", "KEY"),
    ("ABSDN", "KEY"),
    ("TCUP", "KEY"),
    ("TCDN", "KEY"),
];

/// Sayisal ayarlar: dosya, bolum, alan, en az, en cok.
const SAYILAR: &[(&str, &str, &str, f64, f64)] = &[
    ("controls.ini", "KEYBOARD", "STEERING_SPEED", 0.2, 5.0),
    ("controls.ini", "KEYBOARD", "STEERING_OPPOSITE_DIRECTION_SPEED", 0.2, 5.0),
    ("controls.ini", "KEYBOARD", "STEER_RESET_SPEED", 0.2, 5.0),
    ("controls.ini", "KEYBOARD", "MOUSE_STEER", 0.0, 1.0),
    ("controls.ini", "KEYBOARD", "MOUSE_SPEED", 0.01, 1.0),
    ("controls.ini", "X360", "STEER_GAMMA", 1.0, 5.0),
    ("controls.ini", "X360", "STEER_DEADZONE", 0.0, 0.4),
    ("controls.ini", "X360", "STEER_SPEED", 0.05, 1.0),
    ("controls.ini", "X360", "SPEED_SENSITIVITY", 0.0, 1.0),
    ("controls.ini", "X360", "RUMBLE_INTENSITY", 0.0, 1.0),
    ("assists.ini", "ASSISTS", "ABS", 0.0, 2.0),
    ("assists.ini", "ASSISTS", "TRACTION_CONTROL", 0.0, 2.0),
    ("assists.ini", "ASSISTS", "STABILITY_CONTROL", 0.0, 100.0),
    ("assists.ini", "ASSISTS", "AUTO_SHIFTER", 0.0, 1.0),
    ("assists.ini", "ASSISTS", "AUTO_CLUTCH", 0.0, 1.0),
    ("assists.ini", "ASSISTS", "AUTO_BLIP", 0.0, 1.0),
    ("assists.ini", "ASSISTS", "AUTO_BRAKE", 0.0, 1.0),
    ("assists.ini", "ASSISTS", "IDEAL_LINE", 0.0, 1.0),
    ("assists.ini", "ASSISTS", "DAMAGE", 0.0, 100.0),
    ("assists.ini", "ASSISTS", "TYRE_WEAR", 0.0, 1.0),
    ("assists.ini", "ASSISTS", "FUEL_RATE", 0.0, 1.0),
    ("assists.ini", "ASSISTS", "TYRE_BLANKETS", 0.0, 1.0),
];

#[derive(Serialize)]
struct Tus {
    bolum: String,
    alan: String,
    /// Windows sanal tus kodu; atanmamissa yok.
    kod: Option<u32>,
    etiket: String,
}

#[derive(Serialize)]
struct Sayi {
    bolum: String,
    alan: String,
    deger: f64,
    en_az: f64,
    en_cok: f64,
}

#[derive(Serialize)]
struct Kontroller {
    yontem: String,
    tuslar: Vec<Tus>,
    sayilar: Vec<Sayi>,
}

pub fn tus_kodu(metin: &str) -> Option<u32> {
    let m = metin.trim();
    let kod = match m.strip_prefix("0x").or(m.strip_prefix("0X")) {
        Some(h) => u32::from_str_radix(h, 16).ok()?,
        None => m.parse().ok()?,
    };
    (1..=0xFE).contains(&kod).then_some(kod)
}

fn surus_dosyalari(u: &Uygulama) -> surus::Dosyalar {
    surus::Dosyalar {
        controls: u.ini("controls.ini"),
        assists: u.ini("assists.ini"),
        genel: u.ini(surus::GENEL),
        betik: u.ini(surus::BETIK_AYAR),
    }
}

/// Manuel vites ve Padok direksiyonu seçiliyken vites tuşları betiğin ayarındadır.
fn betik_vites_ayari(u: &Uygulama, bolum: &str, alan: &str) -> Option<&'static str> {
    if alan != "KEY" {
        return None;
    }
    let ayar = surus::VITES_TUSLARI.iter().find(|(b, _)| *b == bolum)?.1;
    surus::tuslar_betikte(&surus::oku(&surus_dosyalari(u), &u.oyun)).then_some(ayar)
}

fn kontrolleri_oku(u: &Uygulama) -> Kontroller {
    let c = u.ini("controls.ini");
    let a = u.ini("assists.ini");
    let betik = u.ini(surus::BETIK_AYAR);
    Kontroller {
        yontem: c.al("HEADER", "INPUT_METHOD").unwrap_or_else(|| "KEYBOARD".into()),
        tuslar: TUSLAR
            .iter()
            .map(|(b, k)| {
                if let Some(ayar) = betik_vites_ayari(u, b, k) {
                    let kod = betik.al("VITES", ayar).and_then(|d| tus_kodu(&d));
                    return Tus { bolum: (*b).into(), alan: (*k).into(), kod, etiket: String::new() };
                }
                let (d, etiket) = c.al_yorumlu(b, k).unwrap_or_default();
                Tus { bolum: (*b).into(), alan: (*k).into(), kod: tus_kodu(&d), etiket }
            })
            .collect(),
        sayilar: SAYILAR
            .iter()
            .filter_map(|(dosya, b, k, en_az, en_cok)| {
                let i = if *dosya == "assists.ini" { &a } else { &c };
                let deger = i.al(b, k)?.parse().ok()?;
                Some(Sayi { bolum: (*b).into(), alan: (*k).into(), deger, en_az: *en_az, en_cok: *en_cok })
            })
            .collect(),
    }
}

#[tauri::command]
fn kontroller(u: State<Uygulama>) -> Kontroller {
    kontrolleri_oku(&u)
}

#[tauri::command]
fn yontem_yaz(u: State<Uygulama>, yontem: String) -> Result<(), String> {
    if !["KEYBOARD", "X360"].contains(&yontem.as_str()) {
        return Err("Bilinmeyen kontrol yöntemi.".into());
    }
    let mut i = u.ini("controls.ini");
    i.yaz("HEADER", "INPUT_METHOD", &yontem);
    u.cfg_yaz("controls.ini", &i.metin())
}

#[tauri::command]
fn tus_yaz(u: State<Uygulama>, bolum: String, alan: String, kod: Option<u32>, etiket: String) -> Result<(), String> {
    if !TUSLAR.contains(&(bolum.as_str(), alan.as_str())) || kod.is_some_and(|k| !(1..=0xFE).contains(&k)) {
        return Err("Bu tuş atanamıyor.".into());
    }
    if let Some(ayar) = betik_vites_ayari(&u, &bolum, &alan) {
        let mut b = u.ini(surus::BETIK_AYAR);
        b.yaz("VITES", ayar, &kod.map_or("-1".into(), |k| k.to_string()));
        return u.cfg_yaz(surus::BETIK_AYAR, &b.metin());
    }
    let etiket: String = etiket.chars().filter(|c| !c.is_control() && *c != ';').take(20).collect();
    let mut i = u.ini("controls.ini");
    i.yaz(&bolum, &alan, &kod.map_or("-1".into(), |k| format!("0x{k:02X} ; {etiket}")));
    u.cfg_yaz("controls.ini", &i.metin())
}

#[tauri::command]
fn sayi_yaz(u: State<Uygulama>, bolum: String, alan: String, deger: f64) -> Result<(), String> {
    let (dosya, _, _, en_az, en_cok) = SAYILAR
        .iter()
        .find(|(_, b, k, _, _)| *b == bolum && *k == alan)
        .ok_or("Bilinmeyen ayar.")?;
    if !deger.is_finite() {
        return Err("Geçersiz değer.".into());
    }
    let d = (deger.clamp(*en_az, *en_cok) * 1000.0).round() / 1000.0;
    let mut i = u.ini(dosya);
    i.yaz(&bolum, &alan, &d.to_string());
    u.cfg_yaz(dosya, &i.metin())
}

// ---- Klavye surusu ----

#[tauri::command]
fn surus_oku(u: State<Uygulama>) -> surus::Surus {
    surus::oku(&surus_dosyalari(&u), &u.oyun)
}

#[tauri::command]
fn surus_yaz(u: State<Uygulama>, ayar: surus::Surus) -> Result<surus::Surus, String> {
    if !["padok", "oyun", "fare"].contains(&ayar.direksiyon.as_str()) || !["otomatik", "manuel"].contains(&ayar.vites.as_str()) {
        return Err("Bilinmeyen sürüş ayarı.".into());
    }
    if ayar.direksiyon == "padok" {
        kurulum::betik_kur(&u.oyun)?;
    }
    let mut d = surus_dosyalari(&u);
    surus::uygula(&mut d, &ayar);
    u.cfg_yaz("controls.ini", &d.controls.metin())?;
    u.cfg_yaz("assists.ini", &d.assists.metin())?;
    u.cfg_yaz(surus::GENEL, &d.genel.metin())?;
    u.cfg_yaz(surus::BETIK_AYAR, &d.betik.metin())?;
    Ok(surus::oku(&surus_dosyalari(&u), &u.oyun))
}

// ---- Grafik: DLSS 5 ----

async fn arkada<T: Send + 'static>(app: AppHandle, f: impl FnOnce(&Uygulama) -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || f(&app.state::<Uygulama>())).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn dlss_durum(app: AppHandle) -> Result<dlss::Durum, String> {
    arkada(app, |u| dlss::durum(&u.belgeler, &u.ini(dlss::GRAFIK))).await
}

/// Bilgisayardaki oyunlarda imzalı DLSS dosyalarını arar ve Padok'un klasörüne kopyalar.
#[tauri::command]
async fn dlss_ara(app: AppHandle) -> Result<dlss::Durum, String> {
    arkada(app, |u| {
        let (a, b) = dlss::bul();
        let bulunan: Vec<dlss::Dll> = [a, b].into_iter().flatten().collect();
        if bulunan.is_empty() {
            return Err("Bilgisayarda NVIDIA imzalı DLSS dosyası bulunamadı. DLSS 5 destekleyen bir oyun kurulunca (örneğin Steam'de ücretsiz War Thunder) Padok onun dosyalarını kullanabilir.".to_string());
        }
        dlss::kopyala(&u.belgeler, &bulunan)?;
        Ok(dlss::durum(&u.belgeler, &u.ini(dlss::GRAFIK)))
    })
    .await?
}

#[tauri::command]
async fn dlss_yaz(app: AppHandle, ayar: dlss::Ayar) -> Result<dlss::Durum, String> {
    arkada(app, move |u| {
        let (mut d, mut n) = dlss::kopyalar(&u.belgeler);
        let gerek = (ayar.nr > 0 && n.is_none()) || (ayar.olcek == "dlss" && d.is_none());
        if gerek {
            let (a, b) = dlss::bul();
            dlss::kopyala(&u.belgeler, &[a, b].into_iter().flatten().collect::<Vec<_>>())?;
            (d, n) = dlss::kopyalar(&u.belgeler);
        }
        let mut g = u.ini(dlss::GRAFIK);
        let mut fx = u.ini(dlss::EXTRA_FX);
        dlss::uygula(&mut g, &mut fx, &ayar, d.as_ref(), n.as_ref())?;
        u.cfg_yaz(dlss::GRAFIK, &g.metin())?;
        u.cfg_yaz(dlss::EXTRA_FX, &fx.metin())?;
        Ok(dlss::durum(&u.belgeler, &u.ini(dlss::GRAFIK)))
    })
    .await?
}

// ---- Guncelleme ----

#[tauri::command]
fn guncelleme_durum(u: State<Uygulama>) -> GuncellemeDurum {
    u.guncelleme.lock().unwrap().clone()
}

fn guncelleme_bildir(app: &AppHandle, asama: &str, mesaj: &str, yeni: &str) {
    let u = app.state::<Uygulama>();
    let mut g = u.guncelleme.lock().unwrap();
    *g = GuncellemeDurum { asama: asama.into(), mesaj: mesaj.into(), surum: guncelle::SURUM.into(), yeni: yeni.into() };
    let _ = app.emit("guncelleme", g.clone());
}

/// Bir kez denetler; yeni sürüm varsa kurar ve oyun kapalıyken yeniden başlatır.
fn guncelleme_turu(app: &AppHandle) {
    guncelleme_bildir(app, "denetleniyor", "Güncelleme denetleniyor", "");
    let yeni = match guncelle::denetle() {
        Ok(Some(y)) => y,
        Ok(None) => return guncelleme_bildir(app, "guncel", "Padok güncel", ""),
        Err(e) => return guncelleme_bildir(app, "hata", &e, ""),
    };
    let s = yeni.surum.clone();
    if let Err(e) = guncelle::indir_ve_kur(&yeni, &|m| guncelleme_bildir(app, "indiriliyor", m, &s)) {
        return guncelleme_bildir(app, "hata", &e, &s);
    }
    guncelleme_bildir(app, "hazir", &format!("Padok {s} kuruldu; oyun kapanınca yeniden açılacak"), &s);
    // Oyun açıkken ya da açılırken Padok'u kapatma.
    loop {
        let calisiyor = *app.state::<Uygulama>().calisiyor.lock().unwrap();
        if !calisiyor && !islem_var("IMAGENAME eq acs.exe") {
            break;
        }
        std::thread::sleep(Duration::from_secs(5));
    }
    if guncelle::yeniden_baslat().is_ok() {
        app.exit(0);
    }
}

#[tauri::command]
fn guncelle_simdi(app: AppHandle, u: State<Uygulama>) {
    let a = u.guncelleme.lock().unwrap().asama.clone();
    if ["denetleniyor", "indiriliyor", "hazir"].contains(&a.as_str()) {
        return;
    }
    std::thread::spawn(move || guncelleme_turu(&app));
}

/// Açılışta: oyundaki Padok içeriği eski sürümdense yeniler, sonra düzenli olarak güncelleme arar.
fn arka_isler(app: AppHandle) {
    std::thread::spawn(move || {
        let u = app.state::<Uygulama>();
        if !islem_var("IMAGENAME eq acs.exe") {
            let d = kurulum::durum(&u.oyun, &u.belgeler);
            if !d.kurulu.is_empty() && d.paket && d.kurulu != d.yeni {
                bildir(&app, "kurulum", "Padok içeriği yeni sürüme güncelleniyor");
                match kurulum::kur(&u.oyun, &u.belgeler, &|m| bildir(&app, "kurulum", m)) {
                    Ok(_) => bildir(&app, "bitti", ""),
                    Err(e) => bildir(&app, "hata", &format!("İçerik güncellenemedi: {e}")),
                }
            }
            if surus::oku(&surus_dosyalari(&u), &u.oyun).direksiyon == "padok" {
                let _ = kurulum::betik_kur(&u.oyun);
            }
        }
        let kapali = std::env::var_os("PADOK_GUNCELLEME").is_some_and(|v| v == "0") || cfg!(debug_assertions);
        if kapali {
            return guncelleme_bildir(&app, "kapali", "Otomatik güncelleme kapalı", "");
        }
        std::thread::sleep(Duration::from_secs(4));
        loop {
            guncelleme_turu(&app);
            std::thread::sleep(Duration::from_secs(6 * 3600));
        }
    });
}

// ---- Secim ve baslatma ----

#[derive(Serialize)]
struct Baslangic {
    #[serde(flatten)]
    icerik: Icerik,
    secim: Secim,
}

fn secimi_oku(u: &Uygulama) -> Secim {
    let kayit = metin_oku(&u.kendi().join("secim.json")).and_then(|m| serde_json::from_str::<Secim>(&m).ok());
    let mut s = kayit.unwrap_or_else(|| {
        // Ilk acilis: oyunda en son ne suruldu ise onunla basla.
        let r = u.ini("race.ini");
        let al = |k| r.al("RACE", k).unwrap_or_default();
        let mut s = Secim { araba: al("MODEL"), pist: al("TRACK"), duzen: al("CONFIG_TRACK"), ..Default::default() };
        s.kaplamalar.insert(s.araba.clone(), al("SKIN"));
        s
    });
    let icerik = u.icerik.lock().unwrap();
    if !icerik.arabalar.iter().any(|a| a.id == s.araba) {
        s.araba = icerik.arabalar.first().map(|a| a.id.clone()).unwrap_or_default();
    }
    if !icerik.pistler.iter().any(|p| p.id == s.pist && p.duzen == s.duzen) {
        if let Some(p) = icerik.pistler.first() {
            (s.pist, s.duzen) = (p.id.clone(), p.duzen.clone());
        }
    }
    s
}

#[tauri::command]
fn yukle(u: State<Uygulama>) -> Baslangic {
    // secimi_oku de icerigi kilitler: once secim okunur, sonra kopya alinir.
    let secim = secimi_oku(&u);
    let icerik = u.icerik.lock().unwrap().clone();
    Baslangic { icerik, secim }
}

fn secimi_yaz(u: &Uygulama, secim: &Secim) -> Result<(), String> {
    let j = serde_json::to_string_pretty(secim).map_err(|e| e.to_string())?;
    atomik_yaz(&u.kendi().join("secim.json"), &j).map_err(|e| format!("Seçim kaydedilemedi: {e}"))
}

#[tauri::command]
fn secim_kaydet(u: State<Uygulama>, secim: Secim) -> Result<(), String> {
    secimi_yaz(&u, &secim)
}

fn yarisi_yaz(u: &Uygulama, secim: &Secim) -> Result<(), String> {
    let eski = u.ini("race.ini");
    let al = |k: &str, yoksa: &str| eski.al("CAR_0", k).filter(|d| !d.is_empty()).unwrap_or(yoksa.into());
    let surucu = Surucu {
        ad: al("DRIVER_NAME", "Sürücü"),
        ulke: al("NATIONALITY", "Planet Earth"),
        kod: al("NATION_CODE", "PLA"),
    };
    let isimler: Vec<(String, String)> =
        metin_oku(&u.oyun.join(r"launcher\themes\default\modules\randomizer\namesnat.txt"))
            .unwrap_or_default()
            .lines()
            .filter_map(|s| s.split_once(','))
            .map(|(a, k)| (a.trim().to_string(), k.trim().to_string()))
            .filter(|(a, _)| !a.is_empty())
            .collect();
    let tohum = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1;
    let metin = race_ini(secim, &u.icerik.lock().unwrap(), &surucu, &isimler, &mut Zar(tohum))?;
    u.cfg_yaz("race.ini", &metin)
}

#[derive(Serialize, Deserialize, Clone)]
struct Durum {
    /// steam | aciliyor | suruyor | bitti | hata
    asama: String,
    mesaj: String,
}

fn bildir(app: &AppHandle, asama: &str, mesaj: &str) {
    let _ = app.emit("durum", Durum { asama: asama.into(), mesaj: mesaj.into() });
}

fn steami_hazirla(app: &AppHandle) -> Result<(), String> {
    if steam_girisli() {
        return Ok(());
    }
    bildir(app, "steam", "Steam açılıyor");
    if !steam_acik() {
        let exe = steam_klasoru().ok_or("Steam bulunamadı.")?.join("steam.exe");
        Command::new(exe).arg("-silent").spawn().map_err(|e| format!("Steam açılamadı: {e}"))?;
    }
    let son = Instant::now() + Duration::from_secs(90);
    while Instant::now() < son {
        std::thread::sleep(Duration::from_secs(1));
        if steam_girisli() {
            // Oturum bilgisi yazildiktan hemen sonra API daha hazir olmayabiliyor.
            std::thread::sleep(Duration::from_secs(3));
            return Ok(());
        }
    }
    Err("Steam'e giriş yapılmadı. Steam penceresinden giriş yapıp yeniden dene.".into())
}

fn calistir(app: &AppHandle, secim: &Secim) -> Result<(), String> {
    let u = app.state::<Uygulama>();
    if islem_var("IMAGENAME eq acs.exe") {
        return Err("Assetto Corsa zaten açık. Önce onu kapat.".into());
    }
    secimi_yaz(&u, secim)?;
    if secim.mod_ == yaris::Mod::Trafik && kurulum::durum(&u.oyun, &u.belgeler).kurulu.is_empty() {
        return Err("Trafik modu henüz kurulmadı. Trafik ayarlarındaki Kur düğmesine bas.".into());
    }
    steami_hazirla(app)?;
    yarisi_yaz(&u, secim)?;
    bildir(app, "aciliyor", "Oyun açılıyor");
    let bas = Instant::now();
    let mut oyun = Command::new(u.oyun.join("acs.exe"))
        .current_dir(&u.oyun)
        .spawn()
        .map_err(|e| format!("Oyun başlatılamadı: {e}"))?;
    bildir(app, "suruyor", "Oyun açık");
    let sonuc = oyun.wait().map_err(|e| e.to_string())?;
    // Oyun kendini yeniden baslatirsa yeni islemi de bekle.
    while islem_var("IMAGENAME eq acs.exe") {
        std::thread::sleep(Duration::from_secs(2));
    }
    if bas.elapsed() < Duration::from_secs(15) {
        return Err(format!(
            "Oyun açılır açılmaz kapandı ({sonuc}). Ayrıntı: Belgeler\\Assetto Corsa\\logs\\log.txt"
        ));
    }
    Ok(())
}

#[tauri::command]
fn sur(app: AppHandle, u: State<Uygulama>, secim: Secim) -> Result<(), String> {
    let mut c = u.calisiyor.lock().unwrap();
    if *c {
        return Err("Oyun zaten açılıyor.".into());
    }
    *c = true;
    drop(c);
    std::thread::spawn(move || {
        let sonuc = calistir(&app, &secim);
        *app.state::<Uygulama>().calisiyor.lock().unwrap() = false;
        match sonuc {
            Ok(()) => bildir(&app, "bitti", ""),
            Err(e) => bildir(&app, "hata", &e),
        }
        if let Some(p) = app.get_webview_window("main") {
            let _ = p.set_focus();
        }
    });
    Ok(())
}

// ---- Trafik modu kurulumu ----

#[tauri::command]
fn trafik_durum(u: State<Uygulama>) -> kurulum::Durum {
    kurulum::durum(&u.oyun, &u.belgeler)
}

/// Kurar, sonra pist listesini yeniden tarar; yeni icerigi dondurur.
#[tauri::command]
async fn trafik_kur(app: AppHandle) -> Result<Icerik, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let u = app.state::<Uygulama>();
        if islem_var("IMAGENAME eq acs.exe") {
            return Err("Assetto Corsa açıkken kurulum yapılamaz. Önce oyunu kapat.".into());
        }
        let n = kurulum::kur(&u.oyun, &u.belgeler, &|m| bildir(&app, "kurulum", m))?;
        if n == 0 {
            return Err("Trafikte kullanılacak Kunos arabası bulunamadı. Steam'den oyun dosyalarını doğrula.".into());
        }
        let yeni = tara(&u.oyun);
        *u.icerik.lock().unwrap() = yeni.clone();
        Ok(yeni)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn trafik_kaldir(u: State<Uygulama>) -> Result<Icerik, String> {
    if islem_var("IMAGENAME eq acs.exe") {
        return Err("Assetto Corsa açıkken kaldırılamaz. Önce oyunu kapat.".into());
    }
    kurulum::kaldir(&u.oyun, &u.belgeler)?;
    let yeni = tara(&u.oyun);
    *u.icerik.lock().unwrap() = yeni.clone();
    Ok(yeni)
}

/// CSP dagitilmaz; resmi sayfasi varsayilan tarayicida acilir.
#[tauri::command]
fn csp_sayfasi() -> Result<(), String> {
    Command::new("explorer").arg(kurulum::CSP_SAYFASI).spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ---- Oyun klasorundeki resimler: http://ac.localhost/cars/... ----

fn yuzde_coz(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let (mut c, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        if b[i] == b'%' {
            c.push(u8::from_str_radix(s.get(i + 1..i + 3)?, 16).ok()?);
            i += 3;
        } else {
            c.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(c).ok()
}

/// Yalniz content/cars ve content/tracks altindaki resimlere izin verir.
fn resim_yolu(oyun: &Path, istek: &str) -> Option<(PathBuf, &'static str)> {
    let yol = yuzde_coz(istek.trim_start_matches('/'))?;
    if !(yol.starts_with("cars/") || yol.starts_with("tracks/"))
        || yol.contains([':', '\\'])
        || yol.split('/').any(|p| p.is_empty() || p == "." || p == "..")
    {
        return None;
    }
    let tur = match yol.rsplit('.').next()?.to_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        _ => return None,
    };
    Some((oyun.join("content").join(yol), tur))
}

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(pencere: isize, metin: *const u16, baslik: *const u16, tur: u32) -> i32;
}

fn hata_penceresi(mesaj: &str) {
    let genis = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (m, b) = (genis(mesaj), genis("Padok"));
    // 0x10: hata simgesi. Iki metin de cagri boyunca yasiyor ve sifirla bitiyor.
    unsafe { MessageBoxW(0, m.as_ptr(), b.as_ptr(), 0x10) };
}

fn belgeler_klasoru() -> PathBuf {
    if let Some(b) = std::env::var_os("PADOK_BELGELER") {
        return PathBuf::from(b);
    }
    let kisisel = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders")
        .and_then(|k| k.get_value::<String, _>("Personal"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Documents"));
    kisisel.join("Assetto Corsa")
}

fn kaldir_hepsi(oyun: PathBuf) -> Result<(), String> {
    if islem_var("IMAGENAME eq acs.exe") {
        return Err("Assetto Corsa açıkken kaldırılamaz. Önce oyunu kapat.".into());
    }
    let u = Uygulama {
        oyun,
        belgeler: belgeler_klasoru(),
        icerik: Mutex::new(Icerik::default()),
        calisiyor: Mutex::new(false),
        guncelleme: Mutex::new(GuncellemeDurum::default()),
    };
    let mut d = surus_dosyalari(&u);
    if u.cfg(surus::GENEL).exists() || u.cfg(surus::BETIK_AYAR).exists() {
        surus::birak(&mut d, &u.oyun);
        u.cfg_yaz("controls.ini", &d.controls.metin())?;
        u.cfg_yaz(surus::GENEL, &d.genel.metin())?;
    }
    let mut g = u.ini(dlss::GRAFIK);
    dlss::birak(&mut g, &u.belgeler);
    if u.cfg(dlss::GRAFIK).exists() {
        u.cfg_yaz(dlss::GRAFIK, &g.metin())?;
    }
    kurulum::hepsini_kaldir(&u.oyun, &u.belgeler)?;
    // Ilk yedekler kullanicinin asil ayarlaridir: silinmez.
    let k = u.kendi();
    let _ = fs::remove_dir_all(dlss::kopya_klasoru(&u.belgeler));
    let _ = fs::remove_file(k.join("secim.json"));
    let _ = fs::remove_file(u.cfg(surus::BETIK_AYAR));
    Ok(())
}

fn main() {
    let Some(oyun) = oyun_klasoru() else {
        return hata_penceresi("Assetto Corsa bu bilgisayarda bulunamadı. Steam üzerinden kurulu olduğundan emin ol.");
    };
    guncelle::temizle();
    // gelistirme ve kurulum betikleri icin: Padok.exe --trafik-hazirla <mod klasoru>
    let mut arg = std::env::args_os().skip(1);
    let ilk = arg.next();
    if ilk.as_ref().is_some_and(|a| a == "--kaldir") {
        // kaldir.ps1 cagirir: Padok'un oyuna ve ayarlara koyduklarini geri alir.
        std::process::exit(match kaldir_hepsi(oyun) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                1
            }
        });
    }
    if ilk.is_some_and(|a| a == "--trafik-hazirla") {
        let kod = match arg.next() {
            Some(k) => i32::from(trafik::hazirla(&oyun, Path::new(&k), &|_, _| {}).is_err()),
            None => 2,
        };
        std::process::exit(kod);
    }
    let sonuc = tauri::Builder::default()
        .setup(move |app| {
            let belgeler = match std::env::var_os("PADOK_BELGELER") {
                Some(b) => PathBuf::from(b),
                None => app.path().document_dir()?.join("Assetto Corsa"),
            };
            let icerik = tara(&oyun);
            app.manage(Uygulama {
                oyun,
                belgeler,
                icerik: Mutex::new(icerik),
                calisiyor: Mutex::new(false),
                guncelleme: Mutex::new(GuncellemeDurum { surum: guncelle::SURUM.into(), ..Default::default() }),
            });
            arka_isler(app.handle().clone());
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol("ac", |ctx, istek, cevap| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || {
                let veri = app
                    .try_state::<Uygulama>()
                    .and_then(|u| resim_yolu(&u.oyun, istek.uri().path()))
                    .and_then(|(yol, tur)| Some((fs::read(yol).ok()?, tur)));
                let r = match veri {
                    Some((b, tur)) => Response::builder()
                        .header("Content-Type", tur)
                        .header("Cache-Control", "max-age=86400")
                        .body(b),
                    None => Response::builder().status(StatusCode::NOT_FOUND).body(vec![]),
                };
                cevap.respond(r.unwrap());
            });
        })
        .invoke_handler(tauri::generate_handler![
            yukle, secim_kaydet, sur, kontroller, yontem_yaz, tus_yaz, sayi_yaz, trafik_durum, trafik_kur,
            trafik_kaldir, csp_sayfasi, surus_oku, surus_yaz, dlss_durum, dlss_ara, dlss_yaz, guncelleme_durum,
            guncelle_simdi
        ])
        .run(tauri::generate_context!());
    if let Err(e) = sonuc {
        hata_penceresi(&format!("Arayüz açılamadı: {e}"));
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn resim_yolu_disari_cikmaz() {
        let o = Path::new("C:/oyun");
        assert!(resim_yolu(o, "/cars/x/skins/a%20b/preview.jpg").is_some());
        for k in ["/cars/../../x.png", "/cars/%2e%2e/%2e%2e/x.png", "/gui/x.png", "/cars/x/data.acd", "/cars/..%5cx.png"] {
            assert!(resim_yolu(o, k).is_none(), "{k}");
        }
    }

    #[test]
    fn tus_kodlari() {
        assert_eq!(tus_kodu("0x45"), Some(0x45));
        assert_eq!(tus_kodu("-1"), None);
        assert_eq!(tus_kodu(""), None);
    }

    /// Ilk yazmada asil dosya yedeklenir, ikincide yedek ezilmez.
    #[test]
    fn yedek_bir_kez_alinir() {
        let Some(oyun) = oyun_klasoru() else { return };
        let gecici = std::env::temp_dir().join(format!("padok-test-{}", std::process::id()));
        fs::create_dir_all(gecici.join("cfg")).unwrap();
        fs::write(gecici.join("cfg/race.ini"), "[CAR_0]\r\nDRIVER_NAME=Deneme\r\n").unwrap();
        let icerik = tara(&oyun);
        let u = Uygulama {
            oyun,
            belgeler: gecici.clone(),
            icerik: Mutex::new(icerik),
            calisiyor: Mutex::new(false),
            guncelleme: Mutex::new(GuncellemeDurum::default()),
        };
        let s = Secim { mod_: yaris::Mod::Yaris, ..secimi_oku(&u) };
        yarisi_yaz(&u, &s).unwrap();
        yarisi_yaz(&u, &s).unwrap();
        let yedek = fs::read_to_string(gecici.join("padok/ilk-yedek/race.ini")).unwrap();
        assert!(yedek.starts_with("[CAR_0]\r\nDRIVER_NAME=Deneme"));
        assert_eq!(u.ini("race.ini").al("CAR_0", "DRIVER_NAME").as_deref(), Some("Deneme"));
        assert_eq!(u.ini("race.ini").al("RACE", "MODEL").as_deref(), Some(s.araba.as_str()));
        println!("{}", u.ini("race.ini").metin());
        fs::remove_dir_all(&gecici).unwrap();
    }
}
