<#
.SYNOPSIS
    Prepara el instalador .exe de Retroly (el propio Retroly.exe versionado).

.DESCRIPTION
    Retroly.exe es a la vez app e instalador: al ejecutarse con otro nombre
    (por ejemplo `retroly_0.3.10.exe`) o con `--instalar`, abre el asistente
    GPUI propio e instala en `%LOCALAPPDATA%\Programs\Retroly` sin MSI ni
    administrador. Este script copia `target\release\Retroly.exe` ya compilado
    a `target\release\retroly_<versión>.exe` (`-Salida` para otra ruta) para
    publicarlo con ese nombre. La versión se lee de `Cargo.toml` salvo
    `-Version`.

.PARAMETER Version
    Versión que se anuncia (X.Y.Z). Por defecto, la de `Cargo.toml`.

.PARAMETER Salida
    Ruta del `.exe`. Por defecto `target\release\retroly_<versión>.exe`.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\instalador.ps1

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

if (-not $Version) {
    $texto = [System.IO.File]::ReadAllText((Join-Path $raiz 'Cargo.toml'))
    $coincidencia = [regex]::Match($texto, '(?m)^version\s*=\s*"(\d+)\.(\d+)\.(\d+)"')
    if (-not $coincidencia.Success) {
        throw 'No se pudo leer la versión de Cargo.toml.'
    }
    $Version = '{0}.{1}.{2}' -f $coincidencia.Groups[1].Value, $coincidencia.Groups[2].Value, $coincidencia.Groups[3].Value
}

if (-not $Salida) {
    $Salida = Join-Path $raiz "target\release\retroly_$Version.exe"
}
$Salida = $PSCmdlet.GetUnresolvedProviderPathFromPSPath($Salida)

if (-not (Test-Path -LiteralPath $exe)) {
    throw "No existe '$exe'. Ejecuta antes: cargo build --release"
}

$carpeta = Split-Path -Parent $Salida
if (-not (Test-Path -LiteralPath $carpeta)) {
    New-Item -ItemType Directory -Force -Path $carpeta | Out-Null
}
Remove-Item -LiteralPath $Salida -Force -ErrorAction SilentlyContinue
Copy-Item -LiteralPath $exe -Destination $Salida -Force

Write-Host ''
Write-Host "Instalador de Retroly $Version (sin firmar, por usuario): $Salida" -ForegroundColor Green
Write-Host 'Windows puede avisar de SmartScreen al descargarlo («Más información → Ejecutar de todas formas»).'