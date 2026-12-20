const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const el = (ad, ozellik = {}, ...icerik) => {
  const e = Object.assign(document.createElement(ad), ozellik);
  e.append(...icerik);
  return e;
};
const sayi = new Intl.NumberFormat("tr-TR");
/** Aramada "citroen" ile "Citroën" eslessin diye. */
const sade = (m) => m.toLocaleLowerCase("tr").normalize("NFD").replace(/[\u0300-\u036f]/g, "").replaceAll("ı", "i");

let veri, s;
const resim = (...parca) => "http://ac.localhost/" + parca.filter(Boolean).map(encodeURIComponent).join("/");
const araba = () => veri.arabalar.find((a) => a.id === s.araba);
const pist = () => veri.pistler.find((p) => p.id === s.pist && p.duzen === s.duzen);
const kaplama = (a) => a.kaplamalar.find((k) => k.id === s.kaplamalar[a.id]) ?? a.kaplamalar[0];
const arabaResmi = (a) => resim("cars", a.id, "skins", kaplama(a)?.id, "preview.jpg");
const pistResmi = (p) => resim("tracks", p.id, "ui", p.duzen, "outline.png");

function hata(mesaj) {
  $("bildirim-yazi").textContent = String(mesaj);
  $("bildirim").hidden = false;
  // Acik bir pencere varsa bildirim onun ustunde gorunmeli.
  (document.querySelector("dialog[open]") ?? document.body).append($("bildirim"));
}
$("bildirim-kapat").onclick = () => ($("bildirim").hidden = true);

let kayit;
function kaydet() {
  clearTimeout(kayit);
  kayit = setTimeout(() => invoke("secim_kaydet", { secim: s }).catch(hata), 300);
}

/** Yan yana secenek dugmeleri. secenekler: [deger, yazi, kapali?][] */
function secenek(kap, secenekler, secili, sec) {
  kap.replaceChildren(...secenekler.map(([deger, yazi, kapali]) => {
    const b = el("button", { type: "button", textContent: yazi, disabled: !!kapali, onclick: () => sec(deger) });
    b.setAttribute("role", "radio");
    b.setAttribute("aria-checked", deger === secili);
    return b;
  }));
}
function doldur(girdi) {
  girdi.style.setProperty("--dolu", `${((girdi.value - girdi.min) / (girdi.max - girdi.min)) * 100}%`);
}

// ---- Ana ekran ----

function arabaCiz() {
  const a = araba(), k = kaplama(a), img = $("araba-resim"), yeni = arabaResmi(a);
  $("araba-marka").textContent = a.marka;
  $("araba-ad").textContent = a.ad.startsWith(a.marka + " ") ? a.ad.slice(a.marka.length + 1) : a.ad;
  if (img.src !== yeni) {
    img.classList.add("degisiyor");
    const on = new Image();
    on.onload = on.onerror = () => {
      if (arabaResmi(araba()) !== yeni) return;
      img.src = yeni;
      img.classList.remove("degisiyor");
    };
    on.src = yeni;
  }
  const kunye = [["Güç", a.guc, " bg"], ["Tork", a.tork, " Nm"], ["Ağırlık", a.agirlik, " kg"], ["Azami hız", a.hiz, " km/sa"]]
    .filter(([, d]) => d).map(([ad, d, birim]) => [ad, sayi.format(d) + birim]);
  if (a.yil) kunye.push(["Yıl", a.yil]);
  $("araba-kunye").replaceChildren(...kunye.map(([ad, d]) =>
    el("div", { className: ad === "Azami hız" ? "hiz" : "" }, el("dt", { textContent: ad }), el("dd", { textContent: d }))));
  $("kaplama-ad").textContent = k?.ad ?? "";
  $("kaplamalar").replaceChildren(...a.kaplamalar.map((x) => {
    const b = el("button", { title: x.ad, onclick: () => { s.kaplamalar[a.id] = x.id; arabaCiz(); kaydet(); } },
      el("img", { src: resim("cars", a.id, "skins", x.id, "livery.png"), alt: "" }));
    b.setAttribute("role", "radio");
    b.setAttribute("aria-label", x.ad);
    b.setAttribute("aria-checked", x.id === k.id);
    return b;
  }));
  $("kaplamalar").querySelector("[aria-checked=true]")?.scrollIntoView({ block: "nearest", inline: "nearest" });
}

