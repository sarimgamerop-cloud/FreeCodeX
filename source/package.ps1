# Build the release executable and pack it with the Python engine it drives.
#
#   powershell -ExecutionPolicy Bypass -File package.ps1
#
# Output: dist\fcc-filler-app-<version>\ and dist\fcc-filler-app-<version>-windows-x64.zip

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Split-Path -Parent $here

$toolchain = "stable-x86_64-pc-windows-gnu"
if (-not (rustup toolchain list | Select-String -SimpleMatch $toolchain)) {
    throw "missing Rust toolchain $toolchain (rustup toolchain install $toolchain)"
}
Write-Host "building with $toolchain"

Write-Host "building fcc-filler-app (release)"
Push-Location $here
try {
    & cargo "+$toolchain" build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
} finally {
    Pop-Location
}

$exe = Join-Path $here "target\release\fcc-filler-app.exe"
if (-not (Test-Path $exe)) { throw "missing $exe" }

$version = (Select-String -Path (Join-Path $here "Cargo.toml") -Pattern '^version\s*=\s*"([^"]+)"' |
    Select-Object -First 1).Matches.Groups[1].Value
$name = "fcc-filler-app-$version"
$dist = Join-Path $here "dist"
$stage = Join-Path $dist $name

if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Path $stage -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $stage "src") -Force | Out-Null

Copy-Item $exe (Join-Path $stage "fcc-filler-app.exe")
Copy-Item (Join-Path $here "README.md") (Join-Path $stage "README.md")
Copy-Item (Join-Path $root "src\fcc_filler") (Join-Path $stage "src\fcc_filler") -Recurse
Get-ChildItem (Join-Path $stage "src\fcc_filler") -Recurse -Directory -Filter "__pycache__" |
    Remove-Item -Recurse -Force
Get-ChildItem (Join-Path $stage "src\fcc_filler") -Recurse -File -Include "*.pyc" |
    Remove-Item -Force

# A MIT notice next to the binary when the repository has one.
foreach ($license in @("$root\LICENSE", "$root\LICENSE.md")) {
    if (Test-Path $license) { Copy-Item $license $stage; break }
}

$hash = (Get-FileHash (Join-Path $stage "fcc-filler-app.exe") -Algorithm SHA256).Hash
"$hash  fcc-filler-app.exe" | Set-Content (Join-Path $stage "SHA256.txt") -Encoding ascii

$zip = Join-Path $dist "$name-windows-x64.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path $stage -DestinationPath $zip

Write-Host ""
Write-Host "executable: $exe"
Write-Host "package:    $stage"
Write-Host "zip:        $zip"
