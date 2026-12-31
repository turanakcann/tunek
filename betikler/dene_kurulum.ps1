# Kurar, kaldirir, yeniden kurar; sonunda Tunek kurulu ve acik kalir.
# Claude uygulamasinin disinda, normal bir terminalde calistirilmali.
$log = Join-Path (Split-Path $PSScriptRoot) ".tmp\kurulum.txt"; "" | Set-Content $log
$dir = "$env:LOCALAPPDATA\Programs\Tunek"; $exe = "$dir\tunek.exe"
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
$reg = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Tunek"
function Say($n, $ok) { $l = $(if ($ok) { "TAMAM " } else { "HATA  " }) + $n; $l; $l | Add-Content $log }
function Go($file, $a) { $p = Start-Process $file -ArgumentList $a -PassThru; if (-not $p.WaitForExit(30000)) { return -1 }; $p.ExitCode }
function Lnk { Get-ChildItem $menu -Filter "T*nek.lnk" }
function Check($tag) {
  Start-Sleep 3
  Say "$tag exe yerinde" (Test-Path $exe)
  Say "$tag lisans metinleri yerinde" (Test-Path "$dir\UCUNCU-TARAF-LISANSLARI.txt")
  $l = Lnk; Say "$tag baslat kisayolu" ($null -ne $l)
  if ($l) { $s = (New-Object -ComObject WScript.Shell).CreateShortcut($l.FullName); Say "$tag kisayol hedefi $($s.TargetPath)" ($s.TargetPath -eq $exe) }
  $r = Get-ItemProperty $reg -ErrorAction SilentlyContinue; Say "$tag kaldirma kaydi $($r.DisplayVersion) $($r.UninstallString)" ($null -ne $r)
  Say "$tag calisiyor" (@(Get-CimInstance Win32_Process -Filter "Name='tunek.exe'" | Where-Object { $_.ExecutablePath -eq $exe -and $_.CommandLine -notmatch "--gozcu" }).Count -eq 1)
  Say "$tag masaustunde simge yok" (-not (Get-ChildItem ([Environment]::GetFolderPath("Desktop")) -Filter "T*nek*.lnk"))
  Say "$tag baslat listesinde" (@(Get-StartApps | Where-Object AppID -eq "Tunek.Ada").Count -eq 1)
}
$had = Test-Path "$dir\data"
$run = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
function Auto { (Get-ItemProperty $run -ErrorAction SilentlyContinue).Tunek }
$auto = Auto; $mine = "`"$exe`""
$hash = if ($had) { (Get-FileHash "$dir\data\config.toml").Hash }
$setup = Join-Path (Split-Path $PSScriptRoot) "dist\TunekKurulum.exe"
Say "kurucu cikis kodu" ((Go $setup "--kur") -eq 0); Check "kurulum:"
if ($auto) { Say "acilis kaydi kurulu kopyaya dondu" ((Auto) -eq $mine) } else { Say "acilista baslama kendiliginden acilmadi" ($null -eq (Auto)) }
if ($had) { Say "ayarlar korundu" ((Get-FileHash "$dir\data\config.toml").Hash -eq $hash) }
Say "ustune kurma" ((Go $setup "--kur") -eq 0); Check "ustune:"
Say "kaldirma cikis kodu" ((Go $exe "--kaldir --sessiz") -eq 0); Start-Sleep 5
Say "exe silindi" (-not (Test-Path $exe)); Say "kisayol silindi" ($null -eq (Lnk)); Say "kayit silindi" (-not (Test-Path $reg))
Say "lisans metinleri silindi" (-not (Test-Path "$dir\UCUNCU-TARAF-LISANSLARI.txt"))
Say "veriler duruyor" (Test-Path "$dir\data\config.toml")
if (-not $had) { Remove-Item "$dir\data" -Recurse -Force }
Say "yeniden kurma" ((Go $setup "--kur") -eq 0); Check "son:"
Say "kaldirma acilis kaydini sildi" ($null -eq (Auto))
# Kullanici acilista baslatiyorsa oyle kalsin.
if ($auto) { Set-ItemProperty $run Tunek $mine }
"BITTI" | Add-Content $log