function uzunluk(p) {
  if (!p.uzunluk) return "";
  if (p.uzunluk < 1000) return `${p.uzunluk} m`;
  return `${(p.uzunluk / 1000).toLocaleString("tr-TR", { maximumFractionDigits: 1 })} km`;
}
const ULKE = { Italy: "İtalya", Scotland: "İskoçya", "Great Britain": "Birleşik Krallık", "United Kingdom": "Birleşik Krallık", England: "İngiltere", Germany: "Almanya", Belgium: "Belçika", Netherlands: "Hollanda", Japan: "Japonya", USA: "ABD", "U.S.A.": "ABD", Spain: "İspanya", Austria: "Avusturya", Turkey: "Türkiye" };
const pistBilgi = (p) => [ULKE[p.ulke] ?? p.ulke, uzunluk(p)].filter(Boolean).join(", ");

function pistCiz() {
  const p = pist();
  $("pist-harita").src = pistResmi(p);
  $("pist-ad").textContent = p.ad;
  $("pist-bilgi").textContent = pistBilgi(p);
  oturumCiz();
}

const MODLAR = [["antrenman", "Antrenman"], ["yaris", "Yarış"], ["hotlap", "Hotlap"], ["drift", "Drift"], ["trafik", "Trafik"]];
const CEVREYOLU = "padok_cevreyolu";
const MOD_NOT = {
  antrenman: "Pitten çıkarsın, pistte yalnızsın. Süre sınırı yok.",
  hotlap: "Hızlanarak başlarsın, en iyi turun hayalet araba olarak yanında sürer.",
  drift: "Pitten çıkarsın, kaydıkça puan toplarsın.",
  trafik: "Akan trafikte aralardan geç, yakın geçişlerle kombo yap. Gece de sürülebilir.",
  drag: "Aynı arabadan bir rakibe karşı düz çizgide kalkış yarışı.",
};
function oturumCiz() {
  const p = pist();
  const mod = p.drag ? "drag" : p.yarissiz && s.mod === "yaris" ? "antrenman" : s.mod;
  if (p.drag) secenek($("mod"), [["drag", "Drag yarışı"]], "drag", () => {});
  else secenek($("mod"), MODLAR.map(([d, y]) => [d, y, d === "yaris" && p.yarissiz]), mod, (d) => { s.mod = d; oturumCiz(); kaydet(); });
  $("yaris-ayar").hidden = mod !== "yaris";
  $("trafik-ayar").hidden = mod !== "trafik";
  $("mod-not").hidden = mod === "yaris";
  let not = MOD_NOT[mod] ?? "";
  if (p.yarissiz && mod !== "trafik") not += " Bu pistte rakipli yarış yapılamıyor.";
  if (mod === "trafik" && p.id !== CEVREYOLU) not += " Bu pistte trafik tek yönde akar; en güzeli Padok Çevre Yolu.";
  $("mod-not").textContent = not;
  saatAraligi(mod === "trafik");
  if (mod === "trafik") trafikCiz();
  const enCok = Math.max(1, p.pit - 1);
  $("rakip").max = enCok;
  $("rakip").value = Math.min(s.rakip, enCok);
  $("rakip-o").textContent = $("rakip").value;
  doldur($("rakip"));
  secenek($("rakipler"), [["ayni", "Benimkiyle aynı"], ["benzer", "Yakın güçte"]], s.rakipler, (d) => { s.rakipler = d; oturumCiz(); kaydet(); });
}

const saat = (d) => `${String(Math.floor(d / 60)).padStart(2, "0")}:${String(d % 60).padStart(2, "0")}`;

/** Gece yalniz trafikte; oyunun kendi modlari 08:00-18:00 arasinda. */
function saatAraligi(gece) {
  const g = $("dakika"), [en_az, en_cok] = gece ? [0, 1425] : [480, 1080];
  if (+g.min === en_az && +g.max === en_cok) return;
  g.min = en_az;
  g.max = en_cok;
  s.dakika = Math.min(en_cok, Math.max(en_az, s.dakika));
  g.value = s.dakika;
  g.oninput();
}

// ---- Trafik ----

