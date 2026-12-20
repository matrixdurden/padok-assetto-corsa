-- Trafik araclarinin modelleri. Binekler oyuncunun kendi Kunos dosyalarindan acilir,
-- agir araclar bu modla gelir.
local Araclar = {}

local KL = ac.getFolder(ac.FolderID.ContentCars)
local BURASI = __dirname

-- Turkiye yollarinda gordugumuz oranlar: beyaz, gri, siyah agirlikli
local RENKLER = {
  { rgbm(0.80, 0.80, 0.79, 1), 26 }, { rgbm(0.42, 0.43, 0.45, 1), 16 }, { rgbm(0.20, 0.21, 0.23, 1), 14 }, { rgbm(0.035, 0.036, 0.04, 1), 15 },
  { rgbm(0.045, 0.085, 0.22, 1), 7 }, { rgbm(0.36, 0.025, 0.025, 1), 7 }, { rgbm(0.55, 0.05, 0.03, 1), 3 }, { rgbm(0.28, 0.21, 0.14, 1), 3 },
  { rgbm(0.07, 0.15, 0.10, 1), 2 }, { rgbm(0.10, 0.26, 0.42, 1), 4 }, { rgbm(0.62, 0.55, 0.42, 1), 2 },
}
local TAKSI = rgbm(0.86, 0.50, 0.02, 1)

