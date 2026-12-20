//! Trafik arabalarini oyuncunun kendi oyun dosyalarindan hazirlar.
//!
//! Her araba icin yalniz uzaktan gorunen model (LOD) ve onun kullandigi dokular, en cok
//! 1024 piksel olarak yeni bir dosyaya yazilir. Boylece 40 arabalik trafik bellege sigar.
//! Uretilen dosyalar bu bilgisayarda kalir, Padok ile dagitilmaz.

use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

const EN_BUYUK: u32 = 1024;

struct Oku<'a> {
    v: &'a [u8],
    p: usize,
}

impl<'a> Oku<'a> {
    fn al(&mut self, n: usize) -> Option<&'a [u8]> {
        let son = self.p.checked_add(n)?;
        let b = self.v.get(self.p..son)?;
        self.p = son;
        Some(b)
    }
    fn tam(&mut self) -> Option<usize> {
        usize::try_from(i32::from_le_bytes(self.al(4)?.try_into().ok()?)).ok()
    }
    fn yazi(&mut self) -> Option<&'a [u8]> {
        let n = self.tam()?;
        self.al(n)
    }
}

struct Doku<'a> {
    ad: &'a [u8],
    veri: &'a [u8],
}

/// Baslik ve dokulari okur; imlec malzemelerin basinda kalir.
fn dokular(v: &[u8]) -> Option<(Vec<Doku<'_>>, Oku<'_>)> {
    let mut o = Oku { v, p: 0 };
    if o.al(6)? != b"sc6969" {
        return None;
    }
    if o.tam()? > 5 {
        o.al(4)?;
    }
    let mut l = vec![];
    for _ in 0..o.tam()? {
        o.al(4)?;
        l.push(Doku { ad: o.yazi()?, veri: o.yazi()? });
    }
    Some((l, o))
}

/// Malzemelerin andigi doku adlari (kucuk harf).
fn kullanilan(v: &[u8], adlar: &mut HashSet<Vec<u8>>) -> Option<()> {
    let surum = u32::from_le_bytes(v.get(6..10)?.try_into().ok()?);
    let (_, mut o) = dokular(v)?;
    for _ in 0..o.tam()? {
        o.yazi()?;
        o.yazi()?;
        o.al(2)?;
        if surum > 4 {
            o.al(4)?;
        }
        for _ in 0..o.tam()? {
            o.yazi()?;
            o.al(40)?;
        }
        for _ in 0..o.tam()? {
            o.yazi()?;
            o.al(4)?;
            adlar.insert(o.yazi()?.to_ascii_lowercase());
        }
    }
    Some(())
}

/// DDS dosyasinin buyuk mip katlarini atar; baska bicimler oldugu gibi kalir.
fn kucult(v: &[u8]) -> Vec<u8> {
    kucult_dds(v).unwrap_or_else(|| v.to_vec())
}

fn kucult_dds(v: &[u8]) -> Option<Vec<u8>> {
    let say = |p: usize| Some(u32::from_le_bytes(v.get(p..p + 4)?.try_into().ok()?));
    if v.get(..4)? != b"DDS " {
        return None;
    }
    let (mut h, mut w, mut mip) = (say(12)?, say(16)?, say(28)?);
    let blok = match v.get(84..88)? {
        b"DXT1" => 8,
        b"DXT3" | b"DXT5" | b"ATI2" => 16,
        [0, 0, 0, 0] => 0, // sikistirilmamis
        _ => return None,
    };
    let bit = say(88)?;
    let boy = |w: u32, h: u32| -> usize {
        let (w, h) = (w.max(1) as usize, h.max(1) as usize);
        if blok > 0 { w.div_ceil(4) * h.div_ceil(4) * blok } else { w * h * bit as usize / 8 }
    };
    let mut p = 128;
    while w.max(h) > EN_BUYUK && mip > 1 {
        p += boy(w, h);
        (w, h, mip) = ((w / 2).max(1), (h / 2).max(1), mip - 1);
    }
    let govde = v.get(p..)?;
    if p == 128 || govde.len() < boy(w, h) {
        return None;
    }
    let mut c = v[..128].to_vec();
    let satir = if blok > 0 { boy(w, h) } else { w as usize * bit as usize / 8 };
    for (yer, d) in [(12, h), (16, w), (20, satir as u32), (28, mip)] {
        c[yer..yer + 4].copy_from_slice(&d.to_le_bytes());
    }
    c.extend_from_slice(govde);
    Some(c)
}

/// Trafikte hasar ve toz gosterilmiyor: o dokularin yerine 4x4 bos doku yeter.
fn hasar_mi(ad: &[u8]) -> bool {
    let a = String::from_utf8_lossy(ad).to_ascii_lowercase();
    ["damage", "damamge", "dust", "scratch"].iter().any(|k| a.contains(k)) && !a.contains("_nm")
}

fn bos_doku() -> Vec<u8> {
    let mut v = vec![0u8; 128 + 4 * 4 * 4];
    v[..4].copy_from_slice(b"DDS ");
    // boyut, bayraklar, h, w, satir, derinlik, mip; bicim: 32 bit BGRA
    for (p, d) in [
        (4, 124u32), (8, 0x100F), (12, 4), (16, 4), (20, 16), (28, 1), (76, 32), (80, 0x41), (88, 32),
        (92, 0xFF_0000), (96, 0xFF00), (100, 0xFF), (104, 0xFF00_0000), (108, 0x1000),
    ] {
        v[p..p + 4].copy_from_slice(&d.to_le_bytes());
    }
    v
}