let trafik;
function trafikKaydirici(ad, yaz) {
  const g = $("t-" + ad);
  const goster = () => { $(`t-${ad}-o`).textContent = yaz(+g.value); doldur(g); };
  g.value = s.trafik[ad];
  g.oninput = () => { s.trafik[ad] = +g.value; goster(); kaydet(); };
  goster();
}
function trafikCiz() {
  const d = trafik;
  if (!d) return;
  const kurulu = !!d.kurulu, eski = kurulu && d.kurulu !== d.yeni;
  let yazi = "";
  if (!d.csp) yazi = "Trafik modu Custom Shaders Patch ile çalışır. Resmi sayfasından kurup Padok'u yeniden aç.";
  else if (!d.paket && !kurulu) yazi = "Padok'un yanındaki içerik klasörü bulunamadı. İndirdiğin klasörün tamamını kullan.";
  else if (!kurulu) yazi = "Trafik modu, çevre yolu pisti ve trafik arabaları oyuna eklenecek. Oyunun kendi dosyalarına dokunulmaz.";
  else if (eski && d.paket) yazi = `Yeni sürüm hazır (${d.kurulu} → ${d.yeni}).`;
  $("trafik-kurulum").hidden = !yazi;
  $("trafik-kurulum-yazi").textContent = yazi;
  $("csp-ac").hidden = d.csp;
  $("trafik-kur").hidden = !d.csp || !d.paket || (kurulu && !eski);
  $("trafik-kur").textContent = kurulu ? "Güncelle" : "Kur";
  $("trafik-kaldir").hidden = !kurulu;
  $("cevreyolu").hidden = !veri.pistler.some((p) => p.id === CEVREYOLU) || pist().id === CEVREYOLU;
  for (const [ad, yaz] of [["arac", String], ["hiz", (d) => `${d} km/sa`], ["agir", (d) => `%${d}`], ["makas", (d) => `%${d}`]]) trafikKaydirici(ad, yaz);
  secenek($("t-karsi"), [[true, "Var"], [false, "Yok"]], s.trafik.karsi, (d) => { s.trafik.karsi = d; trafikCiz(); kaydet(); });
}
async function trafikIslem(komut, mesaj) {
  $("perde-yazi").textContent = mesaj;
  $("perde").hidden = false;
  try {
    const icerik = await invoke(komut);
    Object.assign(veri, icerik);
    trafik = await invoke("trafik_durum");
    if (!veri.pistler.some((p) => p.id === s.pist && p.duzen === s.duzen)) ({ id: s.pist, duzen: s.duzen } = veri.pistler[0]);
    pistCiz();
    kaydet();
  } catch (e) {
    hata(e);
  } finally {
    $("perde").hidden = true;
  }
}
function kaydirici(ad, yaz) {
  const g = $(ad);
  const goster = () => { $(ad + "-o").textContent = yaz(+g.value); doldur(g); };
  g.value = s[ad];
  g.oninput = () => { s[ad] = +g.value; goster(); kaydet(); };
  goster();
}

// ---- Araba secimi ----

let sinif = "hepsi";
const SIRA = {
  marka: () => 0,
  guc: (a, b) => (b.guc ?? 0) - (a.guc ?? 0),
  agirlik: (a, b) => (a.agirlik ?? 1e9) - (b.agirlik ?? 1e9),
  yil: (a, b) => (a.yil ?? 1e9) - (b.yil ?? 1e9),
};
function garajCiz() {
  secenek($("sinif"), [["hepsi", "Hepsi"], ["yol", "Yol"], ["yaris", "Yarış"]], sinif, (d) => { sinif = d; garajCiz(); });
  const kelimeler = sade($("araba-ara").value).split(/\s+/).filter(Boolean);
  const liste = veri.arabalar
    .filter((a) => sinif === "hepsi" || a.yarisci === (sinif === "yaris"))
    .filter((a) => { const m = sade(`${a.marka} ${a.ad} ${a.yil ?? ""}`); return kelimeler.every((k) => m.includes(k)); })
    .sort(SIRA[$("sirala").value]);
  $("araba-liste").replaceChildren(...(liste.length ? liste.map((a) => {
    const b = el("button", { onclick: () => { s.araba = a.id; arabaCiz(); kaydet(); $("garaj").close(); } },
      el("img", { src: arabaResmi(a), alt: "" }),
      el("b", { textContent: a.ad }),
      el("span", { textContent: [a.guc && `${sayi.format(a.guc)} bg`, a.agirlik && `${sayi.format(a.agirlik)} kg`, a.yil].filter(Boolean).join(", ") }));
    b.setAttribute("aria-current", a.id === s.araba);
    return b;
  }) : [el("p", { className: "bos", textContent: "Bu aramaya uyan araba yok. Aramayı kısalt ya da sınıfı Hepsi yap." })]));
}

