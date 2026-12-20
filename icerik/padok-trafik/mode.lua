-- Padok Trafik
-- Serit takip eden (IDM), serit degistiren, sinyal veren, fren yapan, korna calan arac akisi;
-- carpinca gercek fizik govdesine donusur. Sollama ve yakin gecis puani.
local Yol = require('yol')
local Araclar = require('araclar')
local Sesler = require('sesler')
local Puan = require('puan')

local ini = ac.INIConfig.raceConfig()
local function ayar(ad, v) return ini:get('PADOK_TRAFIK', ad, v) end
local AYAR = {
  sayi = math.clamp(ayar('ARAC', 90), 6, 160),
  hiz = math.clamp(ayar('HIZ', 100), 50, 160) / 3.6,
  karsi = ayar('KARSI', 1) == 1,
  agir = math.clamp(ayar('AGIR', 18), 0, 60) / 100,
  makas = math.clamp(ayar('MAKAS', 12), 0, 60) / 100,
  ses = math.clamp(ayar('SES', 100), 0, 200) / 100,
}
Sesler.seviye = AYAR.ses

local sim = ac.getSim()
local ben = ac.getCar(0)
local abs, max, min, sqrt, rnd = math.abs, math.max, math.min, math.sqrt, math.random

local ARKA, ON = 220, 760        -- trafik penceresi (m)
local arabalar = {}
local seritler = {}              -- yon -> sira -> serit
local yukle = { kalan = 0, toplam = 0, hata = nil }
local fizik = physics.allowed()
local gece = 0
local oyuncu = { s = 0, d = 0, v = 0, yon = 1, uz = 0 }

if not Yol.yukle() then
  ac.setStartMessage('Bu pistte trafik için gereken yol çizgisi yok.')
  yukle.hata = 'yol'
else
  for _, q in ipairs(Yol.seritler) do
    seritler[q.yon] = seritler[q.yon] or {}
    table.insert(seritler[q.yon], q)
  end
  ac.setStartMessage('Padok Trafik hazırlanıyor')
end

-- --- araclarin kurulumu ------------------------------------------------------------------------
local kok = ac.findNodes('carsRoot:yes')
local filo = Araclar.filo(AYAR.agir)

local function kutuGovde(t)
  if not fizik then return nil end
  local h = t.yuk - 0.25
  local b = physics.RigidBody({ physics.Collider.Box(vec3(t.gen * 0.94, h, t.boy * 0.98), vec3(0, 0.25 + h / 2, t.orta)) }, t.kutle, vec3(0, t.agir and 0.9 or 0.5, t.orta), true, false)
  b:setDamping(0.02, 0.05, true)
  b:setSemiDynamic(true, true)
  return b
end

local function siradaki(i)
  if i > AYAR.sayi or yukle.hata then return end
  local tur, bas = Araclar.tur(filo), os.preciseClock()
  Araclar.kur(kok, tur, i, function(g, hata)
    if g then
      arabalar[#arabalar + 1] = {
        g = g, tur = tur, govde = kutuGovde(tur), konum = vec3(), ileri = vec3(0, 0, 1), hizVek = vec3(),
        v = 0, s = 0, d = 0, yon = 1, kare = 1e9, durum = 'bos',
      }
    else
      ac.warn('padok: ' .. tostring(tur.id) .. ' acilamadi: ' .. tostring(hata))
    end
    yukle.kalan = yukle.kalan - 1
    ac.log(string.format('padok: %d/%d %s %.0f ms', yukle.toplam - yukle.kalan, yukle.toplam, tur.id, (os.preciseClock() - bas) * 1000))
    setTimeout(function() siradaki(i + 2) end, 0)
  end)
end

if not yukle.hata then
  yukle.toplam, yukle.kalan = AYAR.sayi, AYAR.sayi
  if #filo == 0 then
    yukle.hata = 'filo'
  else
    for k = 1, 2 do siradaki(k) end
  end
  Sesler.hazirla(8, 4)
end

