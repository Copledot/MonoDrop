$ErrorActionPreference = "Stop"

Write-Host "=== 1. Verificando Rust (cargo) ===" -ForegroundColor Cyan
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Error "No se encontro 'cargo'. Instala Rust primero con: winget install Rustlang.Rustup"
    exit 1
}

Write-Host "=== 2. Compilando MonoDrop en modo Release ===" -ForegroundColor Cyan
Push-Location $PSScriptRoot
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) {
        Write-Error "Fallo la compilacion de Rust."
        exit $LASTEXITCODE
    }
} finally {
    Pop-Location
}

$exePath = Join-Path $PSScriptRoot "target\release\monodrop.exe"
Write-Host "Ejecutable compilado: $exePath" -ForegroundColor Green

Write-Host "=== 3. Buscando Inno Setup (ISCC.exe) ===" -ForegroundColor Cyan
$isccCandidates = @(
    (Get-Command iscc -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
    "C:\Program Files\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) }

$iscc = $isccCandidates | Select-Object -First 1
if (-not $iscc) {
    Write-Warning "No se encontro Inno Setup 6 (ISCC.exe)."
    Write-Host "Instala Inno Setup con: winget install JRSoftware.InnoSetup"
    Write-Host "Luego vuelve a ejecutar este script para generar dist\install.exe"
    exit 0
}

Write-Host "=== 4. Generando dist\install.exe ===" -ForegroundColor Cyan
$issPath = Join-Path $PSScriptRoot "installer\MonoDrop.iss"
& $iscc $issPath
if ($LASTEXITCODE -ne 0) {
    Write-Error "Error al generar install.exe con Inno Setup."
    exit $LASTEXITCODE
}

$installerOut = Join-Path $PSScriptRoot "dist\install.exe"
Write-Host ""
Write-Host "LISTO! Instalador generado en: $installerOut" -ForegroundColor Green