function pistlerCiz() {
  $("pist-liste").replaceChildren(...veri.pistler.map((p) => {
    const b = el("button", { onclick: () => { s.pist = p.id; s.duzen = p.duzen; pistCiz(); kaydet(); $("pistler").close(); } },
      el("img", { src: pistResmi(p), alt: "" }),
      el("b", { textContent: p.ad }), el("span", { textContent: pistBilgi(p) }));
    b.setAttribute("aria-current", p === pist());
    return b;
  }));
}

// ---- Kontroller ----

const TUS_ADI = {
  "KEYBOARD/GAS": "Gaz", "KEYBOARD/BRAKE": "Fren", "KEYBOARD/LEFT": "Sola", "KEYBOARD/RIGHT": "Sağa",
  "GEARUP/KEY": "Vites yükselt", "GEARDN/KEY": "Vites düşür", "HANDBRAKE/KEY": "El freni",
  "ACTION_CHANGE_CAMERA/KEY": "Kamera", "GLANCELEFT/KEY": "Sola bak", "GLANCERIGHT/KEY": "Sağa bak", "GLANCEBACK/KEY": "Arkaya bak",
  "ACTION_HEADLIGHTS/KEY": "Farlar", "ACTION_HEADLIGHTS_FLASH/KEY": "Selektör", "ACTION_HORN/KEY": "Korna",
  "DRS/KEY": "DRS", "KERS/KEY": "KERS", "ABSUP/KEY": "ABS artır", "ABSDN/KEY": "ABS azalt",
  "TCUP/KEY": "Çekiş artır", "TCDN/KEY": "Çekiş azalt",
};
const tusAdi = (t) => TUS_ADI[`${t.bolum}/${t.alan}`];
const KODLAR = {
  8: "Geri sil", 9: "Tab", 13: "Enter", 16: "Shift", 17: "Ctrl", 18: "Alt", 20: "Caps Lock", 32: "Boşluk",
  33: "Page Up", 34: "Page Down", 35: "End", 36: "Home", 37: "Sol ok", 38: "Yukarı ok", 39: "Sağ ok", 40: "Aşağı ok", 45: "Insert",
  106: "Num *", 107: "Num +", 109: "Num -", 110: "Num ,", 111: "Num /",
  160: "Sol Shift", 161: "Sağ Shift", 162: "Sol Ctrl", 163: "Sağ Ctrl", 164: "Sol Alt", 165: "Alt Gr",
};
function kodAdi(kod, etiket) {
  if ((kod >= 48 && kod <= 57) || (kod >= 65 && kod <= 90)) return String.fromCharCode(kod);
  if (kod >= 96 && kod <= 105) return `Num ${kod - 96}`;
  if (kod >= 112 && kod <= 135) return `F${kod - 111}`;
  return KODLAR[kod] ?? (etiket || `Tuş ${kod}`);
}
/** Oyun sol/sag Shift, Ctrl, Alt icin ayri kod kullaniyor; tarayici ayni kodu verip yerini ayrica soyluyor. */
function oyunKodu(e) {
  const yan = { 16: 160, 17: 162, 18: 164 }[e.keyCode];
  return yan ? yan + (e.location === 2 ? 1 : 0) : e.keyCode;
}

let k, dinlenen;
const deger = (b, a) => k.sayilar.find((x) => x.bolum === b && x.alan === a);

