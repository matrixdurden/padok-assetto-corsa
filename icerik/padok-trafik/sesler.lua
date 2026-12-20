-- Yakin araclarin 3B sesleri: lastik + motor dongusu, korna, carpma. Dosyalar sentezdir.
local Sesler = {}
local KL = __dirname .. '/ses/'
Sesler.seviye = 1

local function dongu(ad, yakin, uzak)
  local e = ac.AudioEvent.fromFile({ filename = KL .. ad .. '.wav', use3D = true, loop = true, minDistance = yakin, maxDistance = uzak, dopplerEffect = 1 }, true)
  e.cameraInteriorMultiplier = 0.42
  e.volume = 0
  e:start()
  return e
end

local kanallar = {}
local tekler = {}

function Sesler.hazirla(hafif, agir)
  for i = 1, hafif + agir do
    local a = i > hafif
    kanallar[i] = {
      agir = a, guc = 0,
      lastik = dongu(a and 'lastik_agir' or 'lastik', a and 5 or 3.5, 170),
      motor = dongu(a and 'dizel' or 'benzin', a and 5 or 3, a and 200 or 120),
    }
  end
end

local yukari = vec3(0, 1, 0)

---adaylar: uzakliga gore sirali arac listesi
function Sesler.guncelle(adaylar, dt)
  local h, a = 0, 0
  for _, c in ipairs(adaylar) do
    if c.tur.agir then
      a = a + 1
      c.duyulur = a <= 4
    else
      h = h + 1
      c.duyulur = h <= 8
    end
  end
  for _, k in ipairs(kanallar) do
    local c = k.arac
    if c and (not c.duyulur or c.durum == 'bos') then
      c.kanal, k.arac, k.guc = nil, nil, 0
      k.lastik.volume, k.motor.volume = 0, 0
    end
  end
  for _, c in ipairs(adaylar) do
    if c.duyulur and not c.kanal then
      for _, k in ipairs(kanallar) do
        if not k.arac and k.agir == c.tur.agir then
          k.arac, c.kanal = c, k
          break
        end
      end
    end
  end
  for _, k in ipairs(kanallar) do
    local c = k.arac
    if c then
      k.guc = math.min(1, k.guc + dt * 3)
      local v = c.v
      k.lastik:setPosition(c.konum, c.ileri, yukari, c.hizVek)
      k.motor:setPosition(c.konum, c.ileri, yukari, c.hizVek)
      k.lastik.volume = k.guc * Sesler.seviye * math.min(1.25, (v / 28) ^ 1.3) * (k.agir and 1.1 or 0.8)
      k.lastik.pitch = 0.72 + v / 75
      -- vites: devir bir aralikta dolasir
      local vites = (v / 8.5) % 1
      k.motor.pitch = k.agir and 0.72 + v / 60 or 0.68 + 0.30 * vites + v / 80
      k.motor.volume = c.kaza and 0 or k.guc * Sesler.seviye * ((c.ivme or 0) > 0.4 and 0.75 or 0.42) * (k.agir and 1.35 or 0.7)
    end
  end
  for i = #tekler, 1, -1 do
    local t = tekler[i]
    t.omur = t.omur - dt
    if t.arac then t.olay:setPosition(t.arac.konum, t.arac.ileri, yukari, t.arac.hizVek) end
    if t.omur <= 0 then
      t.olay:dispose()
      table.remove(tekler, i)
    end
  end
end

---Tek seferlik ses; `arac` verilirse onunla birlikte hareket eder.
function Sesler.cal(ad, omur, guc, konum, arac)
  if #tekler > 12 then return end
  local e = ac.AudioEvent.fromFile({ filename = KL .. ad .. '.wav', use3D = konum ~= nil, loop = false, minDistance = 9, maxDistance = 260, dopplerEffect = 1 }, konum ~= nil)
  e.volume = guc * Sesler.seviye
  e.cameraInteriorMultiplier = konum and 0.6 or 1
  if konum then e:setPosition(konum, vec3(0, 0, 1), yukari, arac and arac.hizVek or nil) end
  e:start()
  tekler[#tekler + 1] = { olay = e, omur = omur, arac = arac }
end

return Sesler
