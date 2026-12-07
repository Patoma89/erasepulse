$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

$pkg = Get-Content -Raw (Join-Path $Root "package.json") | ConvertFrom-Json
$Version = $pkg.version

Write-Host "==> Compilando ErasePulse v$Version (Tauri v2 + NSIS)..." -ForegroundColor Cyan
npx.cmd tauri build --bundles nsis
if ($LASTEXITCODE -ne 0) {
    throw "Falló tauri build con código $LASTEXITCODE"
}

$ReleaseDir = Join-Path $Root "release"
New-Item -ItemType Directory -Force -Path $ReleaseDir | Out-Null

$TargetDir = Join-Path $Root "src-tauri\target\release"
$ExePath = Join-Path $TargetDir "erasepulse.exe"
$NsisDir = Join-Path $TargetDir "bundle\nsis"

# Copy NSIS Setup
$Installer = Get-ChildItem -Path $NsisDir -Filter "*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($Installer) {
    $OutSetup = Join-Path $ReleaseDir "ErasePulse-v$Version-x64-setup.exe"
    Copy-Item -Force $Installer.FullName $OutSetup
    Write-Host "Instalador copiado: $OutSetup" -ForegroundColor Green
}

# Build Portable ZIP
if (Test-Path $ExePath) {
    $PortableStage = Join-Path $ReleaseDir "portable_stage"
    if (Test-Path $PortableStage) { Remove-Item -Recurse -Force $PortableStage }
    New-Item -ItemType Directory -Force -Path $PortableStage | Out-Null

    Copy-Item -Force $ExePath (Join-Path $PortableStage "ErasePulse.exe")
    @(
        "ErasePulse v$Version (Portable) — Suite Pulse por Patoma89",
        "==========================================================",
        "",
        "100% local-first · 0% telemetría · Borrado reversible a Papelera + Respaldos .reg.",
        "",
        "Uso recomendado:",
        "- Ejecutá ErasePulse.exe (hacé clic derecho -> Ejecutar como administrador para desinstalar apps de todo el sistema o servicios).",
        "- Los respaldos automáticos del Registro y el historial se guardan en %APPDATA%\ErasePulse.",
        "",
        "Web oficial: https://patoma89.github.io/"
    ) | Set-Content -Encoding UTF8 (Join-Path $PortableStage "LEEME.txt")

    $OutZip = Join-Path $ReleaseDir "ErasePulse-v$Version-win64-portable.zip"
    if (Test-Path $OutZip) { Remove-Item -Force $OutZip }
    Compress-Archive -Path "$PortableStage\*" -DestinationPath $OutZip -CompressionLevel Optimal
    Remove-Item -Recurse -Force $PortableStage
    Write-Host "Portable ZIP creado: $OutZip" -ForegroundColor Green
}

# Generate SHA256SUMS.txt
$HashLines = Get-ChildItem -Path $ReleaseDir -File | Where-Object { $_.Name -ne "SHA256SUMS.txt" } | ForEach-Object {
    $h = (Get-FileHash -Algorithm SHA256 -Path $_.FullName).Hash.ToLowerInvariant()
    "$h  $($_.Name)"
}
$HashLines | Set-Content -Encoding UTF8 (Join-Path $ReleaseDir "SHA256SUMS.txt")
Write-Host "Checksums generados en release\SHA256SUMS.txt" -ForegroundColor Cyan