function ayarYaz(x, yeni) {
  x.deger = yeni;
  invoke("sayi_yaz", { bolum: x.bolum, alan: x.alan, deger: yeni }).catch(hata);
}
function ayarSurgu(ad, b, a, bicim = (d) => d.toLocaleString("tr-TR", { maximumFractionDigits: 2 })) {
  const x = deger(b, a);
  if (!x) return [];
  const o = el("output", { textContent: bicim(x.deger) });
  // Sira onemli: value, min/max/step'ten sonra atanmali.
  const g = el("input", { type: "range", min: x.en_az, max: x.en_cok, step: (x.en_cok - x.en_az) / 100, value: x.deger });
  g.oninput = () => { o.textContent = bicim(+g.value); doldur(g); };
  g.onchange = () => ayarYaz(x, +g.value);
  doldur(g);
  return [el("label", { className: "ayar" }, el("span", { textContent: ad }), o, g)];
}
function ayarSecim(ad, b, a, secenekler) {
  const x = deger(b, a);
  if (!x) return [];
  const kap = el("div", { className: "secenek ince" });
  kap.setAttribute("role", "radiogroup");
  kap.setAttribute("aria-label", ad);
  secenek(kap, secenekler, x.deger, (d) => { ayarYaz(x, d); kontrolCiz(); });
  return [el("div", { className: "ayar" }, el("span", { textContent: ad }), kap)];
}
const ACIK = [[0, "Kapalı"], [1, "Açık"]];
const UCLU = [[0, "Kapalı"], [1, "Fabrika"], [2, "Açık"]];
const oran = (d) => `%${Math.round(d * 100)}`;
const yuzde = (d) => `%${Math.round(d)}`;

function tuslariCiz() {
  const ayni = new Map();
  for (const t of k.tuslar) if (t.kod) ayni.set(t.kod, [...(ayni.get(t.kod) ?? []), t]);
  const cakisan = [...ayni.values()].filter((l) => l.length > 1);
  $("cakisma").hidden = !cakisan.length;
  $("cakisma").textContent = cakisan
    .map((l) => `${kodAdi(l[0].kod, l[0].etiket)} tuşu birden fazla işe atanmış: ${l.map(tusAdi).join(", ")}.`).join(" ");
  $("tuslar").replaceChildren(...k.tuslar.map((t) => {
    const b = el("button", {
      textContent: dinlenen === t ? "Tuşa bas" : t.kod ? kodAdi(t.kod, t.etiket) : "Atanmamış",
      className: dinlenen === t ? "dinliyor" : !t.kod ? "bos-tus" : ayni.get(t.kod).length > 1 ? "cakisan" : "",
      onclick: () => { dinlenen = dinlenen === t ? null : t; tuslariCiz(); },
    });
    b.setAttribute("aria-label", `${tusAdi(t)}: ${b.textContent}`);
    return el("div", { className: "tus" }, el("span", { textContent: tusAdi(t) }), b);
  }));
}
function tusAta(t, kod, etiket) {
  const eski = { kod: t.kod, etiket: t.etiket };
  Object.assign(t, { kod, etiket });
  dinlenen = null;
  tuslariCiz();
  invoke("tus_yaz", { bolum: t.bolum, alan: t.alan, kod, etiket })
    .catch((e) => { Object.assign(t, eski); tuslariCiz(); hata(e); });
}
window.addEventListener("keydown", (e) => {
  if (!dinlenen) return;
  e.preventDefault();
  e.stopImmediatePropagation();
  if (e.key === "Escape") { dinlenen = null; return tuslariCiz(); }
  if (e.key === "Delete") return tusAta(dinlenen, null, "");
  const kod = oyunKodu(e);
  // 229: klavye dili henuz tusu cozmedi; 91-92: Windows tusu.
  if (!kod || kod === 229 || kod === 91 || kod === 92 || kod > 254) return;
  tusAta(dinlenen, kod, kodAdi(kod, e.key.length === 1 ? e.key.toLocaleUpperCase("tr") : e.key));
}, true);

