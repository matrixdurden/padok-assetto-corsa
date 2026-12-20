# Padok kaldirici. Ayarlar > Uygulamalar > Padok > Kaldir bunu calistirir.
#
# Once Padok.exe --kaldir ile Padok'un oyuna koyduklarini (trafik modu, pist, surus betigi, filtre)
# siler ve ayarlarini geri alir: oyunun kendi direksiyonu ve vites tuslari, Padok'un DLSS kopyalari.
# Sonra kisayollari, Uygulamalar kaydini ve Padok klasorunu siler.
# Belgeler\Assetto Corsa\padok\ilk-yedek (oyun ayarlarinin ilk yedegi) silinmez.
param([switch]$Sessiz)

$ErrorActionPreference = 'Stop'
$hedef = $PSScriptRoot
$exe = Join-Path $hedef 'Padok.exe'

function Bitir($mesaj, $kod) {
    if ($Sessiz) { exit $kod }
    Write-Host $mesaj
    Read-Host 'Kapatmak icin Enter' | Out-Null
    exit $kod
}

if (Get-Process acs -ErrorAction SilentlyContinue) {
    Bitir 'Assetto Corsa acik. Once oyunu kapatip yeniden dene.' 1
}

Get-Process Padok -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$hedef\*" } | ForEach-Object {
    $_.CloseMainWindow() | Out-Null
    Start-Sleep 2
    if (-not $_.HasExited) { Stop-Process $_ -Force }
}

if (Test-Path $exe) {
    $p = Start-Process $exe -ArgumentList '--kaldir' -Wait -PassThru -WindowStyle Hidden
    if ($p.ExitCode -ne 0) {
        Bitir 'Padok oyundaki dosyalarini kaldiramadi (oyun acik olabilir). Hicbir sey silinmedi.' 1
    }
}

foreach ($kl in @([Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Desktop'))) {
    Remove-Item (Join-Path $kl 'Padok.lnk') -Force -ErrorAction SilentlyContinue
}
Remove-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Padok' -Recurse -Force -ErrorAction SilentlyContinue

# Betik bu klasorde; once disari cik, sonra klasoru sil.
Set-Location $env:TEMP
Remove-Item $hedef -Recurse -Force -ErrorAction SilentlyContinue
if (Test-Path $hedef) {
    # Bir dosya kilitliyse bir kez daha dene.
    Start-Sleep 2
    cmd /c "rd /s /q `"$hedef`"" 2>$null
}
Bitir 'Padok kaldirildi.' 0