-- --- yerlestirme ---------------------------------------------------------------------------------
local function seritHizi(c, q)
  -- sol serit hizli, sag serit yavas
  local k = q.sayi > 1 and 1.18 - 0.40 * (q.sira - 1) / (q.sayi - 1) or 1
  local v = AYAR.hiz * k * c.huy
  if c.tur.agir then v = min(v, c.tur.kutle < 4000 and 30 or 24.5) end
  return v
end

local function bosMu(s, d, yon, v, uzun)
  for _, o in ipairs(arabalar) do
    if o.durum ~= 'bos' and o.yon == yon and abs(o.d - d) < 2.4 then
      local f = Yol.fark(o.s, s)
      if abs(f) < (o.tur.boy + uzun) / 2 + 9 + abs(v - o.v) * 1.2 then return false end
    end
  end
  return true
end

local function dogur(c, ilk)
  local yon = (AYAR.karsi and seritler[-1] and rnd() < 0.42) and -1 or 1
  if oyuncu.yon < 0 and seritler[-1] and AYAR.karsi then yon = -yon end
  local l = seritler[yon]
  c.huy = 0.90 + rnd() * 0.22
  c.makasci = not c.tur.agir and rnd() < AYAR.makas
  if c.makasci then c.huy = c.huy * 1.16 end
  local q = l[rnd(1, #l)]
  if c.tur.agir then q = l[max(1, #l - (rnd() < 0.7 and 0 or 1))] end
  local v = seritHizi(c, q)
  for _ = 1, 12 do
    local u  -- oyuncunun gidis yonunde uzaklik
    if ilk then
      u = rnd() * (ARKA + ON) - ARKA
    elseif v * yon * oyuncu.yon - oyuncu.v > 0 then
      u = -(ARKA - 25 - rnd() * 60)  -- benden hizli: arkadan yetissin
    else
      u = ON - rnd() * 170
    end
    if abs(u) > (yon == oyuncu.yon and 45 or 25) then
      local s = Yol.sar(oyuncu.s + u * oyuncu.yon)
      if bosMu(s, q.d, yon, v, c.tur.boy) then
        c.s, c.d, c.yon, c.serit, c.v = s, q.d, yon, q, v
        c.gecis, c.sinyal, c.bekle, c.ivme, c.fren = nil, 0, 1 + rnd() * 6, 0, 0
        c.kaza, c.kazaSure, c.korna, c.yolVer = false, 0, 0, nil
        c.yanFark, c.onceki = 99, nil
        c.durum, c.yalpa = 'yolda', rnd() * 6.28
        c.g:goster(true)
        return true
      end
    end
  end
  return false
end

local function birak(c)
  c.durum = 'bos'
  c.g:goster(false)
  if c.govde and c.dunyada then
    c.govde:setSemiDynamic(true, true)
    c.govde:setInWorld(false)
    c.dunyada = false
  end
end

-- --- surucu --------------------------------------------------------------------------------------
---Bir serit cizgisindeki ondeki ve arkadaki en yakin engel.
local function komsu(c, d, pay)
  local on, onV, arka, arkaV = 400, nil, 400, nil
  local yon = c.yon
  for i = 1, #arabalar do
    local o = arabalar[i]
    if o ~= c and o.durum ~= 'bos' and (o.yon == yon or o.kaza) and (abs(o.d - d) < pay or o.gecis and abs(o.gecis.son - d) < 1.2) then
      local f = Yol.fark(o.s, c.s) * yon
      local b = (o.tur.boy + c.tur.boy) / 2
      if f > 0 then
        if f - b < on then on, onV = f - b, o.yon == yon and o.v or 0 end
      elseif -f - b < arka then
        arka, arkaV = -f - b, o.v
      end
    end
  end
  if oyuncu.uz < Yol.yari + 3 and abs(oyuncu.d - d) < pay then
    local f = Yol.fark(oyuncu.s, c.s) * yon
    local b = 2.2 + c.tur.boy / 2
    local v = oyuncu.v * oyuncu.yon * yon
    if f > 0 then
      if f - b < on then on, onV = f - b, v end
    elseif -f - b < arka then
      arka, arkaV = -f - b, v
    end
  end
  return on, onV, arka, arkaV
end

local function idm(v, v0, bosluk, vOn, agir)
  local a, b = agir and 0.9 or 1.9, agir and 2.0 or 2.8
  local serbest = 1 - (v / max(v0, 1)) ^ 4
  if not vOn then return max(-3, a * serbest) end
  local s = 2.4 + max(0, v * (agir and 1.25 or 0.95) + v * (v - vOn) / (2 * sqrt(a * b)))
  return max(-9, a * (serbest - (s / max(bosluk, 0.4)) ^ 2))
end

local function seritDene(c, on, onV, dt)
  c.bekle = c.bekle - dt
  if c.gecis or c.bekle > 0 or c.v < 8 then return end
  c.bekle = c.makasci and 0.5 + rnd() or 1.2 + rnd() * 2.5
  if Yol.egrilik(c.s + c.yon * 30) > 1 / 180 then return end
  local l = seritler[c.yon]
  local simdi = idm(c.v, seritHizi(c, c.serit), on, onV, c.tur.agir)
  local enIyi, kar
  for y = -1, 1, 2 do
    local q = l[c.serit.sira + y]
    if q and not (c.tur.agir and q.sira < #l - 1) then
      local o2, v2, a2, av2 = komsu(c, q.d, 2.2)
      if a2 > 5 + max(0, (av2 or 0) - c.v) * 1.6 and o2 > 5 + max(0, c.v - (v2 or 99)) * 1.4 then
        local k = idm(c.v, seritHizi(c, q), o2, v2, c.tur.agir) - simdi
        -- yol ver istegi: selektor/korna yapan oyuncunun onunden saga cekil
        if c.yolVer and y == 1 then k = k + 3 end
        if k > (kar or (c.makasci and 0.15 or 0.45)) then enIyi, kar = q, k end
      end
    end
  end
  if enIyi then
    c.sinyal = enIyi.sira < c.serit.sira and -1 or 1
    c.gecis = { bas = c.d, son = enIyi.d, t = c.makasci and -0.25 or -0.5 - rnd() * 0.3, sure = (c.makasci and 1.7 or 2.8) + (c.tur.agir and 1.6 or 0), hedef = enIyi }
    c.yolVer = nil
  end
end

local up, tmp, tmp2 = vec3(0, 1, 0), vec3(), vec3()

local function kornaCal(c, sure, guc)
  c.korna = sure
  Sesler.cal(c.tur.agir and 'korna_agir' or 'korna', 1.6, guc, c.konum, c)
end

local function yuruyus(c, dt)
  local on, onV = komsu(c, c.d, 1.9)
  local g = c.gecis
  if g and g.t > 0 then
    local o2, v2 = komsu(c, g.son, 1.6)
    if o2 < on then on, onV = o2, v2 end
  end
  local v0 = seritHizi(c, c.serit)
  local e = Yol.egrilik(c.s + c.yon * 25)
  if e > 1e-4 then v0 = min(v0, sqrt((c.tur.agir and 2.2 or 3.6) / e)) end
  local a = idm(c.v, v0, on, onV, c.tur.agir)
  c.ivme = c.ivme + (a - c.ivme) * min(1, dt * 6)
  c.v = max(0, c.v + c.ivme * dt)
  c.fren = c.ivme < -0.9 and 0.35 or max(0, c.fren - dt)
  c.s = Yol.sar(c.s + c.v * c.yon * dt)

  seritDene(c, on, onV, dt)
  local dHiz = 0
  if g then
    local once = g.t
    g.t = g.t + dt / g.sure
    if g.t > 0 then
      local t = min(1, g.t)
      local yeni = g.bas + (g.son - g.bas) * t * t * t * (t * (t * 6 - 15) + 10)
      dHiz = (yeni - c.d) / max(dt, 1e-3)
      c.d = yeni
      if once <= 0.5 and g.t > 0.5 then c.serit = g.hedef end
      if t >= 1 then
        c.gecis, c.sinyal = nil, 0
        c.bekle = c.makasci and 1 + rnd() * 1.5 or 4 + rnd() * 7
      end
    end
  end

  c.yalpa = c.yalpa + dt * 0.5
  local bay = Yol.nokta(c.s, c.d + math.sin(c.yalpa) * 0.10, c.yon, c.konum, c.ileri)
  -- burnu yanal harekete gore cevir: sag = (-fz, 0, fx), eksen yonune gore
  local k = dHiz / max(c.v, 6) * c.yon
  local ix, iz = c.ileri.x, c.ileri.z
  c.ileri.x, c.ileri.z = ix - iz * k, iz + ix * k
  c.ileri:normalize()
  c.hizVek:set(c.ileri):scale(c.v)
  c.tunel = bay == 1 or bay == 3

  c.korna = max(0, c.korna - dt)
  local f = Yol.fark(c.s, oyuncu.s) * c.yon
  local yan = abs(c.d - oyuncu.d)
  if c.yon == oyuncu.yon then
    if oyuncu.istek and not c.yolVer and f > 0 and f < 45 and yan < 1.8 then c.yolVer, c.bekle = true, 0.2 + rnd() * 0.5 end
    if c.korna == 0 and f < 0 and f > -22 and yan < 1.7 and c.ivme < -4.5 then kornaCal(c, 5 + rnd() * 6, 1) end
  elseif c.korna == 0 and yan < 2.2 and f < 0 and f > -120 and oyuncu.v > 5 then
    kornaCal(c, 6, 1.2)  -- ters yondesin
  end
end

-- --- carpisma ---------------------------------------------------------------------------------------
local KOSE = { { 1, 1 }, { -1, 1 }, { 1, -1 }, { -1, -1 } }
local ASAGI = vec3(0, -1, 0)

local function enkaz(c, dt)
  local b, t = c.govde, c.tur
  c.kazaSure = c.kazaSure + dt
  local M = b:getTransformation()
  c.g.kok:getTransformationRaw():set(M)
  c.konum:set(M.position)
  c.ileri:set(M.look)
  c.hizVek:set(b:getVelocity())
  c.v = b:getSpeedKmh() / 3.6
  -- eksendeki yerini surdur: arkadan gelenler gorsun
  Yol.nokta(c.s, c.d, 1, tmp, tmp2)
  local dx, dz = c.konum.x - tmp.x, c.konum.z - tmp.z
  local l = sqrt(tmp2.x * tmp2.x + tmp2.z * tmp2.z)
  c.s = Yol.sar(c.s + (dx * tmp2.x + dz * tmp2.z) / l)
  c.d = c.d + (dz * tmp2.x - dx * tmp2.z) / l
  if c.kazaSure > 2 and c.v < 0.3 then return end
  local ust = b:localDirToWorld(up)
  local uy = max(0, ust.y)
  local temas = 0
  for i = 1, 4 do
    local k = KOSE[i]
    local yerel = vec3(k[1] * t.gen * 0.42, 1, k[2] * t.boy * 0.33 + t.orta)
    local p = b:localPosToWorld(yerel)
    local u = physics.raycastTrack(p, ASAGI, 3)
    if u > 0 and u < 1.02 then
      temas = temas + 1
      local v = b:pointVelocity(yerel, true, false)
      b:addForce(vec3(0, max(0, t.kutle * (95 * min(0.25, 1.02 - u) - 4.2 * v.y) * uy), 0), false, p, false)
    end
  end
  if temas > 0 then
    -- lastik surtunmesi: yanda sert, ileride frenli
    local v = b:worldDirToLocal(b:getVelocity())
    local g = t.kutle * 9.8 * temas / 4
    local fren = c.kazaSure > 0.4 and 0.6 or 0.15
    b:addForce(vec3(-math.clamp(v.x * 2.2, -0.95, 0.95) * g, 0, -math.clamp(v.z, -1, 1) * fren * g), true, vec3(0, 0.3, t.orta), true)
  end
end

local function fizikle(c, uz)
  local b = c.govde
  if not b then return end
  if uz < 55 or c.kaza then
    if not c.dunyada then
      b:setTransformation(c.g.kok:getTransformationRaw(), false)
      b:setSemiDynamic(true, true)
      b:setInWorld(true)
      c.dunyada = true
    elseif not c.kaza then
      if b:isSemiDynamic() then
        b:setTransformation(c.g.kok:getTransformationRaw(), true)
      else
        c.kaza, c.kazaSure, c.gecis, c.fren = true, 0, nil, 1
        local siddet = abs(oyuncu.v - c.v)
        Sesler.cal('carpma', 1.2, min(1.4, 0.4 + siddet / 18), c.konum, c)
        if uz < 14 then Puan.kaza() end
      end
    end
  elseif c.dunyada and uz > 75 then
    b:setInWorld(false)
    c.dunyada = false
  end
end

-- fizik izni yoksa: kutu cakismasi yalniz komboyu bozar
local function sanalTemas(c)
  local f = abs(Yol.fark(c.s, oyuncu.s)) - (c.tur.boy + 4.3) / 2
  local y = abs(c.d - oyuncu.d) - (c.tur.gen + 1.85) / 2
  if f < -0.3 and y < -0.15 then Puan.kaza() end
end

-- --- far isiklari --------------------------------------------------------------------------------------
local FAR, STOP = 8, 6
local isiklar = {}
for i = 1, FAR + STOP do
  local l = ac.LightSource(ac.LightType.Regular)
  l.spotSharpness, l.rangeGradientOffset = 0.35, 0.05
  l.diffuseConcentration, l.specularMultiplier = 0.75, 0.7
  l.fadeAt, l.fadeSmooth = 260, 60
  l.range, l.spot = i <= FAR and 46 or 7, i <= FAR and 78 or 160
  l.color = rgb(0, 0, 0)
  isiklar[i] = l
end

local function isiklandir(yakinlar)
  for i = 1, FAR + STOP do
    local l = isiklar[i]
    local c = yakinlar[i <= FAR and i or i - FAR]
    if not c or c.kaza or (c.farGuc < 0.05 and (i <= FAR or c.fren <= 0)) then
      l.color:set(0, 0, 0)
    elseif i <= FAR then
      l.position:set(c.konum):addScaled(c.ileri, c.tur.far[3] + 0.15):addScaled(up, c.tur.far[2] + 0.1)
      l.direction:set(c.ileri):addScaled(up, -0.075)
      l.color:set(1.0, 0.93, 0.80):scale(9 * c.farGuc)
    else
      l.position:set(c.konum):addScaled(c.ileri, c.tur.kuyruk - 0.35):addScaled(up, 0.75)
      l.direction:set(c.ileri):scale(-1)
      l.color:set(1, 0.06, 0.03):scale(c.fren > 0 and 5 or 1.1 * c.farGuc)
    end
  end
end

-- --- oyuncu -------------------------------------------------------------------------------------------
local function oyuncuGuncelle(ilk)
  oyuncu.s, oyuncu.d, oyuncu.uz = Yol.bul(ben.position, ilk)
  Yol.nokta(oyuncu.s, 0, 1, tmp, tmp2)
  local v = ben.velocity.x * tmp2.x + ben.velocity.z * tmp2.z
  if abs(v) > 2 then
    oyuncu.yon = v > 0 and 1 or -1
  elseif ilk then
    oyuncu.yon = (ben.look.x * tmp2.x + ben.look.z * tmp2.z) > 0 and 1 or -1
  end
  oyuncu.v = abs(v)
  oyuncu.istek = ben.hornActive or ben.flashingLightsActive
end

local function yolaDon()
  local yon = Yol.ciftYon and oyuncu.yon or 1
  local d = Yol.bizim and (Yol.yari - 1.75) * yon or seritler[1][#seritler[1]].d
  local s = oyuncu.s
  for k = 0, 30 do
    local q = Yol.sar(oyuncu.s + k * 12 * yon)
    if bosMu(q, d, yon, 0, 5) then
      s = q
      break
    end
  end
  Yol.nokta(s, d, yon, tmp, tmp2)
  physics.setCarVelocity(0, vec3())
  physics.setCarPosition(0, vec3(tmp.x, tmp.y + 0.1, tmp.z), vec3(-tmp2.x, 0, -tmp2.z))
  Puan.sifirla()
end

-- --- dongu ---------------------------------------------------------------------------------------------
local basladi, zaman, yakinlar, farAcildi = false, 0, {}, false

-- Pit menusu "Basla" beklerken mod betiginin kare islevleri calismaz; zamanlayici calisir.
local baslatildi = false
setInterval(function()
  if baslatildi or yukle.hata or yukle.kalan > 0 then return end
  if sim.isInMainMenu then
    if ac.tryToStart(true) then ac.log('padok: basladi') end
  else
    baslatildi = true
    return clearInterval
  end
end, 0.25)

function script.prepare(dt)
  return not yukle.hata and yukle.kalan == 0
end

local oncekiS
local function kare(dt)
  oyuncuGuncelle(not basladi)
  -- oyuncu isinlandiysa (yola don, yeniden baslat) trafigi cevresine yeniden dagit
  if basladi and oncekiS and math.abs(Yol.fark(oyuncu.s, oncekiS)) > 150 then
    for _, c in ipairs(arabalar) do if c.durum ~= 'bos' then birak(c) end end
    basladi = false
  end
  oncekiS = oyuncu.s
  zaman = zaman + dt
  gece = math.clamp((ac.getSunAngle() - 84) / 5, 0, 1)
  local yanip = zaman % 0.72 < 0.38
  if gece > 0.3 and not farAcildi then
    farAcildi = true
    if not ben.headlightsActive then ac.setHeadlights(true) end
  end
  if not basladi then
    basladi = true
    for _, c in ipairs(arabalar) do dogur(c, true) end
    if sim.idealLineShown then ac.trySimKeyPressCommand('Ideal Line') end  -- trafikte yol cizgisi yaniltir
  end

  table.clear(yakinlar)
  local dogan = 0
  for i = 1, #arabalar do
    local c = arabalar[i]
    if c.durum == 'bos' and dogan < 2 and dogur(c, false) then dogan = dogan + 1 end
    if c.durum ~= 'bos' then
      local f = Yol.fark(c.s, oyuncu.s) * oyuncu.yon
      if f > ON + 30 or f < -ARKA - 15 or c.kaza and c.kazaSure > 12 and (f < -60 or f > 400) then
        birak(c)
      else
        if c.kaza then
          enkaz(c, dt)
        else
          yuruyus(c, dt)
          c.g.kok:setOrientation(c.ileri, up):setPosition(c.konum)
        end
        local uz = c.konum:distance(sim.cameraPosition)
        c.kare = uz
        c.g:seviye(uz)
        c.farGuc = c.tunel and 1 or gece
        if uz < 800 then
          c.g:isikla(c.farGuc, c.fren > 0, c.kaza and 2 or c.sinyal, yanip)
          c.g:teker(c.kaza and 0 or c.v, dt, uz)
        end
        if fizik then fizikle(c, c.konum:distance(ben.position)) else sanalTemas(c) end
        if not c.kaza then Puan.izle(c, f, oyuncu) end
        if uz < 260 then yakinlar[#yakinlar + 1] = c else c.duyulur = false end
      end
    end
  end
  table.sort(yakinlar, function(a, b) return a.kare < b.kare end)
  Sesler.guncelle(yakinlar, dt)
  isiklandir(yakinlar)
  Puan.guncelle(dt, ben, Sesler)
  if fizik and ac.isKeyPressed(ui.KeyIndex.Y) then yolaDon() end
end

local Deneme = io.exists(__dirname .. '/deneme.lua') and require('deneme') or nil

function script.update(dt)
  if yukle.hata or sim.isPaused then return end
  kare(min(dt, 0.05))
  if Deneme then Deneme(dt, { arabalar = arabalar, oyuncu = oyuncu, yakinlar = yakinlar, puan = Puan, fizik = fizik, filo = #filo }) end
end

function script.drawUI()
  Puan.ciz(yukle, ben, oyuncu, fizik)
end