let sur_;
async function surusYaz(degisen) {
  const eski = sur_;
  sur_ = { ...sur_, ...degisen };
  kontrolCiz();
  try {
    sur_ = await invoke("surus_yaz", { ayar: sur_ });
    k = await invoke("kontroller");
  } catch (e) {
    sur_ = eski;
    hata(e);
  }
  kontrolCiz();
}
function surusSecim(ad, alan, secenekler) {
  if (!sur_) return [];
  const kap = el("div", { className: "secenek ince" });
  kap.setAttribute("role", "radiogroup");
  kap.setAttribute("aria-label", ad);
  secenek(kap, secenekler, sur_[alan], (d) => surusYaz({ [alan]: d }));
  return [el("div", { className: "ayar" }, el("span", { textContent: ad }), kap)];
}
function surusSurgu(ad, alan, en_az, en_cok, bicim) {
  if (!sur_) return [];
  const o = el("output", { textContent: bicim(sur_[alan]) });
  const g = el("input", { type: "range", min: en_az, max: en_cok, step: (en_cok - en_az) / 100, value: sur_[alan] });
  g.oninput = () => { o.textContent = bicim(+g.value); doldur(g); };
  g.onchange = () => surusYaz({ [alan]: +g.value });
  doldur(g);
  return [el("label", { className: "ayar" }, el("span", { textContent: ad }), o, g)];
}

function kontrolCiz() {
  const pad = k.yontem === "X360";
  secenek($("yontem"), [["KEYBOARD", "Klavye"], ["X360", "Gamepad"]], k.yontem, (y) => {
    k.yontem = y;
    kontrolCiz();
    invoke("yontem_yaz", { yontem: y }).catch(hata);
  });
  $("yontem-not").hidden = pad || k.yontem === "KEYBOARD";
  $("yontem-not").textContent = "Oyun şu an direksiyon seti ile ayarlı. Klavye ya da Gamepad seçersen ona geçer; direksiyon kalibrasyonun silinmez.";
  $("hassas-baslik").textContent = pad ? "Gamepad hassasiyeti" : "Direksiyon";
  const fare = sur_?.direksiyon === "fare";
  const padok = sur_?.direksiyon === "padok";
  $("hassas").replaceChildren(...(pad ? [
    ...ayarSurgu("Direksiyon hızı", "X360", "STEER_SPEED"),
    ...ayarSurgu("Ortada yumuşaklık", "X360", "STEER_GAMMA"),
    ...ayarSurgu("Ölü bölge", "X360", "STEER_DEADZONE", oran),
    ...ayarSurgu("Hızlandıkça sakinleşme", "X360", "SPEED_SENSITIVITY", oran),
    ...ayarSurgu("Titreşim", "X360", "RUMBLE_INTENSITY", oran),
  ] : [
    ...surusSecim("Yöntem", "direksiyon", [["padok", "Padok"], ["oyun", "Oyunun"], ["fare", "Fare"]]),
    el("p", { className: "not", textContent: padok
      ? "Forza gibi: hız arttıkça direksiyon lastiğin tutuş sınırında kalır, araba kayınca ön tekerlekler kendiliğinden karşı yöne döner, gaz ve fren yumuşak gelir."
      : fare ? "Direksiyon farenin sağa sola hareketiyle döner." : "Assetto Corsa'nın kendi klavye direksiyonu." }),
    ...(padok ? [
      ...surusSurgu("Tepki hızı", "hiz", 0.5, 2, oran),
      ...surusSurgu("Hıza göre sınırlama", "yardim", 0, 1, oran),
      ...surusSurgu("Karşı direksiyon", "karsi", 0, 1, oran),
      ...surusSurgu("Çekiş yardımı", "cekis", 0, 1, oran),
    ] : fare ? ayarSurgu("Fare hızı", "KEYBOARD", "MOUSE_SPEED") : [
      ...ayarSurgu("Dönüş hızı", "KEYBOARD", "STEERING_SPEED"),
      ...ayarSurgu("Ters yöne geçiş hızı", "KEYBOARD", "STEERING_OPPOSITE_DIRECTION_SPEED"),
      ...ayarSurgu("Ortaya dönüş hızı", "KEYBOARD", "STEER_RESET_SPEED"),
    ]),
  ]));
  $("yardim").replaceChildren(
    ...ayarSecim("ABS", "ASSISTS", "ABS", UCLU),
    ...ayarSecim("Çekiş kontrolü", "ASSISTS", "TRACTION_CONTROL", UCLU),
    ...ayarSurgu("Savrulma önleme", "ASSISTS", "STABILITY_CONTROL", yuzde),
    ...surusSecim("Vites", "vites", [["otomatik", "Otomatik"], ["manuel", "Manuel"]]),
    ...(sur_?.vites === "manuel" && padok ? [
      el("p", { className: "not", textContent: "Vites tuşlarıyla (E yükseltir, Q düşürür) vites atarken gaz bir an kesilir; motoru zorlayacak düşürme, devir inince yapılır." }),
      ...surusSecim("Frene basılı tutunca geri", "geri", [[false, "Kapalı"], [true, "Açık"]]),
    ] : sur_?.vites === "manuel" ? [el("p", { className: "not", textContent: "Akıllı vites için direksiyonu Padok yap." })] : []),
    ...ayarSecim("Otomatik debriyaj", "ASSISTS", "AUTO_CLUTCH", ACIK),
    ...ayarSecim("Otomatik ara gaz", "ASSISTS", "AUTO_BLIP", ACIK),
    ...ayarSecim("Otomatik fren", "ASSISTS", "AUTO_BRAKE", ACIK),
    ...ayarSecim("İdeal çizgi", "ASSISTS", "IDEAL_LINE", ACIK),
    ...ayarSurgu("Hasar", "ASSISTS", "DAMAGE", yuzde),
    ...ayarSecim("Lastik aşınması", "ASSISTS", "TYRE_WEAR", ACIK),
    ...ayarSecim("Yakıt tüketimi", "ASSISTS", "FUEL_RATE", ACIK),
    ...ayarSecim("Lastikler ısınmış başlasın", "ASSISTS", "TYRE_BLANKETS", ACIK),
  );
  tuslariCiz();
}

