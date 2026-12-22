<#
.SYNOPSIS
    Empaqueta Retroly como instalador MSI (WiX v5), por usuario y sin firmar.

.DESCRIPTION
    Toma `target\release\Retroly.exe` ya compilado y genera
    `target\release\retroly.msi` con `instalador\Retroly.wxs`: instala en
    `%LOCALAPPDATA%\Programs\Retroly` (sin administrador), crea el acceso
    directo en Inicio y la entrada en «Aplicaciones instaladas». La versión se
    lee de `Cargo.toml` salvo que se pase `-Version`.

    Requiere WiX v5:
      dotnet tool install --global wix --version 5.*

.PARAMETER Version
    Versión del paquete MSI (X.Y.Z). Por defecto, la de `Cargo.toml`.

.PARAMETER Salida
    Ruta del `.msi`. Por defecto `target\release\retroly.msi`.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\instalador.ps1

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\instalador.ps1 -Version 0.3.3

.NOTES
    Este archivo debe guardarse en UTF-8 CON BOM: Windows PowerShell 5.1 lee los
    .ps1 sin BOM como ANSI y los acentos se corrompen hasta romper el parseo.
#>
[CmdletBinding()]
param(
    [string]$Version = '',
    [string]$Salida = ''
)

$ErrorActionPreference = 'Stop'

$raiz = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $raiz 'target\release\Retroly.exe'
$wxs = Join-Path $raiz 'instalador\Retroly.wxs'

if (-not $Version) {
    $texto = [System.IO.File]::ReadAllText((Join-Path $raiz 'Cargo.toml'))
    $coincidencia = [regex]::Match($texto, '(?m)^version\s*=\s*"(\d+)\.(\d+)\.(\d+)"')
    if (-not $coincidencia.Success) {
        throw 'No se pudo leer la versión de Cargo.toml.'
    }
    $Version = '{0}.{1}.{2}' -f $coincidencia.Groups[1].Value, $coincidencia.Groups[2].Value, $coincidencia.Groups[3].Value
}

if (-not $Salida) {
    $Salida = Join-Path $raiz 'target\release\retroly.msi'
}

if (-not (Test-Path -LiteralPath $exe)) {
    throw "No existe '$exe'. Ejecuta antes: cargo build --release"
}
if (-not (Test-Path -LiteralPath $wxs)) {
    throw "No existe '$wxs'."
}
if (-not (Get-Command wix -ErrorAction SilentlyContinue)) {
    throw 'No se encontró `wix`. Instálalo con: dotnet tool install --global wix --version 5.*'
}

$carpeta = Split-Path -Parent $Salida
if (-not (Test-Path -LiteralPath $carpeta)) {
    New-Item -ItemType Directory -Force -Path $carpeta | Out-Null
}
Remove-Item -LiteralPath $Salida -Force -ErrorAction SilentlyContinue

Write-Host ''
Write-Host "=== wix build (Retroly $Version, por usuario) ===" -ForegroundColor Cyan
& wix build $wxs -arch x64 -d "Version=$Version" -d "Raiz=$raiz" -o $Salida
if ($LASTEXITCODE -ne 0) {
    throw '`wix build` falló.'
}

if (-not (Test-Path -LiteralPath $Salida)) {
    throw "No se generó '$Salida'."
}

Write-Host ''
Write-Host "MSI sin firmar (por usuario): $Salida" -ForegroundColor Green
Write-Host 'Windows puede avisar de SmartScreen al descargarlo («Más información → Ejecutar de todas formas»).'
