# Guncelleme bildirimini imzalar (ECDSA P-256). Ozel anahtar depoya girmez,
# ekrana yazilmaz.
#   imzala.ps1 -Uret                 : yeni anahtar uretir, acik yarisini yazar
#   imzala.ps1 -Surum 1.8.0 -Dosya dist\TunekKurulum.exe -Cikis dist\guncelleme.txt
param(
  [switch]$Uret, [string]$Surum, [string]$Dosya, [string]$Cikis, [string]$Yenilikler,
  [string]$Anahtar = "$env:USERPROFILE\.tunek\guncelleme-anahtari.txt", [string]$Acik
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
if (-not $Acik) { $Acik = Join-Path $root "res\guncelleme-acik.txt" }
if (-not $Yenilikler) { $Yenilikler = Join-Path $root "yenilikler.txt" }
$ascii = [Text.Encoding]::ASCII
function Hex($b) { -join ($b | ForEach-Object { $_.ToString("x2") }) }

if ($Uret) {
  # Var olanin ustune yazilirsa eski surumler bir daha guncellenemez.
  if (Test-Path $Anahtar) { throw "Anahtar zaten var: $Anahtar" }
  $dir = Split-Path $Anahtar; New-Item -ItemType Directory -Force $dir | Out-Null
  $p = New-Object Security.Cryptography.CngKeyCreationParameters
  $p.ExportPolicy = [Security.Cryptography.CngExportPolicies]::AllowPlaintextExport
  $k = [Security.Cryptography.CngKey]::Create([Security.Cryptography.CngAlgorithm]::ECDsaP256, [NullString]::Value, $p)
  $blob = $k.Export([Security.Cryptography.CngKeyBlobFormat]::EccPrivateBlob)
  [IO.File]::WriteAllText($Anahtar, "", $ascii)
  & icacls $Anahtar /inheritance:r /grant:r "$([Security.Principal.WindowsIdentity]::GetCurrent().Name):F" | Out-Null
  if ($LASTEXITCODE) { throw "Anahtar dosyasinin izinleri ayarlanamadi" }
  [IO.File]::WriteAllText($Anahtar, [Convert]::ToBase64String($blob), $ascii)
  [IO.File]::WriteAllText($Acik, (Hex $blob[8..71]) + "`n", $ascii)
  "Ozel anahtar: $Anahtar"; "Acik anahtar: $Acik"
  exit 0
}

$blob = [Convert]::FromBase64String([IO.File]::ReadAllText($Anahtar).Trim())
# Kurulu surumlerin tanidigi anahtar bu mu?
if ((Hex $blob[8..71]) -ne [IO.File]::ReadAllText($Acik).Trim()) { throw "Ozel anahtar $Acik ile eslesmiyor" }
$notes = @([IO.File]::ReadAllLines($Yenilikler, [Text.Encoding]::UTF8) | Where-Object { $_ -match '^(tr|en)=' })
if (-not ($notes -match '^tr=') -or -not ($notes -match '^en=')) { throw "$Yenilikler icinde tr= ve en= satirlari olmali" }
$hash = (Get-FileHash $Dosya -Algorithm SHA256).Hash.ToLower()
$text = (@("tunek-guncelleme=1", "surum=$Surum", "boyut=$((Get-Item $Dosya).Length)", "sha256=$hash") + $notes -join "`n") + "`n"
$utf8 = New-Object Text.UTF8Encoding $false
$k = [Security.Cryptography.CngKey]::Import($blob, [Security.Cryptography.CngKeyBlobFormat]::EccPrivateBlob)
$e = New-Object Security.Cryptography.ECDsaCng $k
$e.HashAlgorithm = [Security.Cryptography.CngAlgorithm]::Sha256
$sig = $e.SignData($utf8.GetBytes($text))
[IO.File]::WriteAllText($Cikis, $text + "imza=" + (Hex $sig) + "`n", $utf8)
"Imzalandi: $Cikis ($Surum)"