// ---- Grafik ----

let g_;
const NR = [[0, "Kapalı"], [2, "Tekrarlarda"], [4, "Her zaman"]];
const KALITE = [[1, "DLAA"], [0.6667, "Kalite"], [0.58, "Dengeli"], [0.5, "Performans"]];
const PRESET = [[0, "Otomatik"], [11, "K"], [12, "L"], [13, "M"]];
function grafikCiz() {
  const a = g_.ayar;
  $("kart").textContent = g_.ekran_karti
    ? `Ekran kartı: ${g_.ekran_karti}.` + (g_.rtx50 ? " DLSS 5 destekleniyor." : g_.nvidia ? " DLSS 5 için RTX 50 serisi gerekir; ölçekleme çalışır." : " DLSS için NVIDIA RTX ekran kartı gerekir.")
    : "";
  secenek($("nr"), NR.map(([d, y]) => [d, y, d > 0 && !g_.rtx50]), a.nr, (d) => grafikYaz({ nr: d }));
  secenek($("olcek"), [["kapali", "Kapalı"], ["dlss", "DLSS", !g_.nvidia]], a.olcek, (d) => grafikYaz({ olcek: d }));
  const kalite = KALITE.reduce((en, x) => Math.abs(x[0] - a.kalite) < Math.abs(en[0] - a.kalite) ? x : en)[0];
  secenek($("kalite"), KALITE, kalite, (d) => grafikYaz({ kalite: d }));
  secenek($("preset"), PRESET, a.preset, (d) => grafikYaz({ preset: d }));
  $("kalite-satir").hidden = $("preset-satir").hidden = a.olcek !== "dlss";
  const dosya = [g_.dlss, g_.nr].filter(Boolean);
  $("dlss-dosya").textContent = dosya.length
    ? "Kullanılan NVIDIA dosyaları: " + dosya.map((d) => `${d.ad} ${d.surum}${d.kaynak ? ` (${d.kaynak})` : ""}`).join(", ") + "."
    : "DLSS dosyası henüz bulunmadı. Bir seçeneği açınca Padok bilgisayardaki oyunlarda NVIDIA imzalı DLSS dosyalarını arar.";
}
async function grafikIs(ad, yazi, args) {
  $("perde-yazi").textContent = yazi;
  $("perde").hidden = false;
  $("grafik").append($("perde"));
  try {
    g_ = await invoke(ad, args);
    grafikCiz();
  } catch (e) {
    hata(e);
  } finally {
    $("perde").hidden = true;
    document.body.append($("perde"));
  }
}
function grafikYaz(degisen) {
  const yeni = { ...g_.ayar, ...degisen };
  const arama = (yeni.nr > 0 && !g_.nr) || (yeni.olcek === "dlss" && !g_.dlss);
  grafikIs("dlss_yaz", arama ? "DLSS dosyaları aranıyor" : "Kaydediliyor", { ayar: yeni });
}

// ---- Guncelleme ----