local function sec(liste, agirlik)
  local t = 0
  for _, q in ipairs(liste) do t = t + agirlik(q) end
  t = math.random() * t
  for _, q in ipairs(liste) do
    t = t - agirlik(q)
    if t <= 0 then return q end
  end
  return liste[#liste]
end

---Bu kurulumda acilabilen araclarin listesi.
function Araclar.filo(agirOran)
  local liste, top = {}, 0
  for _, c in ipairs(require('katalog')) do
    -- Padok'un hazirladigi hafif kopya varsa o; yoksa oyunun kendi dosyalari
    local h, k = BURASI .. '/arabalar/' .. c.id, KL .. '/' .. c.id .. '/'
    if io.exists(h .. '_b.kn5') and io.exists(h .. '_c.kn5') then
      c.yakin, c.uzak, c.kaynak = h .. '_b.kn5', h .. '_c.kn5', h .. '_b.kn5'
    elseif io.exists(k .. c.dosya[1]) and io.exists(k .. c.dosya[2]) and io.exists(k .. c.dosya[3]) then
      c.yakin, c.uzak, c.ana = k .. c.dosya[2], k .. c.dosya[3], k .. c.dosya[1]
      c.kaynak = c.ana
    end
    if c.yakin then
      c.kutle, c.ses, c.agir = 1400, 'benzin', false
      top = top + c.agirlik
      liste[#liste + 1] = c
    end
  end
  local filo, agirTop = require('filo'), 0
  for _, c in ipairs(filo) do agirTop = agirTop + c.agirlik end
  for _, c in ipairs(filo) do
    c.yakin = BURASI .. '/arabalar/' .. c.id .. '.kn5'
    c.agir, c.bizim, c.orta, c.alt = true, true, 0, 0
    c.far, c.kuyruk = { c.gen * 0.38, 0.85, c.boy / 2 }, -c.boy / 2
    c.on, c.arka, c.stop = { 'ISIK_FAR', 'ISIK_TEPE' }, nil, { 'ISIK_STOP' }
    -- agir arac payi ayardan gelir, ic dagilim kendi agirligindan
    c.agirlik = c.agirlik / math.max(agirTop, 1) * math.max(top, 1) * agirOran / (1 - agirOran)
    liste[#liste + 1] = c
  end
  return liste
end

function Araclar.tur(filo) return sec(filo, function(c) return c.agirlik end) end

local function filtre(adlar) return adlar and #adlar > 0 and '{ ' .. table.concat(adlar, ', ') .. ' }' or nil end

local X = vec3(1, 0, 0)
local KAPALI = rgb(0, 0, 0)

local Govde = {}
Govde.__index = Govde

---@param kok ac.SceneReference
function Araclar.kur(kok, tur, sira, bitti)
  local s = setmetatable({ tur = tur, tek = {}, lod = -1, isikDurum = -1, aci = 0 }, Govde)
  s.kok = kok:createBoundingSphereNode('padok_' .. sira, tur.boy / 2 + 1.5)
  s.kok:setVisible(false)
  local taksi = not tur.agir and tur.boy > 4.2 and math.random() < 0.10
  local renk = taksi and TAKSI or sec(RENKLER, function(r) return r[2] end)[1]

  local function boya(m)
    m:findMeshes('{ material:DAMAGE_GLASS?, material:DAMAGE_Glass?, material:EXT_damage_glass? }'):setVisible(false)
    if tur.boya and #tur.boya > 0 and tur.yuva == 'txDetail' then
      local q = {}
      for _, b in ipairs(tur.boya) do q[#q + 1] = 'material:' .. b end
      local ag = m:findMeshes(filtre(q))
      ag:ensureUniqueMaterials()
      ag:setMaterialTexture('txDetail', renk)
    end
  end

  local function isiklar(m)
    local o = {}
    local l = { on = tur.on, arka = tur.arka, stop = tur.stop, sol = tur.bizim and { 'ISIK_SINYAL_SOL' }, sag = tur.bizim and { 'ISIK_SINYAL_SAG' } }
    for ad, q in pairs(l) do
      local f = filtre(q)
      if f then
        local r = m:findMeshes(f)
        if #r > 0 then
          r:ensureUniqueMaterials()
          o[ad] = r
        end
      end
    end
    return o
  end

  local function tekerler(m)
    local t = {}
    for _, ad in ipairs({ 'WHEEL_LF', 'WHEEL_RF', 'WHEEL_LR', 'WHEEL_RR', 'WHEEL_LR1', 'WHEEL_RR1', 'WHEEL_LR2', 'WHEEL_RR2', 'WHEEL_LR3', 'WHEEL_RR3' }) do
      local q = m:findNodes(ad)
      if #q > 0 then t[#t + 1] = q end
    end
    return t
  end

  if tur.bizim then
    s.kok:loadKN5Async(tur.yakin, function(hata, m)
      if hata or not m then return bitti(nil, hata) end
      local k = math.random(0, tur.kaplama)
      if k > 0 then
        local g = m:findMeshes('material:govde')
        g:ensureUniqueMaterials()
        g:setMaterialTexture('txDiffuse', BURASI .. '/arabalar/' .. tur.id .. '_' .. k .. '.dds')
      end
      s.yakin, s.uzak = m, m
      s.isik = { isiklar(m) }
      s.tek = tekerler(m)
      bitti(s)
    end)
  else
    local function yakinYukle(ad, cb)
      if tur.ana then s.kok:loadKN5LODAsync(ad, tur.ana, cb) else s.kok:loadKN5Async(ad, cb) end
    end
    yakinYukle(tur.yakin, function(hata, m)
      if hata or not m then return bitti(nil, hata) end
      boya(m)
      s.yakin, s.tek = m, tekerler(m)
      s.jant = m:findNodes('{ RIM_LF, RIM_RF, RIM_LR, RIM_RR }')
      s.bulanik = m:findNodes('{ RIM_BLUR_LF, RIM_BLUR_RF, RIM_BLUR_LR, RIM_BLUR_RR }')
      s.bulanik:setVisible(false)
      local i1 = isiklar(m)
      s.kok:loadKN5LODAsync(tur.uzak, tur.kaynak, function(h2, u)
        if u then
          boya(u)
          u:findNodes('{ RIM_BLUR_LF, RIM_BLUR_RF, RIM_BLUR_LR, RIM_BLUR_RR }'):setVisible(false)
          u:setVisible(false)
        end
        s.uzak = u or m
        s.isik = { i1, u and isiklar(u) or nil }
        bitti(s)
      end)
    end)
  end
  return s
end

function Govde:goster(a)
  if self.acik == a then return end
  self.acik = a
  self.kok:setVisible(a)
  if a then self.kok:clearMotion() end
end

function Govde:seviye(uzaklik)
  if self.yakin == self.uzak then return end
  local l = uzaklik < (self.lod == 0 and 62 or 52) and 0 or 1
  if l ~= self.lod then
    self.lod = l
    self.yakin:setVisible(l == 0)
    self.uzak:setVisible(l == 1)
  end
end

local renk = rgb()
---on: 0..1 far, fren: bool, sinyal: -1 sol, 1 sag, 2 ikisi, 0 yok
function Govde:isikla(on, fren, sinyal, yanip)
  local so, sa = yanip and (sinyal == -1 or sinyal == 2), yanip and (sinyal == 1 or sinyal == 2)
  local d = math.floor(on * 4 + 0.5) + (fren and 8 or 0) + (so and 16 or 0) + (sa and 32 or 0)
  if d == self.isikDurum then return end
  self.isikDurum = d
  for i = 1, 2 do
    local o = self.isik[i]
    if o then
      if o.on then o.on:setMaterialProperty('ksEmissive', renk:set(26, 25, 22):scale(on)) end
      if o.arka then o.arka:setMaterialProperty('ksEmissive', renk:set(7, 0.15, 0.1):scale(on)) end
      if o.stop then
        if fren then renk:set(42, 0.8, 0.5) else renk:set(7, 0.15, 0.1):scale(o.arka and 0 or on) end
        o.stop:setMaterialProperty('ksEmissive', renk)
      end
      if o.sol then o.sol:setMaterialProperty('ksEmissive', so and renk:set(38, 14, 0) or KAPALI) end
      if o.sag then o.sag:setMaterialProperty('ksEmissive', sa and renk:set(38, 14, 0) or KAPALI) end
    end
  end
end

function Govde:teker(hiz, dt, uzaklik)
  if uzaklik > 90 then return end
  self.aci = (self.aci + hiz / (self.tur.teker or 0.48) * dt) % (2 * math.pi)
  for i = 1, #self.tek do self.tek[i]:setRotation(X, self.aci) end
  if self.bulanik and #self.bulanik > 0 then
    local b = hiz > 12
    if b ~= self.hizli then
      self.hizli = b
      self.jant:setVisible(not b)
      self.bulanik:setVisible(b)
    end
  end
end

return Araclar
