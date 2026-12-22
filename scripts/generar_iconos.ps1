<#
.SYNOPSIS
    Regenera los iconos de Retroly desde los PNG maestros.

.DESCRIPTION
    Fuentes (1024x1024, RGBA):

      recursos\app_icono\1024x1024.png   icono de la aplicación (grupo 1)
      recursos\doctipo\1024x1024.png     icono del tipo de archivo (grupo 2)

    Destinos:

      recursos\app_icono\*.ico           un tamaño por archivo; build.rs los
                                         combina en el `.ico` del `.exe`
      recursos\doctipo\*.ico
      msix\app_icono\*.png y app.ico     tiles y logos del paquete MSIX
      msix\doctipo\*.png                 logo del tipo de archivo en el MSIX

    Cada destino conserva su nombre y sus dimensiones actuales: el script lee
    el ancho/alto del archivo que ya existe y vuelve a pintarlo desde el PNG
    maestro. `app.ico` se genera multirresolución (16–256 px).

    Los PNG se reducen con System.Drawing (HighQualityBicubic) conservando el
    canal alfa. Los `.ico` guardan cada imagen como PNG comprimido dentro del
    contenedor ICO (soportado por Windows Vista+ y por build.rs).

.PARAMETER SoloListar
    No escribe nada: muestra las dimensiones actuales de los destinos.

.PARAMETER IconoApp
    PNG maestro del icono de la aplicación.

.PARAMETER IconoDoctipo
    PNG maestro del icono del tipo de archivo.

.EXAMPLE
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\generar_iconos.ps1

