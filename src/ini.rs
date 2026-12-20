//! Satirlari ve yorumlari koruyan kucuk INI duzenleyici.
//! Oyunun dosyalarinda bizim bilmedigimiz alanlar da var; onlara dokunmuyoruz.

pub struct Ini {
    satirlar: Vec<String>,
}

fn bolum_adi(satir: &str) -> Option<&str> {
    let s = satir.trim();
    let son = s.find(']')?;
    s.starts_with('[').then(|| &s[1..son])
}

fn anahtar(satir: &str) -> Option<&str> {
    let s = satir.trim_start();
    if s.starts_with(';') {
        return None;
    }
    s.split_once('=').map(|(k, _)| k.trim())
}

impl Ini {
    pub fn oku(metin: &str) -> Self {
        let metin = metin.trim_start_matches('\u{feff}');
        Ini { satirlar: metin.lines().map(str::to_string).collect() }
    }

    fn aralik(&self, bolum: &str) -> Option<(usize, usize)> {
        let bas = self.satirlar.iter().position(|s| bolum_adi(s) == Some(bolum))?;
        let son = self.satirlar[bas + 1..]
            .iter()
            .position(|s| bolum_adi(s).is_some())
            .map_or(self.satirlar.len(), |i| bas + 1 + i);
        Some((bas, son))
    }

    /// Degeri ve varsa satir sonundaki yorumu dondurur.
    pub fn al_yorumlu(&self, bolum: &str, ad: &str) -> Option<(String, String)> {
        let (bas, son) = self.aralik(bolum)?;
        let satir = self.satirlar[bas + 1..son].iter().find(|s| anahtar(s) == Some(ad))?;
        let deger = satir.split_once('=')?.1;
        let (d, y) = deger.split_once(';').unwrap_or((deger, ""));
        Some((d.trim().to_string(), y.trim().to_string()))
    }

    pub fn al(&self, bolum: &str, ad: &str) -> Option<String> {
        self.al_yorumlu(bolum, ad).map(|(d, _)| d)
    }

    pub fn yaz(&mut self, bolum: &str, ad: &str, deger: &str) {
        let yeni = format!("{ad}={deger}");
        match self.aralik(bolum) {
            None => {
                if self.satirlar.last().is_some_and(|s| !s.trim().is_empty()) {
                    self.satirlar.push(String::new());
                }
                self.satirlar.push(format!("[{bolum}]"));
                self.satirlar.push(yeni);
            }
            Some((bas, son)) => {
                match (bas + 1..son).find(|&i| anahtar(&self.satirlar[i]) == Some(ad)) {
                    Some(i) => self.satirlar[i] = yeni,
                    None => {
                        let yer = (bas + 1..son)
                            .rev()
                            .find(|&i| !self.satirlar[i].trim().is_empty())
                            .map_or(bas + 1, |i| i + 1);
                        self.satirlar.insert(yer, yeni);
                    }
                }
            }
        }
    }

    pub fn metin(&self) -> String {
        let mut m = self.satirlar.join("\r\n");
        m.push_str("\r\n");
        m
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    const ORNEK: &str = "\r\n[HEADER]\r\nINPUT_METHOD=KEYBOARD\r\n\r\n[GEARUP] \r\nJOY=-1 \r\nKEY=0x45 ; E\r\nXBOXBUTTON=A\r\n\r\n[SON]\r\nKEY=\r\n";

    #[test]
    fn okur() {
        let i = Ini::oku(ORNEK);
        assert_eq!(i.al("GEARUP", "KEY").as_deref(), Some("0x45"));
        assert_eq!(i.al_yorumlu("GEARUP", "KEY").unwrap().1, "E");
        assert_eq!(i.al("SON", "KEY").as_deref(), Some(""));
        assert_eq!(i.al("YOK", "KEY"), None);
    }

    #[test]
    fn yalniz_hedef_satiri_degistirir() {
        let mut i = Ini::oku(ORNEK);
        i.yaz("GEARUP", "KEY", "0x46 ; F");
        assert_eq!(i.metin(), ORNEK.replace("KEY=0x45 ; E", "KEY=0x46 ; F"));
    }

    #[test]
    fn eksik_alani_bolumun_sonuna_ekler() {
        let mut i = Ini::oku(ORNEK);
        i.yaz("HEADER", "X", "1");
        assert!(i.metin().contains("INPUT_METHOD=KEYBOARD\r\nX=1\r\n\r\n[GEARUP]"));
        i.yaz("YENI", "A", "2");
        assert!(i.metin().ends_with("[YENI]\r\nA=2\r\n"));
    }
}
