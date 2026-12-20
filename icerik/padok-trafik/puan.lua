-- Puan, kombo ve ekran gostergesi.
local Puan = {}

local kayit = ac.storage({ enIyi = 0, enUzunKombo = 0 })
local toplam, zincir, carpan, sure, sayac = 0, 0, 1, 0, 0
local mesajlar = {}
local dinlen, titre, hizGoster, tik = 0, 0, 0, false
local SURE = 6

local TURUNCU, BEYAZ, KIRMIZI, YESIL = rgbm(1, 0.36, 0.16, 1), rgbm(1, 1, 1, 1), rgbm(1, 0.16, 0.12, 1), rgbm(0.45, 1, 0.62, 1)

local function mesaj(yazi, renk, buyuk)
  table.insert(mesajlar, 1, { yazi = yazi, renk = renk, t = 0, buyuk = buyuk })
  while #mesajlar > 4 do table.remove(mesajlar) end
end

local function ekle(p, yazi, artis, renk, buyuk)
  zincir = zincir + p * carpan
  mesaj(string.format('%s  +%d', yazi, p * carpan), renk, buyuk)
  carpan = math.min(20, carpan + artis)
  sure, sayac, titre = SURE, sayac + 1, 1
  tik = tik or buyuk
end

---Bir aracin oyuncuya gore konumunu izler. f: ondeyse arti (m)
function Puan.izle(c, f, o)
  local onceki = c.onceki
  c.onceki = f
  if o.v < 19 or o.uz > 21 then
    c.yanFark = 99
    return
  end
  local yan = math.abs(c.d - o.d) - (c.tur.gen + 1.85) / 2
  if math.abs(f) < c.tur.boy / 2 + 3 then c.yanFark = math.min(c.yanFark, yan) end
  if not onceki or math.abs(onceki - f) > 40 then return end
  local esik = -c.tur.boy / 2 - 1
  if onceki > esik and f <= esik then
    local ters = c.yon ~= o.yon
    if o.v - (ters and -c.v or c.v) > 2.5 and dinlen <= 0 then
      if c.yanFark < 0.45 then ekle(ters and 150 or 90, 'KIL PAYI', 0.5, TURUNCU, true)
      elseif c.yanFark < 1.1 then ekle(ters and 80 or 45, 'YAKIN GEÇİŞ', 0.25, YESIL, true)
      elseif not ters and c.yanFark < 6 then ekle(c.tur.agir and 15 or 10, 'Sollama', 0.1, BEYAZ, false) end
    end
    c.yanFark = 99
  end
end

local function kapat(kaza)
  if zincir > 0 then
    if kaza then
      mesaj(string.format('KAZA  %d puan gitti', zincir), KIRMIZI, true)
    else
      toplam = toplam + zincir
      mesaj(string.format('Kombo kasada  +%d', zincir), BEYAZ, false)
    end
  elseif kaza then
    mesaj('KAZA', KIRMIZI, true)
  end
  if not kaza and sayac > kayit.enUzunKombo then kayit.enUzunKombo = sayac end
  if toplam > kayit.enIyi then kayit.enIyi = math.floor(toplam) end
  zincir, carpan, sure, sayac = 0, 1, 0, 0
end

function Puan.kaza()
  if dinlen > 0 then return end
  dinlen = 3
  kapat(true)
end

function Puan.sifirla()
  kapat(false)
  dinlen = 3
end

function Puan.guncelle(dt, ben, sesler)
  dinlen = math.max(0, dinlen - dt)
  titre = math.max(0, titre - dt * 4)
  hizGoster = hizGoster + (ben.speedKmh - hizGoster) * math.min(1, dt * 14)
  if sure > 0 then
    sure = sure - dt * (ben.speedKmh < 60 and 2.5 or 1)
    if sure <= 0 then kapat(false) end
  end
  for i = #mesajlar, 1, -1 do
    mesajlar[i].t = mesajlar[i].t + dt
    if mesajlar[i].t > 2.4 then table.remove(mesajlar, i) end
  end
  if tik then
    sesler.cal('gecis', 0.5, 0.35)
    tik = false
  end
  -- bariyere sert surtunme de komboyu bitirir
  if ben.collidedWith == 0 and ben.collisionDepth > 0.01 and ben.speedKmh > 40 then Puan.kaza() end
