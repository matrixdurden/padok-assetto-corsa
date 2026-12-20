--[[
  Padok Sürüş: klavyeyle arcade hissi veren sürüş yardımı.

  CSP'nin fare direksiyonu betiği olarak yüklenir; manifestteki MOUSELESS sayesinde fare
  direksiyonu kapalıyken de çalışır ve klavyenin direksiyon, gaz, fren ve vites girdisini
  devralır. Fizik iş parçacığında, saniyede yüzlerce kez çağrılır: kod hafif tutuldu.

  - Direksiyon: tuşa basınca hedef açıya yumuşakça gider. Hedef açı hıza göre küçülür ve ön
    lastikler tutuş sınırını aşınca biraz daha kısılır; böylece yüksek hızda tuşa tam basmak
    arabayı savurmaz, lastiği en iyi tutuşunda tutar.
  - Karşı direksiyon: araba kayarken ön tekerlekler gidiş yönüne kendiliğinden döner.
  - Gaz ve fren: tuşlar yumuşak artıp azalır; arka lastikler patinaj yapınca gaz kısılır.
  - Vites: devri sınırı aşacak vites düşürme bekletilir, vites atarken gaz bir an kesilir.
    Dururken frene basılı tutmak geri vitese, gaza basmak birinci vitese atar.
]]

local ayar = ac.INIConfig.scriptSettings():mapConfig({
  DIREKSIYON = { HIZ = 1, YARDIM = 1, KARSI = 1 },
  PEDAL = { CEKIS = 0.7 },
  VITES = { OTOMATIK = 0, AKILLI = 1, YUKARI = -1, ASAGI = -1, GERI = 1 },
  TEST = { SENARYO = 0 },
})

local tus = ac.INIConfig.controlsConfig():mapConfig({
  KEYBOARD = { GAS = -1, BRAKE = -1, LEFT = -1, RIGHT = -1 },
})

-- Ok tuşları da her zaman çalışır.
local OK = { gaz = 0x26, fren = 0x28, sol = 0x25, sag = 0x27 }

local function basili(kod)
  return kod ~= nil and kod > 0 and kod < 256 and ac.isKeyDown(kod)
end

-- ---- Test senaryosu: tuş basışlarını zamana göre taklit eder ----

local testZaman = 0
local SENARYO = {
  -- { başlangıç, bitiş, tuş }
  { 2.0, 2.1, 'yukari' },
  { 2.5, 5.5, 'gaz' },
  { 4.5, 5.0, 'sag' },
  { 6.3, 7.3, 'sol' },
  { 8.0, 11.0, 'fren' },
  { 8.2, 8.3, 'asagi' }, { 8.5, 8.6, 'asagi' },
  { 11.0, 13.0, 'fren' },
  { 13.4, 14.5, 'fren' },
  { 15.0, 16.5, 'gaz' },
}

local function testBasili(ad)
  -- Gaz bölümünde devir sınıra gelince sürücü gibi vites yükselt.
  if ad == 'yukari' and testZaman > 3 and testZaman < 5.5 and car.rpm > car.rpmLimiter * 0.93 then
    return math.floor(testZaman * 5) % 2 == 0
  end
  for i = 1, #SENARYO do
    local s = SENARYO[i]
    if s[3] == ad and testZaman >= s[1] and testZaman < s[2] then return true end
  end
  return false
end

local function girdi(ad)
  if ayar.TEST.SENARYO == 1 then return testBasili(ad) end
  if ad == 'gaz' then return basili(tus.KEYBOARD.GAS) or basili(OK.gaz) end
  if ad == 'fren' then return basili(tus.KEYBOARD.BRAKE) or basili(OK.fren) end
  if ad == 'sol' then return basili(tus.KEYBOARD.LEFT) or basili(OK.sol) end
  if ad == 'sag' then return basili(tus.KEYBOARD.RIGHT) or basili(OK.sag) end
  if ad == 'yukari' then return basili(ayar.VITES.YUKARI) end
  if ad == 'asagi' then return basili(ayar.VITES.ASAGI) end
  return false
end

-- ---- Durum ----

local direksiyon = 0   -- -1 sol, 1 sağ
local kisma = 1        -- ön lastik kayınca küçülür
local gaz, fren = 0, 0
local gazSiniri = 1    -- çekiş yardımı
local gazKesme = 0     -- vites atarken kalan süre
local vitesBasili = 0  -- gearUp/gearDown kaç saniye daha tutulacak
local vitesYonu = 0
local oncekiYukari, oncekiAsagi = false, false
local bekleyenAsagi = 0 -- devir düşünce yapılacak vites düşürme isteğinin kalan süresi
local frenSuresi = 0
local geride = false    -- geri viteste fren tuşu gaz, gaz tuşu fren olur
local oranlar = {}      -- vites başına devir / tekerlek hızı, sürerken öğrenilir
local uyariZamani = -10
local saat = 0