.EXAMPLE
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\generar_iconos.ps1 -SoloListar
#>
[CmdletBinding()]
param(
    [switch]$SoloListar,
    [string]$IconoApp = 'recursos\app_icono\1024x1024.png',
    [string]$IconoDoctipo = 'recursos\doctipo\1024x1024.png'
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$raiz = Split-Path -Parent $PSScriptRoot
$carpetaApp = Join-Path $raiz 'recursos\app_icono'
$carpetaDoctipo = Join-Path $raiz 'recursos\doctipo'
$carpetaMsixApp = Join-Path $raiz 'msix\app_icono'
$carpetaMsixDoctipo = Join-Path $raiz 'msix\doctipo'

# Tamaños del `.ico` multirresolución del paquete MSIX.
$tamanosAppIco = 16, 20, 24, 32, 40, 48, 64, 96, 128, 256

function Escribir-Aviso {
    param([string]$Mensaje)
    Write-Host $Mensaje
}

# Crea un lienzo RGBA del tamaño pedido con la imagen escalada sin deformar
# (ajuste "contain": si el destino no es cuadrado, se centra y sobran margenes
# transparentes), como los tiles anchos del MSIX.
function Nueva-Imagen {
    param(
        [Parameter(Mandatory = $true)][System.Drawing.Image]$Origen,
        [Parameter(Mandatory = $true)][int]$Ancho,
        [Parameter(Mandatory = $true)][int]$Alto
    )

    $lienzo = New-Object System.Drawing.Bitmap($Ancho, $Alto, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $lienzo.SetResolution(96, 96)

    $escala = [Math]::Min($Ancho / $Origen.Width, $Alto / $Origen.Height)
    $anchoDibujo = [int][Math]::Round($Origen.Width * $escala)
    $altoDibujo = [int][Math]::Round($Origen.Height * $escala)
    $x = [int][Math]::Floor(($Ancho - $anchoDibujo) / 2)
    $y = [int][Math]::Floor(($Alto - $altoDibujo) / 2)

    $grafico = [System.Drawing.Graphics]::FromImage($lienzo)
    try {
        $grafico.CompositingMode = [System.Drawing.Drawing2D.CompositingMode]::SourceCopy
        $grafico.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
        $grafico.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $grafico.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $grafico.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
        $rectangulo = New-Object System.Drawing.Rectangle($x, $y, $anchoDibujo, $altoDibujo)
        $grafico.DrawImage($Origen, $rectangulo)
    } finally {
        $grafico.Dispose()
    }

    return $lienzo
}

function Obtener-Dimension {
    param([Parameter(Mandatory = $true)][string]$Ruta)

    $imagen = [System.Drawing.Image]::FromFile($Ruta)
    try {
        return [pscustomobject]@{ Ancho = $imagen.Width; Alto = $imagen.Height }
    } finally {
        $imagen.Dispose()
    }
}

function Obtener-BytesPng {
    param([Parameter(Mandatory = $true)][System.Drawing.Bitmap]$Imagen)

    $memoria = New-Object System.IO.MemoryStream
    try {
        $Imagen.Save($memoria, [System.Drawing.Imaging.ImageFormat]::Png)
        # La coma evita que PowerShell enumere el byte[] en la tubería.
        return ,$memoria.ToArray()
    } finally {
        $memoria.Dispose()
    }
}

function Guardar-Png {
    param(
        [Parameter(Mandatory = $true)][System.Drawing.Image]$Origen,
        [Parameter(Mandatory = $true)][string]$Ruta,
        [Parameter(Mandatory = $true)][int]$Ancho,
        [Parameter(Mandatory = $true)][int]$Alto
    )

    $lienzo = Nueva-Imagen -Origen $Origen -Ancho $Ancho -Alto $Alto
    try {
        $lienzo.Save($Ruta, [System.Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $lienzo.Dispose()
    }
}

# Escribe un `.ico` con las imagenes dadas (cada una PNG comprimido).
function Guardar-Ico {
    param(
        [Parameter(Mandatory = $true)][object[]]$Imagenes,
        [Parameter(Mandatory = $true)][string]$Ruta
    )

    $flujo = [System.IO.File]::Open($Ruta, [System.IO.FileMode]::Create, [System.IO.FileAccess]::Write)
    $escritor = New-Object System.IO.BinaryWriter($flujo)
    try {
        $escritor.Write([uint16]0)                  # reservado
        $escritor.Write([uint16]1)                  # tipo = icono
        $escritor.Write([uint16]$Imagenes.Count)    # numero de imagenes

        $desplazamiento = 6 + (16 * $Imagenes.Count)
        foreach ($imagen in $Imagenes) {
            # En ICO, 0 representa 256 px.
            $ancho = if ($imagen.Ancho -ge 256) { 0 } else { $imagen.Ancho }
            $alto = if ($imagen.Alto -ge 256) { 0 } else { $imagen.Alto }

            $escritor.Write([byte]$ancho)
            $escritor.Write([byte]$alto)
            $escritor.Write([byte]0)                # colores de paleta
            $escritor.Write([byte]0)                # reservado
            $escritor.Write([uint16]1)              # planos
            $escritor.Write([uint16]32)             # bits por pixel
            $escritor.Write([uint32]$imagen.Bytes.Length)
            $escritor.Write([uint32]$desplazamiento)

            $desplazamiento += $imagen.Bytes.Length
        }

        foreach ($imagen in $Imagenes) {
            $escritor.Write($imagen.Bytes)
        }
    } finally {
        $escritor.Dispose()
        $flujo.Dispose()
    }
}

# Devuelve la imagen generada como objeto listo para Guardar-Ico.
function Nueva-EntradaIco {
    param(
        [Parameter(Mandatory = $true)][System.Drawing.Image]$Origen,
        [Parameter(Mandatory = $true)][int]$Ancho,
        [Parameter(Mandatory = $true)][int]$Alto
    )

    $lienzo = Nueva-Imagen -Origen $Origen -Ancho $Ancho -Alto $Alto
    try {
        return [pscustomobject]@{
            Ancho = $Ancho
            Alto = $Alto
            Bytes = Obtener-BytesPng -Imagen $lienzo
        }
    } finally {
        $lienzo.Dispose()
    }
}

# Genera los `.ico` de una carpeta de recursos usando el tamaño del nombre.
function Generar-IcosRecursos {
    param(
        [Parameter(Mandatory = $true)][string]$Carpeta,
        [Parameter(Mandatory = $true)][System.Drawing.Image]$Origen
    )

    foreach ($archivo in Get-ChildItem -LiteralPath $Carpeta -Filter '*.ico' | Sort-Object Name) {
        $coincidencia = [regex]::Match($archivo.BaseName, '^(\d+)x(\d+)$')
        if (-not $coincidencia.Success) {
            Escribir-Aviso "  omitido (nombre sin tamaño): $($archivo.Name)"
            continue
        }

        $ancho = [int]$coincidencia.Groups[1].Value
        $alto = [int]$coincidencia.Groups[2].Value

        if ($SoloListar) {
            Escribir-Aviso ("  {0,-24} {1}x{2}" -f $archivo.Name, $ancho, $alto)
            continue
        }

        $entrada = Nueva-EntradaIco -Origen $Origen -Ancho $ancho -Alto $alto
        Guardar-Ico -Imagenes @($entrada) -Ruta $archivo.FullName
        Escribir-Aviso ("  {0,-24} {1}x{2}" -f $archivo.Name, $ancho, $alto)
    }
}

# Genera los PNG de una carpeta MSIX conservando las dimensiones actuales.
function Generar-PngsMsix {
    param(
        [Parameter(Mandatory = $true)][string]$Carpeta,
        [Parameter(Mandatory = $true)][System.Drawing.Image]$Origen
    )

    foreach ($archivo in Get-ChildItem -LiteralPath $Carpeta -Filter '*.png' | Sort-Object Name) {
        $dimension = Obtener-Dimension -Ruta $archivo.FullName

        if ($SoloListar) {
            Escribir-Aviso ("  {0,-52} {1}x{2}" -f $archivo.Name, $dimension.Ancho, $dimension.Alto)
            continue
        }

        Guardar-Png -Origen $Origen -Ruta $archivo.FullName -Ancho $dimension.Ancho -Alto $dimension.Alto
        Escribir-Aviso ("  {0,-52} {1}x{2}" -f $archivo.Name, $dimension.Ancho, $dimension.Alto)
    }
}

if (-not (Test-Path -LiteralPath (Join-Path $raiz $IconoApp))) {
    throw "No existe el PNG maestro '$IconoApp'."
}
if (-not (Test-Path -LiteralPath (Join-Path $raiz $IconoDoctipo))) {
    throw "No existe el PNG maestro '$IconoDoctipo'."
}

$fuenteApp = [System.Drawing.Image]::FromFile((Join-Path $raiz $IconoApp))
$fuenteDoctipo = [System.Drawing.Image]::FromFile((Join-Path $raiz $IconoDoctipo))

try {
    Escribir-Aviso ''
    Escribir-Aviso 'recursos\app_icono (*.ico)'
    Generar-IcosRecursos -Carpeta $carpetaApp -Origen $fuenteApp

    Escribir-Aviso ''
    Escribir-Aviso 'recursos\doctipo (*.ico)'
    Generar-IcosRecursos -Carpeta $carpetaDoctipo -Origen $fuenteDoctipo

    Escribir-Aviso ''
    Escribir-Aviso 'msix\app_icono (*.png)'
    Generar-PngsMsix -Carpeta $carpetaMsixApp -Origen $fuenteApp

    $rutaAppIco = Join-Path $carpetaMsixApp 'app.ico'
    if (Test-Path -LiteralPath $rutaAppIco) {
        if ($SoloListar) {
            Escribir-Aviso ("  {0,-52} multirresolucion {1}" -f 'app.ico', ($tamanosAppIco -join '/'))
        } else {
            $entradas = @()
            foreach ($lado in $tamanosAppIco) {
                $entradas += Nueva-EntradaIco -Origen $fuenteApp -Ancho $lado -Alto $lado
            }
            Guardar-Ico -Imagenes $entradas -Ruta $rutaAppIco
            Escribir-Aviso ("  {0,-52} multirresolucion {1}" -f 'app.ico', ($tamanosAppIco -join '/'))
        }
    }

    Escribir-Aviso ''
    Escribir-Aviso 'msix\doctipo (*.png)'
    Generar-PngsMsix -Carpeta $carpetaMsixDoctipo -Origen $fuenteDoctipo
} finally {
    $fuenteApp.Dispose()
    $fuenteDoctipo.Dispose()
}

Escribir-Aviso ''
if ($SoloListar) {
    Escribir-Aviso 'Dimensiones actuales (no se escribio nada).'
} else {
    Escribir-Aviso 'Iconos regenerados.'
}