end

function Puan.ozet() return { toplam = toplam, zincir = zincir, carpan = carpan, enIyi = kayit.enIyi } end

local YAZI = ui.DWriteFont('Bahnschrift', '@System'):weight(ui.DWriteFont.Weight.Bold)
local golge = rgbm(0, 0, 0, 0.55)

local function yaz(metin, boy, x, y, renk, hiza)
  local o = ui.measureDWriteText(metin, boy)
  if hiza then x = x - o.x * hiza end
  ui.dwriteDrawText(metin, boy, vec2(x + 1.5, y + 1.5), golge)
  ui.dwriteDrawText(metin, boy, vec2(x, y), renk)
  return o
end

local function binlik(n)
  local s = tostring(math.floor(n)):reverse():gsub('(%d%d%d)', '%1.'):reverse()
  return (s:gsub('^%.', ''))
end

local function cubuk(x, y, g, oran)
  ui.drawRectFilled(vec2(x - g / 2, y), vec2(x + g / 2, y + 3), rgbm(1, 1, 1, 0.22))
  ui.drawRectFilled(vec2(x - g / 2, y), vec2(x - g / 2 + g * oran, y + 3), TURUNCU)
end

function Puan.ciz(yukle, ben, o, fizik)
  local e = ac.getUI().windowSize
  ui.transparentWindow('padok_hud', vec2(0, 0), e, true, false, function()
    ui.pushDWriteFont(YAZI)
    local x = e.x / 2
    if yukle.hata then
      yaz(yukle.hata == 'filo' and 'Trafik için araç bulunamadı.' or 'Bu pistte trafik çizgisi yok.', 26, x, e.y * 0.16, BEYAZ, 0.5)
    elseif yukle.kalan > 0 then
      yaz('Trafik yükleniyor', 26, x, e.y * 0.16, BEYAZ, 0.5)
      cubuk(x, e.y * 0.16 + 42, 260, 1 - yukle.kalan / yukle.toplam)
    else
      local y = 34
      yaz(binlik(toplam + zincir), 46 + 4 * titre, x, y - 2 * titre, BEYAZ, 0.5)
      if zincir > 0 then
        yaz(string.format('×%.1f', carpan), 24, x, y + 54, TURUNCU, 0.5)
        cubuk(x, y + 86, 150, math.max(0, sure / SURE))
      elseif kayit.enIyi > 0 then
        yaz('En iyi ' .. binlik(kayit.enIyi), 17, x, y + 56, rgbm(1, 1, 1, 0.75), 0.5)
      end
      for i, m in ipairs(mesajlar) do
        local s = math.min(1, m.t * 9) * math.min(1, (2.4 - m.t) * 2.5)
        yaz(m.yazi, m.buyuk and 24 or 18, x, y + 104 + (i - 1) * 29, rgbm(m.renk.r, m.renk.g, m.renk.b, s), 0.5)
      end
      local h = yaz(string.format('%d', hizGoster), 72, x, e.y - 122, BEYAZ, 0.5)
      yaz('km/s', 17, x + h.x / 2 + 8, e.y - 70, rgbm(1, 1, 1, 0.8))
      yaz(ben.gear == -1 and 'R' or ben.gear == 0 and 'N' or tostring(ben.gear), 34, x - h.x / 2 - 18, e.y - 88, TURUNCU, 1)
      if fizik and ben.speedKmh < 4 then yaz('Y  ·  yola dön', 18, x, e.y - 168, rgbm(1, 1, 1, 0.85), 0.5) end
    end
    ui.popDWriteFont()
  end)
end

return Puan
