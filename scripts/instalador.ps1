<#
.SYNOPSIS
    Empaqueta Retroly como MSI y como instalador `.exe` de Windows (por usuario
    y sin firmar).

.DESCRIPTION
    Toma `target\release\Retroly.exe` ya compilado y genera dos archivos:

    - `target\release\retroly.msi` con `instalador\Retroly.wxs`: asistente en
      español, inglés y chino (sigue el idioma de Windows; inglés por defecto,
      MSI base) con bienvenida, accesos directos en Inicio/Escritorio, confirmar,
      progreso y fin con «Abrir Retroly». Instala en
      `%LOCALAPPDATA%\Programs\Retroly` (sin administrador) y crea la entrada en
      «Aplicaciones instaladas». Se conserva con ese nombre como asset
      compatible para los actualizadores antiguos.
    - `target\release\retroly_<versión>.exe`: lanzador nativo
      (`instalador\lanzador.rs`, compilado con `rustc`) que incrusta el MSI. Al
      abrirlo ejecuta `msiexec /i` con el asistente completo; con `/quiet` (o
      `/silent`) ejecuta `msiexec /qn /norestart` para la actualización
      silenciosa desde la app. Es el instalador que se publica y descarga.

    La versión se lee de `Cargo.toml` salvo que se pase `-Version`; el
    ProductCode se deriva de ella para que las tres compilaciones de idioma
    compartan identidad y las transformaciones de idioma se incrusten en el MSI
    base.

    Requiere WiX v5 con las extensiones UI y Util y `rustc` en el PATH:
      dotnet tool install --global wix --version 5.*
      wix extension add -g WixToolset.UI.wixext/5.0.2
      wix extension add -g WixToolset.Util.wixext/5.0.2

.PARAMETER Version
    Versión del paquete (X.Y.Z). Por defecto, la de `Cargo.toml`.

.PARAMETER Salida
    Ruta del `.msi`. Por defecto `target\release\retroly.msi`.

.PARAMETER SalidaExe
    Ruta del instalador `.exe`. Por defecto
    `target\release\retroly_<versión>.exe`.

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
    [string]$Salida = '',
    [string]$SalidaExe = ''
)

$ErrorActionPreference = 'Stop'

$raiz = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $raiz 'target\release\Retroly.exe'
$wxs = Join-Path $raiz 'instalador\Retroly.wxs'
$textos = Join-Path $raiz 'instalador\textos'
$lanzador = Join-Path $raiz 'instalador\lanzador.rs'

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
$Salida = $PSCmdlet.GetUnresolvedProviderPathFromPSPath($Salida)
if (-not $SalidaExe) {
    $SalidaExe = Join-Path $raiz "target\release\retroly_$Version.exe"
}
$SalidaExe = $PSCmdlet.GetUnresolvedProviderPathFromPSPath($SalidaExe)

if (-not (Test-Path -LiteralPath $exe)) {
    throw "No existe '$exe'. Ejecuta antes: cargo build --release"
}
if (-not (Test-Path -LiteralPath $wxs)) {
    throw "No existe '$wxs'."
}
if (-not (Test-Path -LiteralPath $lanzador)) {
    throw "No existe '$lanzador'."
}
if (-not (Get-Command wix -ErrorAction SilentlyContinue)) {
    throw 'No se encontró `wix`. Instálalo con: dotnet tool install --global wix --version 5.*'
}
if (-not (Get-Command rustc -ErrorAction SilentlyContinue)) {
    throw 'No se encontró `rustc`. Instala el toolchain de Rust.'
}

$carpeta = Split-Path -Parent $Salida
if (-not (Test-Path -LiteralPath $carpeta)) {
    New-Item -ItemType Directory -Force -Path $carpeta | Out-Null
}
Remove-Item -LiteralPath $Salida -Force -ErrorAction SilentlyContinue

$sha = [System.Security.Cryptography.SHA256]::Create()
try {
    $hash = $sha.ComputeHash([System.Text.Encoding]::UTF8.GetBytes("Retroly-$Version"))
} finally {
    $sha.Dispose()
}
$bytes = New-Object byte[] 16
[Array]::Copy($hash, 0, $bytes, 0, 16)
$productCode = '{' + ([guid]::new($bytes)).ToString().ToUpperInvariant() + '}'

$idiomas = @(
    @{ Cultura = 'en-US'; Lcid = '1033' },
    @{ Cultura = 'es-ES'; Lcid = '3082' },
    @{ Cultura = 'zh-CN'; Lcid = '2052' }
)

