# Padok kurulumu. PowerShell'e yapistir:
#   irm https://raw.githubusercontent.com/matrixdurden/padok-assetto-corsa/main/kur.ps1 | iex
#
# Son surumu GitHub'dan indirir, %LOCALAPPDATA%\Programs\Padok altina kurar, Baslat menusune ve
# masaustune kisayol koyar, "Uygulamalar" listesine ekler (oradan kaldirilabilir) ve Padok'u acar.
# Yonetici izni istemez. Yeniden calistirmak Padok'u son surume gunceller.

& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $depo = 'matrixdurden/padok-assetto-corsa'
    $hedef = Join-Path $env:LOCALAPPDATA 'Programs\Padok'

    if ($env:PADOK_PAKET) {
        # Gelistirirken: indirmeden yerel bir paketten kur.
        $surum = [pscustomobject]@{ tag_name = $env:PADOK_SURUM }
        $paket = [pscustomobject]@{ name = (Split-Path $env:PADOK_PAKET -Leaf); browser_download_url = $null }
    } else {
        Write-Host 'Padok: son surum soruluyor...'
        $surum = Invoke-RestMethod "https://api.github.com/repos/$depo/releases/latest" -Headers @{ 'User-Agent' = 'Padok' }
        $paket = $surum.assets | Where-Object { $_.name -like '*-windows.zip' } | Select-Object -First 1
        if (-not $paket) { throw 'Son surumde Windows paketi bulunamadi.' }
    }

    $is = Join-Path $env:TEMP ("padok-kur-" + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory $is | Out-Null
    try {
        $zip = Join-Path $is $paket.name
        Write-Host "Padok $($surum.tag_name) indiriliyor..."
        if ($env:PADOK_PAKET) { Copy-Item $env:PADOK_PAKET $zip }
        else { Invoke-WebRequest $paket.browser_download_url -OutFile $zip -UseBasicParsing -Headers @{ 'User-Agent' = 'Padok' } }
        if ($paket.digest -and $paket.digest -match '^sha256:([0-9a-fA-F]{64})$') {
            if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $Matches[1].ToUpper()) { throw 'Indirilen dosya dogrulanamadi.' }
        }
        Expand-Archive $zip (Join-Path $is 'acik')
        $kok = Get-ChildItem (Join-Path $is 'acik') -Recurse -Filter 'Padok.exe' | Select-Object -First 1
        if (-not $kok) { throw 'Pakette Padok.exe yok.' }

        $acik = Get-Process Padok -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$hedef\*" }
        if ($acik) {
            Write-Host 'Acik olan Padok kapatiliyor...'
            $acik | ForEach-Object { $_.CloseMainWindow() | Out-Null }
            Start-Sleep 2
            $acik | Where-Object { -not $_.HasExited } | Stop-Process -Force
        }
        New-Item -ItemType Directory -Force $hedef | Out-Null
        if (Test-Path (Join-Path $hedef 'icerik')) { Remove-Item (Join-Path $hedef 'icerik') -Recurse -Force }
        Copy-Item (Join-Path $kok.DirectoryName '*') $hedef -Recurse -Force
    } finally {
        Remove-Item $is -Recurse -Force -ErrorAction SilentlyContinue
    }

    $exe = Join-Path $hedef 'Padok.exe'
    $kabuk = New-Object -ComObject WScript.Shell
    foreach ($kl in @([Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Desktop'))) {
        $k = $kabuk.CreateShortcut((Join-Path $kl 'Padok.lnk'))
        $k.TargetPath = $exe
        $k.WorkingDirectory = $hedef
        $k.Description = 'Assetto Corsa baslaticisi'
        $k.Save()
    }

    $anahtar = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Padok'
    New-Item $anahtar -Force | Out-Null
    $kaldir = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$hedef\kaldir.ps1`""
    $degerler = @{
        DisplayName = 'Padok'
        DisplayVersion = $surum.tag_name.TrimStart('v')
        Publisher = 'Padok'
        DisplayIcon = $exe
        InstallLocation = $hedef
        UninstallString = $kaldir
        QuietUninstallString = "$kaldir -Sessiz"
        URLInfoAbout = "https://github.com/$depo"
    }
    foreach ($a in $degerler.Keys) { Set-ItemProperty $anahtar $a $degerler[$a] }
    Set-ItemProperty $anahtar NoModify 1 -Type DWord
    Set-ItemProperty $anahtar NoRepair 1 -Type DWord
    $boy = [int]((Get-ChildItem $hedef -Recurse -File | Measure-Object Length -Sum).Sum / 1KB)
    Set-ItemProperty $anahtar EstimatedSize $boy -Type DWord

    Write-Host "Padok $($surum.tag_name) kuruldu: $hedef" -ForegroundColor Green
    Write-Host 'Kaldirmak icin: Ayarlar > Uygulamalar > Padok > Kaldir'
    Start-Process $exe -WorkingDirectory $hedef
}