function guncellemeCiz({ asama, mesaj, surum, yeni }) {
  const b = $("guncelleme");
  b.textContent = asama === "indiriliyor" || asama === "hazir" ? mesaj
    : asama === "hata" ? `Padok ${surum} · güncelleme denetlenemedi`
    : asama === "denetleniyor" ? `Padok ${surum} · denetleniyor`
    : asama === "guncel" ? `Padok ${surum} · güncel` : `Padok ${surum}`;
  b.title = asama === "hata" ? `${mesaj}. Yeniden denemek için tıkla.` : "Güncellemeyi şimdi denetle";
  b.dataset.asama = asama;
}

// ---- Baslatma ----

async function sur() {
  $("bildirim").hidden = true;
  $("perde-yazi").textContent = "Hazırlanıyor";
  $("perde").hidden = false;
  try {
    await invoke("sur", { secim: s });
  } catch (e) {
    $("perde").hidden = true;
    hata(e);
  }
}

async function basla() {
  await listen("durum", ({ payload: { asama, mesaj } }) => {
    $("perde").hidden = asama === "bitti" || asama === "hata";
    $("perde-yazi").textContent = mesaj;
    if (asama === "hata") hata(mesaj);
  });
  ({ secim: s, ...veri } = await invoke("yukle"));
  if (!veri.arabalar.length || !veri.pistler.length) {
    return hata("Oyun klasöründe araba ya da pist bulunamadı. Steam'den oyun dosyalarını doğrulayıp yeniden aç.");
  }

  $("hava").replaceChildren(...veri.havalar.map((h) => el("option", { value: h.id, textContent: h.ad })));
  for (const ad of ["hava", "zemin"]) {
    $(ad).value = s[ad];
    $(ad).onchange = () => { s[ad] = $(ad).value; kaydet(); };
  }
  arabaCiz();
  kaydirici("tur", String);
  kaydirici("rakip", String);
  kaydirici("seviye", (d) => `%${d}`);
  kaydirici("dakika", saat);
  kaydirici("sicaklik", (d) => `${d} °C`);
  pistCiz();

  $("araba-ac").onclick = () => {
    garajCiz();
    $("garaj").showModal();
    $("araba-liste").querySelector("[aria-current=true]")?.scrollIntoView({ block: "center" });
    $("araba-ara").select();
  };
  $("araba-ara").oninput = $("sirala").onchange = garajCiz;
  $("pist-ac").onclick = () => {
    pistlerCiz();
    $("pistler").showModal();
    $("pist-liste").querySelector("[aria-current=true]")?.focus();
  };
  $("kontrol-ac").onclick = async () => {
    try { [k, sur_] = await Promise.all([invoke("kontroller"), invoke("surus_oku")]); } catch (e) { return hata(e); }
    kontrolCiz();
    $("kontrol").showModal();
  };
  $("kontrol").onclose = () => (dinlenen = null);
  for (const b of document.querySelectorAll(".kapat")) b.onclick = () => b.closest("dialog").close();
  $("sur").onclick = sur;
  $("trafik-kur").onclick = () => trafikIslem("trafik_kur", "Trafik modu kuruluyor");
  $("trafik-kaldir").onclick = () => trafikIslem("trafik_kaldir", "Trafik modu kaldırılıyor");
  $("csp-ac").onclick = () => invoke("csp_sayfasi").catch(hata);
  $("cevreyolu").onclick = () => {
    const p = veri.pistler.find((p) => p.id === CEVREYOLU);
    ({ id: s.pist, duzen: s.duzen } = p);
    pistCiz();
    kaydet();
  };
  $("grafik-ac").onclick = () => {
    $("grafik").showModal();
    if (g_) grafikCiz();
    grafikIs("dlss_durum", "Ekran kartı okunuyor");
  };
  $("dlss-ara").onclick = () => grafikIs("dlss_ara", "DLSS dosyaları aranıyor");
  $("guncelleme").onclick = () => invoke("guncelle_simdi").catch(hata);
  await listen("guncelleme", ({ payload }) => guncellemeCiz(payload));
  guncellemeCiz(await invoke("guncelleme_durum"));
  trafik = await invoke("trafik_durum");
  oturumCiz();
}
window.addEventListener("contextmenu", (e) => e.preventDefault());
basla().catch(hata);
