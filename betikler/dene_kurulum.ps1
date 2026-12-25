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
  $l = Lnk; Say "$tag baslat kisayolu" ($null -ne $l)
  if ($l) { $s = (New-Object -ComObject WScript.Shell).CreateShortcut($l.FullName); Say "$tag kisayol hedefi $($s.TargetPath)" ($s.TargetPath -eq $exe) }
  $r = Get-ItemProperty $reg -ErrorAction SilentlyContinue; Say "$tag kaldirma kaydi $($r.DisplayVersion) $($r.UninstallString)" ($null -ne $r)
  Say "$tag calisiyor" (@(Get-Process tunek -ErrorAction SilentlyContinue | Where-Object Path -eq $exe).Count -eq 1)
  Say "$tag masaustunde simge yok" (-not (Get-ChildItem ([Environment]::GetFolderPath("Desktop")) -Filter "T*nek*.lnk"))
  Say "$tag baslat listesinde" (@(Get-StartApps | Where-Object AppID -eq "Tunek.Ada").Count -eq 1)
}
$had = Test-Path "$dir\data"
$setup = Join-Path (Split-Path $PSScriptRoot) "dist\TunekKurulum.exe"
Say "kurucu cikis kodu" ((Go $setup "--kur") -eq 0); Check "kurulum:"
Say "ustune kurma" ((Go $setup "--kur") -eq 0); Check "ustune:"
Say "kaldirma cikis kodu" ((Go $exe "--kaldir --sessiz") -eq 0); Start-Sleep 5
Say "exe silindi" (-not (Test-Path $exe)); Say "kisayol silindi" ($null -eq (Lnk)); Say "kayit silindi" (-not (Test-Path $reg))
Say "veriler duruyor" (Test-Path "$dir\data\config.toml")
if (-not $had) { Remove-Item "$dir\data" -Recurse -Force }
Say "yeniden kurma" ((Go $setup "--kur") -eq 0); Check "son:"
Say "baslangicta acilma kapali" ($null -eq (Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -ErrorAction SilentlyContinue).Tunek)
"BITTI" | Add-Content $log
