# Kurucuyu ve taşınabilir zip'i dist klasörüne üretir.
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot; Set-Location $root
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:Path += ";$env:USERPROFILE\.cargo\bin" }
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
Copy-Item target\paket\release\tunek.exe, README.md, docs\gizlilik.md, LICENSE $t
Copy-Item ornekler $t -Recurse
Compress-Archive "$t\*" "dist\Tunek-$v-tasinabilir.zip" -Force
Remove-Item $t -Recurse -Force
Get-ChildItem dist | Select-Object Name, Length