fn dokulu(lod: &[u8], sec: &[&Doku]) -> Option<Vec<u8>> {
    let (_, o) = dokular(lod)?;
    let bas = if u32::from_le_bytes(lod[6..10].try_into().ok()?) > 5 { 14 } else { 10 };
    let mut c = lod[..bas].to_vec();
    let tam = |c: &mut Vec<u8>, n: usize| c.extend_from_slice(&(n as u32).to_le_bytes());
    tam(&mut c, sec.len());
    for d in sec {
        tam(&mut c, 1);
        tam(&mut c, d.ad.len());
        c.extend_from_slice(d.ad);
        let k = if hasar_mi(d.ad) { bos_doku() } else { kucult(d.veri) };
        tam(&mut c, k.len());
        c.extend_from_slice(&k);
    }
    c.extend_from_slice(&lod[o.p..]);
    Some(c)
}

/// `katalog.lua` satirlari: id ve ana/yakin/uzak model dosyalari.
fn katalog(metin: &str) -> Vec<[&str; 4]> {
    metin
        .lines()
        .filter(|s| s.trim_start().starts_with("{ id = "))
        .filter_map(|s| {
            let q: Vec<&str> = s.split('\'').collect();
            Some([*q.get(1)?, *q.get(3)?, *q.get(5)?, *q.get(7)?])
        })
        .collect()
}

fn bir_araba(kl: &Path, [id, ana, yakin, uzak]: [&str; 4], hedef: &Path) -> io::Result<bool> {
    let yol = kl.join(id);
    let dosya = |a: &str| yol.join(a);
    if [ana, yakin, uzak].iter().any(|a| !dosya(a).is_file()) {
        return Ok(false);
    }
    let cikti = [hedef.join(format!("{id}_b.kn5")), hedef.join(format!("{id}_c.kn5"))];
    let zaman = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
    if cikti.iter().all(|c| c.is_file() && zaman(c) >= zaman(&dosya(ana))) {
        return Ok(true);
    }
    let (a, b, c) = (fs::read(dosya(ana))?, fs::read(dosya(yakin))?, fs::read(dosya(uzak))?);
    let bozuk = || io::Error::new(io::ErrorKind::InvalidData, format!("{id}: model dosyası okunamadı"));
    let mut adlar = HashSet::new();
    kullanilan(&b, &mut adlar).ok_or_else(bozuk)?;
    kullanilan(&c, &mut adlar).ok_or_else(bozuk)?;
    let (hepsi, _) = dokular(&a).ok_or_else(bozuk)?;
    let sec: Vec<&Doku> = hepsi.iter().filter(|d| adlar.contains(&d.ad.to_ascii_lowercase())).collect();
    fs::write(&cikti[0], dokulu(&b, &sec).ok_or_else(bozuk)?)?;
    fs::write(&cikti[1], dokulu(&c, &[]).ok_or_else(bozuk)?)?;
    Ok(true)
}

/// Moddaki katalogda olup oyunda bulunan butun arabalari hazirlar; sayisini verir.
pub fn hazirla(oyun: &Path, mod_klasoru: &Path, ilerleme: &(dyn Fn(usize, usize) + Sync)) -> io::Result<usize> {
    let metin = fs::read_to_string(mod_klasoru.join("katalog.lua"))?;
    let liste = katalog(&metin);
    let hedef: PathBuf = mod_klasoru.join("arabalar");
    fs::create_dir_all(&hedef)?;
    let kl = oyun.join("content").join("cars");
    let mut n = 0;
    for (i, k) in liste.iter().enumerate() {
        ilerleme(i, liste.len());
        n += usize::from(bir_araba(&kl, *k, &hedef)?);
    }
    ilerleme(liste.len(), liste.len());
    Ok(n)
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn dds_kucultme() {
        // 2048x2048 DXT1, tam mip zinciri
        let mut v = vec![0u8; 128];
        v[..4].copy_from_slice(b"DDS ");
        v[84..88].copy_from_slice(b"DXT1");
        for (p, d) in [(12, 2048u32), (16, 2048), (28, 12)] {
            v[p..p + 4].copy_from_slice(&d.to_le_bytes());
        }
        let mut boy = 2048usize;
        let mut top = 0;
        while boy > 0 {
            top += boy.div_ceil(4).pow(2) * 8;
            boy /= 2;
        }
        v.resize(128 + top, 7);
        let k = kucult(&v);
        assert_eq!(k.len(), 128 + top - 512 * 512 * 8);
        assert_eq!(&k[12..16], &1024u32.to_le_bytes());
        assert_eq!(&k[28..32], &11u32.to_le_bytes());
        assert_eq!(kucult(&k), k, "ikinci kez degismez");
        assert_eq!(kucult(b"PNG"), b"PNG");
    }

    #[test]
    fn bozuk_dosya_cokertmez() {
        for v in [&b""[..], b"sc6969", b"sc6969\x05\0\0\0\xff\xff\xff\x7f", b"sc6969\x05\0\0\0\xff\xff\xff\xff"] {
            assert!(dokular(v).is_none());
        }
    }

    #[test]
    fn katalog_satiri() {
        let k = katalog("return {\n  { id = 'a', dosya = { 'x.kn5', 'y.kn5', 'z.kn5' }, boya = { 'q' } },\n}");
        assert_eq!(k, vec![["a", "x.kn5", "y.kn5", "z.kn5"]]);
    }
}