-- AC eksen yönleri, test sürüşünde ölçüldü: SAG, sağa gidişte yerel hızın x işareti;
-- DONUS, dönüş hızının dingil hızına katkısının işareti. (x ekseni sola bakar.)
local SAG = -1
local DONUS = 1

local function yaklas(deger, hedef, artis, azalis, dt)
  if hedef > deger then return math.min(hedef, deger + artis * dt) end
  return math.max(hedef, deger - azalis * dt)
end

local function vitesIste(yon)
  vitesYonu, vitesBasili = yon, 0.06
  if yon > 0 and ayar.VITES.AKILLI == 1 then gazKesme = 0.09 end
end

-- Düşürülünce devir ne olur; bilinmiyorsa nil.
local function tahminiDevir(hedefVites)
  local simdiki, hedef = oranlar[car.gear], oranlar[hedefVites]
  if not simdiki or not hedef or car.rpm < 500 then return nil end
  return car.rpm * hedef / simdiki
end

local function uyar(metin)
  if saat - uyariZamani > 1.5 then
    uyariZamani = saat
    ac.setMessage('Padok Sürüş', metin)
  end
end

---@param dt number
function script.update(dt, deltaX, deltaY, useMouseButtons, useMouseSteering)
  saat = saat + dt
  if ayar.TEST.SENARYO == 1 and saat > 5 then testZaman = testZaman + dt end
  local s = ac.getJoypadState()
  local v = car.speedKmh / 3.6
  local ileri = car.localVelocity.z
  local yanal = car.localVelocity.x
  local w = car.wheels

  -- Vites oranlarını öğren: debriyaj bırakılmış, tekerlek dönüyor.
  if car.gear > 0 and v > 4 and car.clutch < 0.1 and car.rpm > 1000 then
    local o = car.rpm / v
    local eski = oranlar[car.gear]
    oranlar[car.gear] = eski and eski + (o - eski) * math.min(1, dt * 2) or o
  end

  -- ---- Geri vites: Forza'daki gibi ----
  local gazTusu, frenTusu = girdi('gaz'), girdi('fren')
  local manuel = ayar.VITES.OTOMATIK ~= 1 -- otomatik vites oyunun kendisinde
  if manuel and ayar.VITES.GERI == 1 then
    if car.gear < 0 then
      geride = true
      if gazTusu and v < 1 then vitesIste(1); geride = false end
    else
      geride = false
      if frenTusu and not gazTusu and v < 0.6 and car.gear >= 0 then
        frenSuresi = frenSuresi + dt
        if frenSuresi > 0.45 and vitesBasili <= 0 then
          vitesIste(-1)
          frenSuresi = 0.2
        end
      else
        frenSuresi = 0
      end
    end
  end
  if geride then gazTusu, frenTusu = frenTusu, gazTusu end

  -- ---- Gaz ve fren ----
  gaz = yaklas(gaz, gazTusu and 1 or 0, 4, 9, dt)
  fren = yaklas(fren, frenTusu and 1 or 0, 5, 10, dt)

  local cekis = ayar.PEDAL.CEKIS
  if cekis > 0 and v > 2 and not geride then
    local arka = math.max(w[2].ndSlip, w[3].ndSlip)
    local esik = 1.05 + (1 - cekis) * 0.6
    if arka > esik and gaz > 0.2 then
      gazSiniri = math.max(0.25, gazSiniri - (arka - esik) * 6 * dt * cekis)
    else
      gazSiniri = math.min(1, gazSiniri + 1.5 * dt)
    end
  else
    gazSiniri = 1
  end

  gazKesme = math.max(0, gazKesme - dt)
  s.gas = gazKesme > 0 and 0 or gaz * gazSiniri
  s.brake = fren

  -- ---- Direksiyon ----
  local istek = (girdi('sag') and 1 or 0) - (girdi('sol') and 1 or 0)
  local enCokTeker = math.max(5, s.steerLock / math.max(1, s.steerRatio)) -- ön tekerleğin derece cinsinden en büyük açısı

  -- Tutuş sınırında dönmek için gereken açı: dingil mesafesi ~2,6 m, ~1,1 g yanal ivme, 6° kayma.
  local gerekli = math.deg(2.6 * 11 / math.max(v * v, 1)) + 6
  local sinir = math.clamp(gerekli / enCokTeker, 0.12, 1)
  sinir = math.lerp(1, sinir, ayar.DIREKSIYON.YARDIM)

  local on = math.max(w[0].ndSlip, w[1].ndSlip)
  if istek ~= 0 and on > 1.1 and v > 8 then
    kisma = math.max(0.55, kisma - (on - 1.1) * 2.5 * dt)
  else
    kisma = math.min(1, kisma + 0.8 * dt)
  end

  local hedef = istek * sinir * kisma

  -- Karşı direksiyon: araba kayarken ön tekerlekleri ön dingilin gidiş yönüne çevir; gerçek
  -- arabadaki kaster etkisi gibi. Arka dingil kayma açısı eşiği aşınca devreye girer.
  local arkaKayma, onYon = 0, 0
  if v > 5 and ileri > 2 then
    local wy = car.localAngularVelocity.y * DONUS
    arkaKayma = SAG * math.deg(math.atan2(yanal - wy * 1.3, ileri))
    onYon = SAG * math.deg(math.atan2(yanal + wy * 1.3, ileri))
  end
  local karsi = math.clamp(onYon / enCokTeker, -1, 1)
  local esik = 4
  if math.abs(arkaKayma) > esik and ayar.DIREKSIYON.KARSI > 0 then
    local agirlik = math.min(1, (math.abs(arkaKayma) - esik) / 6) * ayar.DIREKSIYON.KARSI
    if istek == 0 or math.sign(istek) == math.sign(karsi) then
      hedef = math.lerp(hedef, karsi, agirlik)
      if istek ~= 0 then hedef = math.sign(istek) * math.max(math.abs(hedef), math.abs(istek * sinir * kisma)) end
    end
  end

  local h = ayar.DIREKSIYON.HIZ
  -- Düşük hızda hızlı, yüksek hızda sakin; bırakınca daha çabuk ortalanır.
  local hiz = (2.2 + 4 / (1 + v / 15)) * h
  local donus = hiz * 1.6
  if istek ~= 0 and math.sign(istek) ~= math.sign(direksiyon) and direksiyon ~= 0 then hiz = donus end
  if math.abs(hedef) < math.abs(direksiyon) then
    direksiyon = yaklas(direksiyon, hedef, donus, donus, dt)
  else
    direksiyon = yaklas(direksiyon, hedef, hiz, hiz, dt)
  end
  s.steer = math.clamp(direksiyon, -1, 1)

  -- ---- Vites ----
  local yukari, asagi = girdi('yukari'), girdi('asagi')
  if not manuel then yukari, asagi = false, false end
  if yukari and not oncekiYukari and car.gear < car.gearCount then vitesIste(1) end
  if asagi and not oncekiAsagi then
    if car.gear == 1 and v > 4 then
      uyar('Hareket halindeyken boşa alınmaz')
    else
      bekleyenAsagi = 1.5
    end
  end
  oncekiYukari, oncekiAsagi = yukari, asagi

  if bekleyenAsagi > 0 then
    bekleyenAsagi = bekleyenAsagi - dt
    local d = tahminiDevir(car.gear - 1)
    if ayar.VITES.AKILLI == 1 and car.gear > 1 and d and car.rpmLimiter > 0 and d > car.rpmLimiter * 1.02 then
      uyar('Devir düşünce vites düşecek')
    elseif vitesBasili <= 0 then
      vitesIste(-1)
      bekleyenAsagi = 0
    end
  end

  if vitesBasili > 0 then
    vitesBasili = vitesBasili - dt
    if vitesYonu > 0 then s.gearUp = true else s.gearDown = true end
  end

  if ayar.TEST.SENARYO == 1 and math.floor(saat * 10) ~= math.floor((saat - dt) * 10) then
    ac.log(string.format('PADOK t=%.1f in=%d hedef=%.2f dir=%.2f s=%.2f k=%.2f ak=%.1f oy=%.1f lv=%.2f,%.2f wy=%.3f yuk=%.0f sa=%.1f,%.1f,%.1f,%.1f carSteer=%.0f on=%.2f arka=%.2f gaz=%.2f/%.2f fren=%.2f v=%d rpm=%.0f kmh=%.0f',
      testZaman, istek, hedef, direksiyon, sinir, kisma, arkaKayma, onYon, yanal, ileri, car.localAngularVelocity.y, (w[0].load or -1),
      w[0].slipAngle, w[1].slipAngle, w[2].slipAngle, w[3].slipAngle, car.steer, on,
      math.max(w[2].ndSlip, w[3].ndSlip), s.gas, gazSiniri, s.brake, car.gear, car.rpm, car.speedKmh))
  end
end
