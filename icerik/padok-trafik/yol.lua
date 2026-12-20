-- Yol ekseni: Padok pistinde data/padok_yol.csv, diger pistlerde AI cizgisi.
-- s: eksen boyunca metre, d: eksenden saga dogru uzaklik. Sag = (-fz, 0, fx).
local Yol = {}

local x, y, z, fx, fz, bayrak = {}, {}, {}, {}, {}, {}
local n, boy, adim = 0, 0, 1
local floor, abs = math.floor, math.abs

Yol.seritler = {}      -- { d, yon, sira, sayi }
Yol.yari = 19
Yol.ciftYon = false
Yol.bizim = false      -- Padok pisti mi

local function tegetler()
  for i = 0, n - 1 do
    local a, b = (i - 1) % n, (i + 1) % n
    local dx, dz = x[b] - x[a], z[b] - z[a]
    local l = math.sqrt(dx * dx + dz * dz)
    fx[i], fz[i] = dx / l, dz / l
  end
end

local function padokPisti()
  local veri = io.load(ac.getFolder(ac.FolderID.CurrentTrackLayout) .. '/data/padok_yol.csv')
  if not veri then return false end
  local bas, govde = veri:match('^# padok 1;([^\n]+)\n(.*)$')
  if not bas then return false end
  local p = {}
  for q in bas:gmatch('[^;]+') do p[#p + 1] = tonumber(q) end
  boy, Yol.yari = p[1], p[#p]
  for a, b, c, f in govde:gmatch('([^;\n]+);([^;]+);([^;]+);(%d+)') do
    x[n], y[n], z[n], bayrak[n] = tonumber(a), tonumber(b), tonumber(c), tonumber(f)
    n = n + 1
  end
  for k = 2, #p - 1 do
    for _, yon in ipairs({ 1, -1 }) do
      Yol.seritler[#Yol.seritler + 1] = { d = p[k] * yon, yon = yon, sira = k - 1, sayi = #p - 2 }
    end
  end
  Yol.ciftYon, Yol.bizim = true, true
  return true
end

local function aiCizgisi()
  if not ac.hasTrackSpline() then return false end
  boy = ac.getSim().trackLengthM
  n = math.max(8, floor(boy / 8))
  -- AI cizgisi yaris cizgisidir: her noktada pistin ortasina kaydirilir
  local sol, sag, gen = {}, {}, {}
  for i = 0, n - 1 do
    local q = ac.trackProgressToWorldCoordinate(i / n)
    x[i], y[i], z[i], bayrak[i] = q.x, q.y, q.z, 0
    local g = ac.getTrackAISplineSides(i / n)
    sol[i], sag[i] = math.min(g.x, 15), math.min(g.y, 15)
    gen[#gen + 1] = sol[i] + sag[i]
  end
  tegetler()
  for i = 0, n - 1 do
    local k = (sag[i] - sol[i]) / 2
    x[i], z[i] = x[i] - fz[i] * k, z[i] + fx[i] * k
  end
  table.sort(gen)
  local genis = gen[math.max(1, floor(#gen * 0.2))] * 0.86  -- dar yerlere gore, kenarlardan pay
  local sayi = math.clamp(floor(genis / 3.3), 1, 4)
  local w = genis / sayi
  for k = 1, sayi do
    Yol.seritler[k] = { d = -genis / 2 + w * (k - 0.5), yon = 1, sira = k, sayi = sayi }
  end
  Yol.yari = genis / 2
  return true
end

function Yol.yukle()
  if not padokPisti() and not aiCizgisi() then return false end
  adim = boy / n
  tegetler()
  Yol.boy = boy
  return true
end

function Yol.sar(s) return s % boy end

-- iki konum arasindaki isaretli uzaklik
function Yol.fark(a, b)
  local d = (a - b) % boy
  return d > boy / 2 and d - boy or d
end

---Konum ve yon vektorlerini doldurur.
function Yol.nokta(s, d, yon, konum, ileri)
  local t = (s % boy) / adim
  local i = floor(t)
  t = t - i
  i = i % n
  local j = (i + 1) % n
  local ax, az = fx[i] + (fx[j] - fx[i]) * t, fz[i] + (fz[j] - fz[i]) * t
  local l = 1 / math.sqrt(ax * ax + az * az)
  ax, az = ax * l, az * l
  -- Hermite: uzun kirislerde viraj ici kaymasin
  local t2, t3 = t * t, t * t * t
  local h1, h2, h3, h4 = 2 * t3 - 3 * t2 + 1, t3 - 2 * t2 + t, -2 * t3 + 3 * t2, t3 - t2
  konum.x = h1 * x[i] + h2 * fx[i] * adim + h3 * x[j] + h4 * fx[j] * adim - az * d
  konum.z = h1 * z[i] + h2 * fz[i] * adim + h3 * z[j] + h4 * fz[j] * adim + ax * d
  konum.y = y[i] + (y[j] - y[i]) * t
  if ileri then
    ileri.x, ileri.y, ileri.z = ax * yon, (y[j] - y[i]) / adim * yon, az * yon
  end
  return bayrak[i]
end

local son = 0
---Dunya konumunu (s, d, uzaklik) olarak verir; son bulunan yerin cevresinde arar.
function Yol.bul(q, ilk)
  local en, k = 1e18, son
  local function dene(i)
    i = i % n
    local dx, dz = q.x - x[i], q.z - z[i]
    local e = dx * dx + dz * dz
    if e < en then en, k = e, i end
  end
  if not ilk then for i = son - 12, son + 12 do dene(i) end end
  if ilk or en > 80 * 80 then for i = 0, n - 1 do dene(i) end end
  son = k
  local dx, dz = q.x - x[k], q.z - z[k]
  return (k * adim + dx * fx[k] + dz * fz[k]) % boy, dx * -fz[k] + dz * fx[k], math.sqrt(en)
end

function Yol.egrilik(s)
  local i = floor((s % boy) / adim) % n
  local j = (i + 3) % n
  return abs(fx[i] * fz[j] - fz[i] * fx[j]) / (3 * adim)
end

return Yol
