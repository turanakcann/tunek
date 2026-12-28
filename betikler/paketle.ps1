# Kurucuyu ve taşınabilir zip'i dist klasörüne üretir.
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot; Set-Location $root
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:Path += ";$env:USERPROFILE\.cargo\bin" }
# Lisans metinleri bu Rust sürümünün kitaplığını anlatmalı.
$rust = rustc --version
if (-not (Select-String -Path UCUNCU-TARAF-LISANSLARI.txt -Pattern $rust -SimpleMatch -Quiet)) { throw "Lisans metinleri eski ($rust). Calistir: python betikler\lisanslar.py" }
# Derleyen kişinin klasör yolları exe'ye yazılmasın.
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$env:CARGO_ENCODED_RUSTFLAGS = "-C", "target-feature=+crt-static", "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$root=tunek", "-C", "link-arg=/PDBALTPATH:tunek.pdb" -join [char]0x1f
cargo build --release --target-dir target\paket; if ($LASTEXITCODE) { exit 1 }
$v = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\paket\release\tunek.exe dist\TunekKurulum.exe -Force
$t = "dist\Tunek-$v"
if (Test-Path $t) { Remove-Item $t -Recurse -Force }
New-Item -ItemType Directory $t | Out-Null
Copy-Item target\paket\release\tunek.exe, README.md, docs\gizlilik.md, LICENSE, UCUNCU-TARAF-LISANSLARI.txt $t
Copy-Item ornekler $t -Recurse
Compress-Archive "$t\*" "dist\Tunek-$v-tasinabilir.zip" -Force
Remove-Item $t -Recurse -Force
# Kurulu kopyalar bu bildirimi okur; anahtar yalnızca yayınlayanda durur.
Remove-Item dist\guncelleme.txt -ErrorAction SilentlyContinue
if (Test-Path "$env:USERPROFILE\.tunek\guncelleme-anahtari.txt") {
  & "$PSScriptRoot\imzala.ps1" -Surum $v -Dosya dist\TunekKurulum.exe -Cikis dist\guncelleme.txt
  Remove-Item Env:CARGO_ENCODED_RUSTFLAGS
  cargo test paketteki_bildirim -- --ignored; if ($LASTEXITCODE) { exit 1 }
} else { Write-Warning "Imza anahtari yok; guncelleme.txt uretilmedi." }
$sums = "TunekKurulum.exe", "Tunek-$v-tasinabilir.zip" | ForEach-Object { (Get-FileHash "dist\$_" -Algorithm SHA256).Hash.ToLower() + "  $_" }
[IO.File]::WriteAllText("$root\dist\SHA256SUMS.txt", ($sums -join "`n") + "`n")
Get-ChildItem dist | Select-Object Name, Length