if (-not ('Retroly.MsiMultiIdioma' -as [type])) {
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

namespace Retroly {
    public static class MsiMultiIdioma {
        [DllImport("msi.dll", CharSet = CharSet.Unicode)]
        static extern uint MsiOpenDatabaseW(string path, IntPtr persist, out uint db);
        [DllImport("msi.dll", CharSet = CharSet.Unicode)]
        static extern uint MsiDatabaseOpenViewW(uint db, string query, out uint view);
        [DllImport("msi.dll")]
        static extern uint MsiCreateRecord(uint count);
        [DllImport("msi.dll", CharSet = CharSet.Unicode)]
        static extern uint MsiRecordSetStreamW(uint record, uint field, string path);
        [DllImport("msi.dll")]
        static extern uint MsiViewExecute(uint view, uint record);
        [DllImport("msi.dll", CharSet = CharSet.Unicode)]
        static extern uint MsiGetSummaryInformationW(uint db, string path, uint updateCount, out uint summary);
        [DllImport("msi.dll", CharSet = CharSet.Unicode)]
        static extern uint MsiSummaryInfoSetPropertyW(uint summary, uint property, uint dataType, int intValue, IntPtr fileTime, string value);
        [DllImport("msi.dll")]
        static extern uint MsiSummaryInfoPersist(uint summary);
        [DllImport("msi.dll")]
        static extern uint MsiDatabaseCommit(uint db);
        [DllImport("msi.dll")]
        static extern uint MsiCloseHandle(uint handle);

        static void Comprobar(uint rc, string operacion) {
            if (rc != 0) { throw new Exception(operacion + " falló (código " + rc + ")."); }
        }

        public static void Incrustar(string msi, string[] nombres, string[] msts, string plantilla) {
            uint db;
            Comprobar(MsiOpenDatabaseW(msi, (IntPtr)1, out db), "MsiOpenDatabase");
            try {
                for (int i = 0; i < nombres.Length; i++) {
                    uint view;
                    Comprobar(MsiDatabaseOpenViewW(db, "INSERT INTO `_Storages` (`Name`, `Data`) VALUES ('" + nombres[i] + "', ?)", out view), "MsiDatabaseOpenView");
                    try {
                        uint rec = MsiCreateRecord(1);
                        try {
                            Comprobar(MsiRecordSetStreamW(rec, 1, msts[i]), "MsiRecordSetStream");
                            Comprobar(MsiViewExecute(view, rec), "MsiViewExecute");
                        } finally { MsiCloseHandle(rec); }
                    } finally { MsiCloseHandle(view); }
                }
                uint summary;
                Comprobar(MsiGetSummaryInformationW(db, null, 1, out summary), "MsiGetSummaryInformation");
                try {
                    Comprobar(MsiSummaryInfoSetPropertyW(summary, 7, 30, 0, IntPtr.Zero, plantilla), "MsiSummaryInfoSetProperty");
                    Comprobar(MsiSummaryInfoPersist(summary), "MsiSummaryInfoPersist");
                } finally { MsiCloseHandle(summary); }
                Comprobar(MsiDatabaseCommit(db), "MsiDatabaseCommit");
            } finally { MsiCloseHandle(db); }
        }
    }
}
'@
}

$temporal = Join-Path ([System.IO.Path]::GetTempPath()) ('retroly-msi-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $temporal | Out-Null
try {
    Write-Host ''
    Write-Host "=== wix build (Retroly $Version, por usuario, en-US/es-ES/zh-CN) ===" -ForegroundColor Cyan
    foreach ($idioma in $idiomas) {
        $wxl = Join-Path $textos "$($idioma.Cultura).wxl"
        if (-not (Test-Path -LiteralPath $wxl)) {
            throw "No existe '$wxl'."
        }
        $msi = Join-Path $temporal "retroly_$($idioma.Cultura).msi"
        & wix build $wxs -arch x64 -culture $idioma.Cultura -loc $wxl -d "Version=$Version" -d "ProductCode=$productCode" -d "Raiz=$raiz" -ext WixToolset.UI.wixext -ext WixToolset.Util.wixext -o $msi
        if ($LASTEXITCODE -ne 0) {
            throw "``wix build`` falló ($($idioma.Cultura))."
        }
        if (-not (Test-Path -LiteralPath $msi)) {
            throw "No se generó '$msi'."
        }
        $idioma.Msi = $msi
    }

    $base = $idiomas[0].Msi
    foreach ($idioma in $idiomas[1..($idiomas.Count - 1)]) {
        $mst = Join-Path $temporal "$($idioma.Cultura).mst"
        & wix msi transform $base $idioma.Msi -t language -out $mst
        if ($LASTEXITCODE -ne 0) {
            throw "``wix msi transform`` falló ($($idioma.Cultura))."
        }
        if (-not (Test-Path -LiteralPath $mst)) {
            throw "No se generó '$mst'."
        }
        $idioma.Mst = $mst
    }

    $nombres = @()
    $msts = @()
    foreach ($idioma in $idiomas[1..($idiomas.Count - 1)]) {
        $nombres += $idioma.Lcid
        $msts += $idioma.Mst
    }
    $plantilla = 'x64;' + (($idiomas | ForEach-Object { $_.Lcid }) -join ',')

    Copy-Item -LiteralPath $base -Destination $Salida -Force
    [Retroly.MsiMultiIdioma]::Incrustar($Salida, $nombres, $msts, $plantilla)
} finally {
    Remove-Item -LiteralPath $temporal -Recurse -Force -ErrorAction SilentlyContinue
}

if (-not (Test-Path -LiteralPath $Salida)) {
    throw "No se generó '$Salida'."
}

$carpetaExe = Split-Path -Parent $SalidaExe
if (-not (Test-Path -LiteralPath $carpetaExe)) {
    New-Item -ItemType Directory -Force -Path $carpetaExe | Out-Null
}
Remove-Item -LiteralPath $SalidaExe -Force -ErrorAction SilentlyContinue
$env:RETROLY_MSI = $Salida
try {
    Write-Host ''
    Write-Host "=== rustc (retroly_$Version.exe) ===" -ForegroundColor Cyan
    & rustc --edition 2021 -O $lanzador -o $SalidaExe
    if ($LASTEXITCODE -ne 0) {
        throw '`rustc` falló al compilar el lanzador.'
    }
} finally {
    Remove-Item Env:RETROLY_MSI -ErrorAction SilentlyContinue
}
if (-not (Test-Path -LiteralPath $SalidaExe)) {
    throw "No se generó '$SalidaExe'."
}

Write-Host ''
Write-Host "MSI compatible sin firmar (por usuario, en-US/es-ES/zh-CN): $Salida" -ForegroundColor Green
Write-Host "Instalador EXE sin firmar (por usuario, retroly_$Version.exe): $SalidaExe" -ForegroundColor Green
Write-Host 'Windows puede avisar de SmartScreen al descargarlo («Más información → Ejecutar de todas formas»).'
