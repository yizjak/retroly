<#
.SYNOPSIS
    Sube la versión, empaqueta/firma Retroly en Windows, sincroniza con WSL y
    quita archivos nulos desde un único script.

.DESCRIPTION
    Punto único para versionar, preparar una entrega de Retroly, crear el
    instalador EXE, sincronizar con WSL y quitar archivos nulos:

      * Subir versión: actualiza `Cargo.toml`, `Cargo.lock` y el manifiesto
        MSIX (`A.B.C.D`). Sin valor pregunta a qué versión pasar; Enter
        incrementa el tercer componente (0.2.9 -> 0.3.0; 0.9.9 -> 1.0.0) y el
        cuarto se pone a 0. Muestra la versión actual y la nueva y pide
        confirmación antes de escribir.
      * Release local: compila con `cargo build --release` y, si se elige,
        firma `target\release\Retroly.exe` con un certificado autofirmado
        confiado solo en este equipo.
      * Modo dev: compila en debug y relanza `target\debug\Retroly.exe` al
        guardar cambios en `src\`, `recursos\`, `Cargo.toml` o `build.rs`
        (Ctrl+C para salir), para iterar en el diseño sin ejecutar `cargo run`
        a mano. Si hay sesiones de agentes de OpenCode/Rune trabajando en este
        repo, espera a que terminen todas antes de compilar y relanzar (la
        previa actual sigue abierta y los agentes pueden usar cargo check/test).
      * MSIX para la Microsoft Store: compila con `cargo build --release`,
        prepara un directorio autocontenido y lo empaqueta con `winapp` en
        `target\release\`. El paquete sin firmar es el que se sube al Partner
        Center (Microsoft lo firma al publicar); el firmado usa
        `privado\devcert.pfx` y sirve para probarlo en local.
      * Instalador .exe: compila con `cargo build --release`, ejecuta
        `scripts\instalador.ps1` para copiar `target\release\Retroly.exe` como
        `target\release\retroly_<versión>.exe` (el propio binario en modo
        instalador, sin MSI) y, si se elige, lo firma con el mismo certificado
        autofirmado.
      * Sincronizar con WSL: copia el árbol de trabajo al sistema de archivos
        de WSL (ext4), excluye `target/`, `datos/`, `cache/` y `privado/` y ejecuta
        `scripts/linux.sh` dentro de WSL con la acción pedida.
      * Quitar archivos nulos: elimina el archivo `nul` que crean las
        redirecciones `2>nul` en shells que no interpretan el dispositivo nulo
        de Windows; muestra su contenido si no está vacío y lo borra con la
        ruta extendida `\\?\`.
      * Hacer limpieza: limpia `target\`, eligiendo entre rutina (debug,
        temporales, carpetas de prueba de actualización, restos sueltos y PDB;
        conserva la caché release) o máxima
        (`cargo clean`, borra todo `target\`). Se puede hacer en Windows, en
        Linux/WSL (en el destino sincronizado con `scripts/linux.sh limpiar`)
        o en ambos.

    Sin parámetros pregunta qué hacer (subir versión, release local, MSIX,
    crear instalador EXE, sincronizar con WSL, quitar archivos nulos, hacer
    limpieza o modo dev) y, en local/msix/instalador, si se firma.

.PARAMETER Modo
    `local` para el ejecutable, `msix` para el paquete de la Store,
    `instalador` para el instalador, `version` para subir la versión, `wsl`
    para sincronizar con WSL, `nul` para quitar archivos nulos, `limpiar` para
    hacer limpieza de `target\` o `dev` para recompilar y relanzar al guardar.

.PARAMETER Firma
    `firmar` o `sinfirmar`. Si se omite, se pregunta (local/msix/instalador).

.PARAMETER Limpieza
    En `limpiar`: `rutina` (debug, temporales, carpetas de prueba de
    actualización, restos sueltos y PDB; conserva la caché release) o `maxima`
    (`cargo clean`, borra todo `target\`). Si se
    omite, se pregunta.

.PARAMETER Donde
    En `limpiar`: `windows`, `wsl` (Linux/WSL, en el destino sincronizado) o
    `ambos`. Si se omite, se pregunta.

.PARAMETER Version
    Versión destino de la subida (`x.y.z` o `x.y.z.w`; de dos a cuatro
    componentes) o, en `msix`, versión del paquete (`x.y.z.0`). Se completa
    con ceros si faltan componentes. En la subida, si se omite se pregunta;
    en `msix`, por defecto, la del manifiesto.

.PARAMETER Arch
    Arquitectura del MSIX. Por defecto `x64`.

.PARAMETER Sujeto
    Sujeto del certificado autofirmado que se usa para el release local.

.PARAMETER ModoWsl
    Acción dentro de WSL con `-Modo wsl`: `release` (por defecto, compila
    release), `debug`, `check` o `ninguno` (solo sincronizar).

.PARAMETER Distro
    Distribución de WSL donde sincronizar. Por defecto `Ubuntu`.

.PARAMETER Destino
    Carpeta destino dentro de WSL. Por defecto `~/dev/Retroly`.

.PARAMETER SinBorrar
    No pasa `--delete` a rsync: conserva en WSL los archivos que ya no existen
    en Windows.

.EXAMPLE
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\win.ps1

.EXAMPLE
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\win.ps1 -Modo msix -Firma sinfirmar

.EXAMPLE
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\win.ps1 -Modo version -Version 0.3.0

.EXAMPLE
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\win.ps1 -Modo wsl

.EXAMPLE
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\win.ps1 -Modo wsl -ModoWsl check

.EXAMPLE
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\win.ps1 -Modo instalador

.EXAMPLE
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\win.ps1 -Modo nul

.EXAMPLE
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\win.ps1 -Modo dev

.EXAMPLE
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\win.ps1 -Modo limpiar -Limpieza rutina -Donde ambos

.NOTES
    Para el MSIX hace falta `winget install Microsoft.WinAppCli`.
    El instalador .exe no necesita herramientas extra: es el propio
    `Retroly.exe` compilado (`scripts\instalador.ps1`).

    Para sincronizar con WSL hace falta WSL 2 con Ubuntu y `rsync` instalado:
      wsl -d Ubuntu -- sudo apt install -y rsync

    Este archivo debe guardarse en UTF-8 CON BOM: Windows PowerShell 5.1 lee los
    .ps1 sin BOM como ANSI y los acentos se corrompen hasta romper el parseo.
#>
[CmdletBinding()]
param(
    [ValidateSet('local', 'msix', 'version', 'wsl', 'instalador', 'nul', 'limpiar', 'dev')][string]$Modo,
    [ValidateSet('firmar', 'sinfirmar')][string]$Firma,
    [ValidateSet('rutina', 'maxima')][string]$Limpieza,
    [ValidateSet('windows', 'wsl', 'ambos')][string]$Donde,
    [string]$Version = '',
    [ValidateSet('x64', 'arm64', 'x86')][string]$Arch = 'x64',
    [string]$Sujeto = 'CN=Retroly (autofirmado, solo este equipo)',
    [ValidateSet('release', 'debug', 'check', 'ninguno')]
    [string]$ModoWsl = 'release',
    [string]$Distro = 'Ubuntu',
    [string]$Destino = '~/dev/Retroly',
    [switch]$SinBorrar
)

$ErrorActionPreference = 'Stop'

$utf8SinBom = New-Object System.Text.UTF8Encoding($false)

$raiz = Split-Path -Parent $PSScriptRoot
$release = Join-Path $raiz 'target\release'
$exe = Join-Path $release 'Retroly.exe'
$manifiesto = Join-Path $raiz 'msix\Package.appxmanifest'
$certificadoMsix = Join-Path $raiz 'privado\devcert.pfx'
$instalador = Join-Path $raiz 'scripts\instalador.ps1'

function Preguntar-Opcion {
    param(
        [Parameter(Mandatory = $true)][string]$Titulo,
        [Parameter(Mandatory = $true)][string[]]$Opciones
    )

    while ($true) {
        Write-Host ''
        Write-Host $Titulo
        for ($i = 0; $i -lt $Opciones.Count; $i++) {
            Write-Host ("  {0}) {1}" -f ($i + 1), $Opciones[$i])
        }

        $respuesta = ([string](Read-Host 'Elige una opción')).Trim()
        $numero = 0
        if ([int]::TryParse($respuesta, [ref]$numero) -and
            $numero -ge 1 -and $numero -le $Opciones.Count) {
            return $numero - 1
        }

        Write-Host 'Opción no válida.' -ForegroundColor Yellow
    }
}

# Limpieza de rutina de target: debug, temporales de rust-analyzer, restos
# sueltos en la raíz, carpetas de test de actualización y símbolos PDB.
# Conserva la caché de compilación release para que el siguiente build sea
# incremental.
function Limpiar-Target {
    $target = Join-Path $raiz 'target'
    if (-not (Test-Path -LiteralPath $target)) {
        return
    }

    Write-Host ''
    Write-Host '=== Limpieza de target (rutina) ===' -ForegroundColor Cyan

    foreach ($ruta in @(
        (Join-Path $target 'debug'),
        (Join-Path $target 'flycheck0'),
        (Join-Path $target 'appimage\AppDir'),
        (Join-Path $target 'appimage\retroly.desktop'),
        (Join-Path $target 'appimage\retroly.png')
    )) {
        if (Test-Path -LiteralPath $ruta) {
            Remove-Item -LiteralPath $ruta -Recurse -Force -ErrorAction SilentlyContinue
        }
    }

    Get-ChildItem -LiteralPath $target -File -Force -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -notin '.rustc_info.json', 'CACHEDIR.TAG' } |
        Remove-Item -Force -ErrorAction SilentlyContinue

    # Carpetas temporales que dejan las pruebas de actualización al usar `target` como temp.
    Get-ChildItem -LiteralPath $target -Directory -Filter 'retroly-prueba-actualizacion-*' -Force -ErrorAction SilentlyContinue |
        Remove-Item -Recurse -Force -ErrorAction SilentlyContinue

    if (Test-Path -LiteralPath $release) {
        Get-ChildItem -LiteralPath $release -Filter '*.pdb' -Recurse -File -Force -ErrorAction SilentlyContinue |
            Remove-Item -Force -ErrorAction SilentlyContinue
    }
}

function Limpiar-TargetMaxima {
    Write-Host ''
    Write-Host '=== Limpieza máxima de target (cargo clean) ===' -ForegroundColor Cyan
    Push-Location $raiz
    try {
        cargo clean
        if ($LASTEXITCODE -ne 0) {
            throw '`cargo clean` falló.'
        }
    } finally {
        Pop-Location
    }
}

function Compilar-Release {
    Write-Host ''
    Write-Host '=== cargo build --release ===' -ForegroundColor Cyan
    Push-Location $raiz
    try {
        cargo build --release
        if ($LASTEXITCODE -ne 0) {
            throw '`cargo build --release` falló.'
        }
    } finally {
        Pop-Location
    }

    if (-not (Test-Path -LiteralPath $exe)) {
        throw "No se generó '$exe'."
    }
}

# Huella barata del árbol fuente (rutas, mtime y tamaño). Se sondea en vez de
# usar FileSystemWatcher porque los editores guardan con renombrados atómicos y
# el watcher pierde eventos; el árbol es pequeño y el coste es despreciable.
function Obtener-HuellaFuente {
    $items = @()
    foreach ($carpeta in 'src', 'recursos') {
        $ruta = Join-Path $raiz $carpeta
        if (Test-Path -LiteralPath $ruta) {
            $items += Get-ChildItem -LiteralPath $ruta -Recurse -File -ErrorAction SilentlyContinue
        }
    }
    foreach ($archivo in 'Cargo.toml', 'build.rs') {
        $ruta = Join-Path $raiz $archivo
        if (Test-Path -LiteralPath $ruta) {
            $items += Get-Item -LiteralPath $ruta -ErrorAction SilentlyContinue
        }
    }
    return (($items | Sort-Object FullName | ForEach-Object {
        '{0}|{1}|{2}' -f $_.FullName, $_.LastWriteTimeUtc.Ticks, $_.Length
    }) -join "`n")
}

# Detección de agentes de OpenCode/Rune trabajando en este repo: consulta
# `GET /api/session/active` con el CLI de OpenCode y filtra por la carpeta de
# la sesión. Si no hay CLI disponible, avisa una vez y no frena el modo dev.
$script:CliOpenCode = $null
$script:CliOpenCodeBuscado = $false
$script:CliOpenCodeAvisado = $false
$script:CarpetasSesiones = @{}
$script:CarpetaRepo = [System.IO.Path]::GetFullPath($raiz).TrimEnd([char[]]@('\', '/'))

function Invocar-ApiOpenCode {
    param([Parameter(Mandatory = $true)][string]$Ruta)

    try {
        $salida = & $script:CliOpenCode api get $Ruta 2>$null
        if ($LASTEXITCODE -ne 0 -or -not $salida) { return $null }
        return (($salida -join "`n") | ConvertFrom-Json)
    } catch {
        return $null
    }
}

function Buscar-CliOpenCode {
    $candidatos = @()
    foreach ($proceso in @(Get-Process -Name 'opencode-cli' -ErrorAction SilentlyContinue)) {
        if ($proceso.Path) { $candidatos += $proceso.Path }
    }
    $enPath = Get-Command opencode -ErrorAction SilentlyContinue
    if ($enPath -and $enPath.Source) { $candidatos += $enPath.Source }
    $baseRune = Join-Path $env:APPDATA 'rune-opencode.stable\cli'
    if (Test-Path -LiteralPath $baseRune) {
        $candidatos += @(Get-ChildItem -LiteralPath $baseRune -Recurse -Filter 'opencode-cli.exe' -ErrorAction SilentlyContinue |
            Sort-Object FullName -Descending | ForEach-Object { $_.FullName })
    }

    foreach ($candidato in ($candidatos | Select-Object -Unique)) {
        if (-not (Test-Path -LiteralPath $candidato)) { continue }
        try {
            $prueba = & $candidato api get /api/session/active 2>$null
            if ($LASTEXITCODE -eq 0 -and $prueba) { return $candidato }
        } catch { }
    }
    return $null
}

# Devuelve los IDs de sesiones activas cuya carpeta es este repo (incluye subagentes).
function Obtener-AgentesActivos {
    if (-not $script:CliOpenCode) {
        if (-not $script:CliOpenCodeBuscado) {
            $script:CliOpenCodeBuscado = $true
            $script:CliOpenCode = Buscar-CliOpenCode
        }
        if (-not $script:CliOpenCode) {
            if (-not $script:CliOpenCodeAvisado) {
                $script:CliOpenCodeAvisado = $true
                Write-Host 'aviso: no encuentro la API de OpenCode; el modo dev no esperará a los agentes.' -ForegroundColor Yellow
            }
            return @()
        }
    }

    $respuesta = Invocar-ApiOpenCode -Ruta '/api/session/active'
    if (-not $respuesta -or -not $respuesta.data) { return @() }

    $ids = @($respuesta.data.PSObject.Properties | ForEach-Object { $_.Name })
    foreach ($clave in @($script:CarpetasSesiones.Keys)) {
        if ($ids -notcontains $clave) { $script:CarpetasSesiones.Remove($clave) }
    }

    $activos = @()
    foreach ($id in $ids) {
        $carpeta = $script:CarpetasSesiones[$id]
        if (-not $carpeta) {
            $sesion = Invocar-ApiOpenCode -Ruta "/api/session/$id"
            if (-not $sesion -or -not $sesion.data -or -not $sesion.data.location) { continue }
            $carpeta = [System.IO.Path]::GetFullPath([string]$sesion.data.location.directory).TrimEnd([char[]]@('\', '/'))
            $script:CarpetasSesiones[$id] = $carpeta
        }
        if ($carpeta -ieq $script:CarpetaRepo) { $activos += $id }
    }
    return $activos
}

# Un `target\` compilado desde un sandbox de baja integridad (Codex u otro)
# hereda la etiqueta Low: el `.exe` arranca en integridad baja y la app no
# puede escribir en %APPDATA%/%LOCALAPPDATA% ni en HKCU (ver AGENTS.md).
# Se detecta y se sube a nivel medio con `icacls`; si la terminal actual
# también es de baja integridad no se puede y se avisa.
function Testar-IntegridadBaja {
    param([Parameter(Mandatory = $true)][string]$Ruta)

    if (-not (Test-Path -LiteralPath $Ruta)) { return $false }
    try {
        $salida = (& icacls.exe $Ruta 2>$null) -join "`n"
        return ($salida -match '(?i)obligatorio bajo|low mandatory level')
    } catch {
        return $false
    }
}

function Reparar-IntegridadTarget {
    $target = Join-Path $raiz 'target'
    $exeDebug = Join-Path $target 'debug\Retroly.exe'
    if (-not (Testar-IntegridadBaja $target) -and -not (Testar-IntegridadBaja $exeDebug)) {
        return $true
    }

    Write-Host 'Integridad baja detectada en target; pasando a nivel medio…' -ForegroundColor Yellow
    # Sin /T: basta con las carpetas que crean ficheros nuevos y el .exe; el
    # resto de artefactos no afecta a la integridad del proceso.
    if (Test-Path -LiteralPath $target) {
        & icacls.exe $target /setintegritylevel '(OI)(CI)M' | Out-Null
    }
    $debugDir = Join-Path $target 'debug'
    if (Test-Path -LiteralPath $debugDir) {
        & icacls.exe $debugDir /setintegritylevel '(OI)(CI)M' | Out-Null
    }
    if (Test-Path -LiteralPath $exeDebug) {
        & icacls.exe $exeDebug /setintegritylevel M | Out-Null
    }
    if (-not (Testar-IntegridadBaja $target) -and -not (Testar-IntegridadBaja $exeDebug)) {
        Write-Host 'Integridad de target reparada.' -ForegroundColor Green
        return $true
    }

    Write-Host 'No pude subir la integridad de target (terminal en sandbox o sin permisos).' -ForegroundColor Red
    Write-Host 'Ejecuta esto en una terminal normal y vuelve a lanzar el modo dev:' -ForegroundColor Red
    Write-Host '  icacls . /setintegritylevel ''(OI)(CI)M'' /T /C /Q' -ForegroundColor Red
    return $false
}

# Compila en debug y relanza la app al guardar. La instancia anterior se cierra
# antes de compilar porque Windows bloquea el .exe en ejecución al enlazar.
# Si hay agentes de OpenCode trabajando en este repo, espera a que terminen
# todos: no compila ni relanza mientras tanto y la previa sigue abierta.
function Iniciar-Desarrollo {
    $exeDebug = Join-Path $raiz 'target\debug\Retroly.exe'
    $proceso = $null
    $huellaCompilada = ''
    $esperandoAgentes = $false
    $lanzarPendiente = $false

    Write-Host '=== Modo dev: recompila y relanza al guardar (Ctrl+C para salir) ===' -ForegroundColor Cyan
    [void](Reparar-IntegridadTarget)

    try {
        while ($true) {
            $huella = Obtener-HuellaFuente
            $hayCambios = ($huella -ne $huellaCompilada)
            if (-not $hayCambios -and -not $lanzarPendiente) {
                Start-Sleep -Milliseconds 300
                continue
            }

            if ($hayCambios) {
                # Espera a que se asienten los guardados (formateadores, varios archivos).
                do {
                    Start-Sleep -Milliseconds 250
                    $nueva = Obtener-HuellaFuente
                    if ($nueva -eq $huella) { break }
                    $huella = $nueva
                } while ($true)
            }

            $activos = @(Obtener-AgentesActivos)
            if ($activos.Count -gt 0) {
                if (-not $esperandoAgentes) {
                    $esperandoAgentes = $true
                    if ($lanzarPendiente) {
                        Write-Host ("Agente(s) trabajando ({0}); compilación lista, espero a que terminen para abrir la previa." -f $activos.Count) -ForegroundColor Yellow
                    } else {
                        Write-Host ("Agente(s) trabajando ({0}); espero a que terminen para compilar y relanzar." -f $activos.Count) -ForegroundColor Yellow
                    }
                }
                Start-Sleep -Milliseconds 1500
                continue
            }
            if ($esperandoAgentes) {
                $esperandoAgentes = $false
                Write-Host 'Sin agentes trabajando; continúo.' -ForegroundColor Cyan
            }

            if ($hayCambios) {
                if ($proceso) {
                    try {
                        $proceso.Refresh()
                        if (-not $proceso.HasExited) {
                            $proceso.Kill()
                            $proceso.WaitForExit(5000) | Out-Null
                        }
                    } catch { }
                    $proceso = $null
                }

                # Otra compilación en marcha (cargo check/test de un agente) puede tener el lock de target.
                $esperandoCargo = $false
                while (Get-Process -Name 'cargo', 'rustc' -ErrorAction SilentlyContinue) {
                    if (-not $esperandoCargo) {
                        $esperandoCargo = $true
                        Write-Host 'Hay cargo/rustc en marcha; espero a que termine.' -ForegroundColor Yellow
                    }
                    Start-Sleep -Milliseconds 500
                }

                Push-Location $raiz
                try {
                    cargo build
                    $ok = ($LASTEXITCODE -eq 0)
                } finally {
                    Pop-Location
                }

                $huellaCompilada = $huella
                if ($ok -and (Test-Path -LiteralPath $exeDebug) -and (Reparar-IntegridadTarget)) {
                    $lanzarPendiente = $true
                } else {
                    $lanzarPendiente = $false
                    if (-not $ok) {
                        Write-Host 'La compilación falló; se reintentará al guardar.' -ForegroundColor Yellow
                    } else {
                        Write-Host 'No lanzo la previa: el .exe quedó con integridad baja; corrige permisos y guarda de nuevo.' -ForegroundColor Red
                    }
                }
            }

            if ($lanzarPendiente) {
                # Un agente pudo empezar durante el build: no se abre la previa hasta que terminen.
                $activos = @(Obtener-AgentesActivos)
                if ($activos.Count -gt 0) {
                    $esperandoAgentes = $true
                    Write-Host ("Agente(s) trabajando ({0}); compilación lista, espero a que terminen para abrir la previa." -f $activos.Count) -ForegroundColor Yellow
                    Start-Sleep -Milliseconds 1500
                    continue
                }
                $proceso = Start-Process -FilePath $exeDebug -WorkingDirectory $raiz -PassThru
                Write-Host ("Retroly lanzado (PID {0}). Guarda un archivo para reconstruir." -f $proceso.Id) -ForegroundColor Green
                $lanzarPendiente = $false
            }
        }
    } finally {
        if ($proceso) {
            try {
                $proceso.Refresh()
                if (-not $proceso.HasExited) { $proceso.Kill() }
            } catch { }
        }
        Write-Host ''
        Write-Host 'Modo dev detenido.'
    }
}

function Normalizar-Version {
    param([Parameter(Mandatory = $true)][string]$Valor)

    $partes = $Valor.Trim().Split('.')
    if ($partes.Count -lt 1 -or $partes.Count -gt 4) {
        throw "Versión no válida: '$Valor'. Usa x.y.z.0 (de uno a cuatro números)."
    }

    $numeros = @()
    foreach ($parte in $partes) {
        $numero = 0
        if (-not [int]::TryParse($parte, [ref]$numero) -or
            $numero -lt 0 -or $numero -gt 65535) {
            throw "Versión no válida: '$Valor'. Cada número debe estar entre 0 y 65535."
        }
        $numeros += $numero
    }

    while ($numeros.Count -lt 4) { $numeros += 0 }
    return ($numeros -join '.')
}

function Leer-Texto {
    param([Parameter(Mandatory = $true)][string]$Ruta)

    if (-not (Test-Path -LiteralPath $Ruta)) {
        throw "No se encontró el archivo: $Ruta"
    }
    return [System.IO.File]::ReadAllText($Ruta)
}

function Escribir-Texto {
    param(
        [Parameter(Mandatory = $true)][string]$Ruta,
        [Parameter(Mandatory = $true)][string]$Texto
    )
    [System.IO.File]::WriteAllText($Ruta, $Texto, $utf8SinBom)
}

function Subir-Version {
    param([string]$VersionDestino = '')

    $rutaCargo = Join-Path $raiz 'Cargo.toml'
    $rutaLock = Join-Path $raiz 'Cargo.lock'
    $rutaManifiesto = Join-Path $raiz 'msix\Package.appxmanifest'

    # Versión semver de Cargo: A.B.C
    $textoCargo = Leer-Texto $rutaCargo
    $coincidenciaCargo = [regex]::Match($textoCargo, '(?m)^version\s*=\s*"(\d+)\.(\d+)\.(\d+)"')
    if (-not $coincidenciaCargo.Success) {
        throw 'No se pudo leer la versión de Cargo.toml.'
    }

    $actual = @(
        [int]$coincidenciaCargo.Groups[1].Value,
        [int]$coincidenciaCargo.Groups[2].Value,
        [int]$coincidenciaCargo.Groups[3].Value,
        0
    )

    # La cuarta componente solo vive en el manifiesto MSIX.
    $textoManifiesto = Leer-Texto $rutaManifiesto
    $coincidenciaManifiesto = [regex]::Match($textoManifiesto, '<Identity\b[\s\S]*?\bVersion="(\d+)\.(\d+)\.(\d+)\.(\d+)"')
    if ($coincidenciaManifiesto.Success) {
        $manifiesto = @(
            [int]$coincidenciaManifiesto.Groups[1].Value,
            [int]$coincidenciaManifiesto.Groups[2].Value,
            [int]$coincidenciaManifiesto.Groups[3].Value,
            [int]$coincidenciaManifiesto.Groups[4].Value
        )
        if (($manifiesto[0..2] -join '.') -ne ($actual[0..2] -join '.')) {
            Write-Warning ('El manifiesto MSIX ({0}) y Cargo.toml ({1}) no coinciden en los tres primeros componentes.' -f ($manifiesto -join '.'), ($actual[0..2] -join '.'))
        }
        else {
            $actual[3] = $manifiesto[3]
        }
    }
    else {
        Write-Warning 'No se pudo leer la versión del manifiesto MSIX; se usará 0 como último componente.'
    }

    # Sin argumento se pregunta la versión; Enter deja la subida por defecto.
    $entrada = $VersionDestino.Trim()
    if ($entrada -eq '') {
        $pregunta = '  ¿A qué versión quieres pasar? (versión actual {0}; Enter para subir versión o escribe la nueva)' -f ($actual -join '.')
        $entrada = (Read-Host $pregunta).Trim()
    }

    if ($entrada -ne '') {
        $limpia = $entrada
        if ($limpia.StartsWith('v') -or $limpia.StartsWith('V')) {
            $limpia = $limpia.Substring(1)
        }
        if ($limpia -notmatch '^\d+(\.\d+){1,3}$') {
            Write-Host ("Versión no válida: '{0}'. Usa de dos a cuatro números separados por puntos, por ejemplo 0.3.0." -f $entrada)
            exit 1
        }
        $nueva = @($limpia.Split('.') | ForEach-Object { [int]$_ })
        while ($nueva.Count -lt 4) {
            $nueva += 0
        }
        foreach ($componente in $nueva) {
            if ($componente -lt 0 -or $componente -gt 65535) {
                Write-Host ("Componente fuera de rango (0-65535): {0}" -f $componente)
                exit 1
            }
        }
    }
    else {
        $a = $actual[0]
        $b = $actual[1]
        $c = $actual[2] + 1
        if ($c -gt 9) {
            $c = 0
            $b++
            if ($b -gt 9) {
                $b = 0
                $a++
            }
        }
        $nueva = @($a, $b, $c, 0)
    }

    $semverNueva = $nueva[0..2] -join '.'
    $completaNueva = $nueva -join '.'

    if (($nueva -join '.') -eq ($actual -join '.')) {
        Write-Host ('Ya está en la versión {0}; no hay nada que cambiar.' -f $completaNueva)
        return
    }

    Write-Host ''
    Write-Host ('  Versión actual: {0}' -f ($actual -join '.'))
    Write-Host ('  Versión nueva:  {0}' -f $completaNueva)
    Write-Host ''
    Write-Host '  Se modificarán:'
    Write-Host ('    Cargo.toml                  version = "{0}"' -f $semverNueva)
    Write-Host ('    Cargo.lock                  Retroly {0}' -f $semverNueva)
    Write-Host ('    msix\Package.appxmanifest   Version="{0}"' -f $completaNueva)
    Write-Host ''

    $respuesta = Read-Host '  ¿Aplicar los cambios? [s/N]'
    if ($respuesta -notmatch '^(s|si|sí|y|yes)$') {
        Write-Host 'Cancelado: no se modificó ningún archivo.'
        return
    }

    # Cada archivo, en su formato. Solo la primera coincidencia de cada patrón.
    $regexCargo = [regex]::new('(?m)^(version\s*=\s*")[^"]+(")')
    $regexManifiesto = [regex]::new('(<Identity\b[\s\S]*?\bVersion=")[^"]+(")')
    $regexLock = [regex]::new('(?m)(name = "Retroly"\r?\nversion = ")[^"]+(")')

    # `${1}` y `${2}` evitan que `$1` se pegue a un dígito de la versión
    # (por ejemplo, que `$1` + `0.2.1` se lea como el grupo `$10`).
    $sustitucionSemver = '${1}' + $semverNueva + '${2}'
    $sustitucionCompleta = '${1}' + $completaNueva + '${2}'

    $cargoNuevo = $regexCargo.Replace($textoCargo, $sustitucionSemver, 1)
    $manifiestoNuevo = $regexManifiesto.Replace($textoManifiesto, $sustitucionCompleta, 1)

    $lockNuevo = $null
    if (Test-Path -LiteralPath $rutaLock) {
        $textoLock = Leer-Texto $rutaLock
        $lockNuevo = $regexLock.Replace($textoLock, $sustitucionSemver, 1)
        if ($lockNuevo -eq $textoLock) {
            throw 'No se pudo actualizar la versión del paquete Retroly en Cargo.lock.'
        }
    }
    else {
        Write-Warning 'No existe Cargo.lock; se omitió (cargo lo regenerará).'
    }

    if ($cargoNuevo -eq $textoCargo) {
        throw 'No se pudo actualizar la versión de Cargo.toml.'
    }
    if ($manifiestoNuevo -eq $textoManifiesto) {
        throw 'No se pudo actualizar la versión del manifiesto MSIX.'
    }

    Escribir-Texto $rutaCargo $cargoNuevo
    Escribir-Texto $rutaManifiesto $manifiestoNuevo
    if ($null -ne $lockNuevo) {
        Escribir-Texto $rutaLock $lockNuevo
    }

    Write-Host ''
    Write-Host ('Hecho: versión {0} aplicada.' -f $completaNueva)
}

# Comillas simples de bash; una comilla interna se cierra, se escapa y se
# reabre ('\'').
function Convertir-RutaBash([string]$Ruta) {
    return "'" + ($Ruta -replace "'", "'\''") + "'"
}

# ~ no se expande dentro de comillas simples, así que se deja $HOME fuera.
function Convertir-DestinoBash([string]$Ruta) {
    if ($Ruta -eq '~') {
        return '"$HOME"'
    }
    if ($Ruta.StartsWith('~/') -or $Ruta.StartsWith('~\')) {
        return '"$HOME"/' + (Convertir-RutaBash $Ruta.Substring(2))
    }
    return Convertir-RutaBash $Ruta
}

function Comprobar-DistroWsl {
    param([Parameter(Mandatory = $true)][string]$Distro)

    if (-not (Get-Command wsl.exe -ErrorAction SilentlyContinue)) {
        throw 'No se encontró wsl.exe. Instala WSL 2 con: wsl --install -d Ubuntu'
    }

    # `wsl -l -q` puede devolver UTF-16 con bytes nulos: se limpian antes de comparar.
    $salida = (& wsl.exe -l -q 2>$null) -join "`n"
    $distros = $salida -replace "`0", '' -split "`r?`n" |
        ForEach-Object { $_.Trim() } |
        Where-Object { $_ }
    if ($distros -notcontains $Distro) {
        throw ("No existe la distribución '{0}'. Disponibles: {1}." -f $Distro, ($distros -join ', '))
    }
}

# Ejecuta la limpieza de scripts/linux.sh en el destino ya sincronizado de WSL.
function Limpiar-Wsl {
    param(
        [Parameter(Mandatory = $true)][string]$Distro,
        [Parameter(Mandatory = $true)][string]$Destino,
        [ValidateSet('rutina', 'maxima')]
        [string]$Limpieza = 'rutina'
    )

    Comprobar-DistroWsl -Distro $Distro
    $destinoBash = Convertir-DestinoBash $Destino

    Write-Host ''
    Write-Host ('=== Limpieza en {0} ({1}): {2} ===' -f $Distro, $Destino, $Limpieza) -ForegroundColor Cyan
    & wsl.exe -d $Distro -- bash -lc "cd $destinoBash && bash scripts/linux.sh wsl limpiar $Limpieza"
    $estado = $LASTEXITCODE
    if ($estado -ne 0) {
        throw ("Falló la limpieza en WSL (código {0}). Comprueba que el destino existe y está sincronizado con -Modo wsl." -f $estado)
    }
}

# Sincroniza el árbol de trabajo al sistema de archivos de WSL (ext4) y,
# según la acción, compila/ejecuta con scripts/linux.sh dentro de WSL.
function Sincronizar-Wsl {
    param(
        [Parameter(Mandatory = $true)][string]$Distro,
        [Parameter(Mandatory = $true)][string]$Destino,
        [ValidateSet('release', 'debug', 'check', 'ninguno')]
        [string]$ModoWsl = 'release',
        [switch]$SinBorrar
    )

    Comprobar-DistroWsl -Distro $Distro

    & wsl.exe -d $Distro -- bash -lc 'command -v rsync >/dev/null 2>&1'
    if ($LASTEXITCODE -ne 0) {
        throw ("Falta rsync en '{0}'. Instálalo con: wsl -d {0} -- sudo apt install -y rsync" -f $Distro)
    }

    # wsl.exe se come las barras invertidas al pasar argumentos: se usa la ruta con
    # barras normales, que wslpath también entiende.
    $rutaWindows = $raiz -replace '\\', '/'
    $salida = (& wsl.exe -d $Distro -- wslpath -a $rutaWindows | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($salida)) {
        throw ("No se pudo convertir '{0}' a una ruta de WSL." -f $raiz)
    }
    $origenWsl = $salida

    $destinoBash = Convertir-DestinoBash $Destino
    $origenBash = Convertir-RutaBash $origenWsl

    $opcionesRsync = '--exclude target/ --exclude datos/ --exclude cache/ --exclude privado/'
    if (-not $SinBorrar) {
        $opcionesRsync = '--delete ' + $opcionesRsync
    }

    $partes = @(
        "mkdir -p $destinoBash"
        "rsync -a $opcionesRsync $origenBash/ $destinoBash/"
        # Los editores de Windows pueden guardar .sh con CRLF; bash lo rechaza.
        "find $destinoBash/scripts -name '*.sh' -exec sed -i 's/\r`$//' {} +"
    )

    switch ($ModoWsl) {
        'release' { $partes += "cd $destinoBash && bash scripts/linux.sh wsl compilar" }
        'debug' { $partes += "cd $destinoBash && bash scripts/linux.sh wsl compilar --debug" }
        'check' { $partes += "cd $destinoBash && bash scripts/linux.sh wsl check" }
        'ninguno' { }
    }

    Write-Host ''
    Write-Host ('Sincronizando {0}' -f $raiz)
    Write-Host ('           -> {0}:{1}' -f $Distro, $Destino)
    if ($ModoWsl -ne 'ninguno') {
        Write-Host ('Compilando:   {0}' -f $ModoWsl)
    }
    Write-Host ''

    & wsl.exe -d $Distro -- bash -lc ($partes -join ' && ')
    $estado = $LASTEXITCODE
    if ($estado -ne 0) {
        Write-Host ''
        Write-Host ('Falló el comando en WSL (código {0}).' -f $estado) -ForegroundColor Red
        exit $estado
    }

    if ($ModoWsl -eq 'release' -or $ModoWsl -eq 'debug') {
        Write-Host ''
        Write-Host ('Binario en WSL: {0}/target/{1}/Retroly' -f $Destino, $ModoWsl)
        Write-Host ('Ejecutar:       wsl -d {0} -- bash -lc ''cd {1} && bash scripts/linux.sh wsl run''' -f $Distro, $Destino)
    }
}

# Quita el archivo `nul` que crean las redirecciones `2>nul` en shells que no
# interpretan el dispositivo nulo de Windows; es un nombre reservado y se borra
# con la ruta extendida `\\?\`.
function Quitar-ArchivosNulos {
    $ruta = '\\?\' + (Join-Path $raiz 'nul')

    if (-not [System.IO.File]::Exists($ruta)) {
        Write-Output "No hay archivo 'nul' que borrar."
        return
    }

    $bytes = [System.IO.File]::ReadAllBytes($ruta)
    if ($bytes.Length -gt 0) {
        Write-Output ("Contenido ({0} bytes):" -f $bytes.Length)
        Write-Output ([System.Text.Encoding]::UTF8.GetString($bytes))
    }

    [System.IO.File]::Delete($ruta)
    Write-Output "Eliminado."
}

function Obtener-CertificadoLocal {
    Get-ChildItem Cert:\CurrentUser\My |
        Where-Object { $_.Subject -eq $Sujeto } |
        Sort-Object NotAfter -Descending |
        Select-Object -First 1
}

# Firma Authenticode del .exe: crea (o reutiliza) un certificado
# autofirmado, lo marca como de confianza en ESTE equipo y firma el archivo. No
# acredita la aplicación ante SmartScreen en otros equipos.
function Firmar-Archivo {
    param([Parameter(Mandatory = $true)][string]$Ruta)

    $certificado = Obtener-CertificadoLocal
    if (-not $certificado) {
        $certificado = New-SelfSignedCertificate `
            -Type CodeSigningCert `
            -Subject $Sujeto `
            -FriendlyName 'Retroly (autofirmado, solo este equipo)' `
            -KeyExportPolicy Exportable `
            -NotAfter (Get-Date).AddYears(10) `
            -CertStoreLocation Cert:\CurrentUser\My

        Write-Host "Certificado creado: $($certificado.Thumbprint)"
    }

    $cer = Join-Path ([System.IO.Path]::GetTempPath()) 'Retroly-autofirmado.cer'
    Export-Certificate -Cert $certificado -FilePath $cer -Force | Out-Null

    foreach ($almacen in 'Root', 'TrustedPublisher') {
        $yaEsta = Get-ChildItem "Cert:\CurrentUser\$almacen" |
            Where-Object { $_.Thumbprint -eq $certificado.Thumbprint }

        if ($yaEsta) {
            continue
        }

        Write-Host "Añadiendo el certificado a $almacen..."
        Import-Certificate -FilePath $cer -CertStoreLocation "Cert:\CurrentUser\$almacen" -ErrorAction Stop | Out-Null
    }

    Remove-Item -LiteralPath $cer -Force -ErrorAction SilentlyContinue

    $parametros = @{
        FilePath      = $Ruta
        Certificate   = $certificado
        HashAlgorithm = 'SHA256'
        TimestampServer = 'http://timestamp.digicert.com'
    }

    Write-Host "Firmando $Ruta ..."
    try {
        $firma = Set-AuthenticodeSignature @parametros
    } catch {
        Write-Warning "El servidor de sellado no respondió ($($_.Exception.Message)); se firma sin sello."
        $parametros.Remove('TimestampServer')
        $firma = Set-AuthenticodeSignature @parametros
    }

    if ($firma.Status -ne 'Valid') {
        throw "Firma no válida: $($firma.Status) — $($firma.StatusMessage)"
    }

    Write-Host 'Firma válida.'
    Write-Host "  Firmante: $($firma.SignerCertificate.Subject)"
    Write-Host "  Huella:   $($firma.SignerCertificate.Thumbprint)"
}

# `winapp` crea el PRI con la plantilla por defecto de `makepri`, que incluye
# <packaging><autoResourcePackage qualifier="Scale"/>...</packaging>. Eso divide
# los recursos en resources.scale-125.pri, resources.scale-150.pri, etc. En un
# MSIX único (no un paquete de recursos) el taskbar resuelve el icono a través de
# esos PRI parciales, que no contienen las variantes targetsize _altform-unplated
# ni _altform-lightunplated: cae al icono plated y pinta el BackgroundColor del
# manifiesto detrás (un cuadrado negro). El menú Inicio y las demás superficies
# sí encuentran las variantes en resources.pri, por eso allí se ven bien.
#
# Se genera un único resources.pri sin autoResourcePackage y se empaqueta con
# `--skip-pri` para que `winapp` no lo sustituya. Ver documentado §1.17.
function Buscar-Makepri {
    $candidatos = @()
    foreach ($base in @(${env:ProgramFiles(x86)}, $env:ProgramFiles)) {
        if (-not $base) { continue }
        $kits = Join-Path $base 'Windows Kits\10\bin'
        if (Test-Path -LiteralPath $kits) {
            $candidatos += Get-ChildItem -LiteralPath $kits -Recurse -Filter 'makepri.exe' -ErrorAction SilentlyContinue |
                Where-Object { $_.FullName -match '\\x64\\' }
        }
    }

    $makepri = $candidatos | Sort-Object FullName -Descending | Select-Object -First 1
    if (-not $makepri) {
        throw 'No se encontró makepri.exe (Windows SDK). Instala el SDK y vuelve a intentarlo.'
    }

    return $makepri.FullName
}

function Generar-Pri {
    param([Parameter(Mandatory = $true)][string]$Contenido)

    $makepri = Buscar-Makepri
    $config = Join-Path $Contenido 'priconfig.xml'
    $resfiles = Join-Path $Contenido 'pri.resfiles'
    $pri = Join-Path $Contenido 'resources.pri'

    # Solo los PNG: son los únicos recursos que resuelve el shell (iconos, tiles
    # y logos). El resto del contenido no necesita índice de recursos.
    $rutas = Get-ChildItem -LiteralPath $Contenido -Recurse -Filter '*.png' |
        ForEach-Object { $_.FullName.Substring($Contenido.Length + 1) }
    [System.IO.File]::WriteAllLines($resfiles, $rutas)

    # Sin <packaging>: un único resources.pri con todos los candidatos (escala,
    # targetsize y alternate form) en vez de PRI separados por escala.
    $xml = @'
<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<resources targetOsVersion="10.0.0" majorVersion="1">
  <index root="\" startIndexAt=".\pri.resfiles">
    <default>
      <qualifier name="Language" value="en-US" />
      <qualifier name="scale" value="100" />
      <qualifier name="Contrast" value="standard" />
      <qualifier name="HomeRegion" value="001" />
      <qualifier name="TargetSize" value="256" />
      <qualifier name="LayoutDirection" value="LTR" />
      <qualifier name="Theme" value="dark" />
      <qualifier name="AlternateForm" value="" />
      <qualifier name="DXFeatureLevel" value="DX9" />
      <qualifier name="Configuration" value="" />
      <qualifier name="DeviceFamily" value="Universal" />
      <qualifier name="Custom" value="" />
    </default>
    <indexer-config type="folder" foldernameAsQualifier="true" filenameAsQualifier="true" qualifierDelimiter="." />
    <indexer-config type="resw" convertDotsToSlashes="true" initialPath="" />
    <indexer-config type="resjson" initialPath="" />
    <indexer-config type="PRI" />
    <indexer-config type="resfiles" qualifierDelimiter="." />
  </index>
</resources>
'@
    [System.IO.File]::WriteAllText($config, $xml, (New-Object System.Text.UTF8Encoding($false)))

    & $makepri new /pr $Contenido /cf $config /of $pri /o
    if ($LASTEXITCODE -ne 0) {
        throw '`makepri new` falló.'
    }

    # Los archivos de trabajo no forman parte del paquete.
    Remove-Item -LiteralPath $config, $resfiles -Force -ErrorAction SilentlyContinue
    Get-ChildItem -LiteralPath $Contenido -Filter '*.pri' |
        Where-Object { $_.Name -ne 'resources.pri' } |
        Remove-Item -Force -ErrorAction SilentlyContinue
}

function Empaquetar-Msix {
    if (-not (Get-Command winapp -ErrorAction SilentlyContinue)) {
        throw 'No se encontró `winapp`. Instálalo con: winget install Microsoft.WinAppCli'
    }
    if (-not (Test-Path -LiteralPath $manifiesto)) {
        throw "No existe '$manifiesto'."
    }

    # Identidad tal como quedará en el paquete. Debe coincidir con el Partner Center.
    [xml]$doc = Get-Content -LiteralPath $manifiesto -Raw -Encoding UTF8
    $nombre = $doc.Package.Identity.Name
    $editor = $doc.Package.Identity.Publisher
    $mostrado = $doc.Package.Properties.PublisherDisplayName
    $versionPaquete = Normalizar-Version $(if ($Version) { $Version } else { $doc.Package.Identity.Version })

    Write-Host ''
    Write-Host 'Identidad del manifiesto:'
    Write-Host "  Identity Name:        $nombre"
    Write-Host "  Identity Publisher:   $editor"
    Write-Host "  PublisherDisplayName: $mostrado"
    Write-Host "  Identity Version:     $versionPaquete"
    Write-Host 'Comprueba que coinciden con el Partner Center antes de subir el paquete.'

    # `winapp pack` recibe un directorio autocontenido: se prepara uno temporal
    # dentro de `target\release` y se borra al terminar.
    $contenido = Join-Path $release 'msix_contenido'
    if (Test-Path -LiteralPath $contenido) {
        Remove-Item -LiteralPath $contenido -Recurse -Force
    }
    New-Item -ItemType Directory -Force -Path $contenido | Out-Null
    Copy-Item -LiteralPath $exe -Destination (Join-Path $contenido 'Retroly.exe') -Force

    # `winapp` no arrastra los iconos cuando el manifiesto está fuera del
    # contenido: hay que copiarlos al layout del paquete con la misma ruta que
    # usa el manifiesto.
    foreach ($carpetaIconos in 'app_icono', 'doctipo') {
        $origenIconos = Join-Path $raiz "msix\$carpetaIconos"
        if (-not (Test-Path -LiteralPath $origenIconos)) {
            throw "No existe '$origenIconos'."
        }
        Copy-Item -LiteralPath $origenIconos -Destination (Join-Path $contenido $carpetaIconos) -Recurse -Force
    }

    # El binario distribuido debe ir junto con la licencia y las atribuciones.
    foreach ($archivo in 'LICENSE', 'NOTICE', 'LICENCIA_TERCEROS.md') {
        $origen = Join-Path $raiz $archivo
        if (-not (Test-Path -LiteralPath $origen)) {
            throw "No existe '$origen'."
        }
        Copy-Item -LiteralPath $origen -Destination (Join-Path $contenido $archivo) -Force
    }

    # `winapp` no permite fijar la versión al empaquetar: se escribe una copia
    # del manifiesto dentro del contenido con la versión efectiva.
    $doc.Package.Identity.Version = $versionPaquete
    $manifiestoEmpaquetado = Join-Path $contenido 'AppxManifest.xml'
    $doc.Save($manifiestoEmpaquetado)

    # PRI propio: un solo archivo con todas las variantes (ver Buscar-Makepri).
    Generar-Pri -Contenido $contenido

    try {
        if ($Firma -eq 'firmar') {
            New-Item -ItemType Directory -Force -Path (Split-Path -Parent $certificadoMsix) | Out-Null
            & winapp cert generate --manifest $manifiestoEmpaquetado --output $certificadoMsix --if-exists skip
            if ($LASTEXITCODE -ne 0) {
                throw '`winapp cert generate` falló.'
            }

            $destino = Join-Path $release ("Retroly_{0}_{1}_firmado.msix" -f $versionPaquete, $Arch)
            Remove-Item -LiteralPath $destino -Force -ErrorAction SilentlyContinue

            & winapp pack $contenido --manifest $manifiestoEmpaquetado --exe Retroly.exe --skip-pri --cert $certificadoMsix --output $destino
            if ($LASTEXITCODE -ne 0) {
                throw '`winapp pack` falló.'
            }

            Write-Host ''
            Write-Host "MSIX firmado para probar en local: $destino" -ForegroundColor Green
            Write-Host 'Instala antes el certificado (una vez, como administrador):'
            Write-Host "  winapp cert install `"$certificadoMsix`""
            Write-Host 'Y después el paquete:'
            Write-Host "  Add-AppxPackage `"$destino`""
        } else {
            $destino = Join-Path $release ("Retroly_{0}_{1}.msix" -f $versionPaquete, $Arch)
            Remove-Item -LiteralPath $destino -Force -ErrorAction SilentlyContinue

            & winapp pack $contenido --manifest $manifiestoEmpaquetado --exe Retroly.exe --skip-pri --no-sign --output $destino
            if ($LASTEXITCODE -ne 0) {
                throw '`winapp pack` falló.'
            }

            Write-Host ''
            Write-Host "MSIX sin firmar para la Store: $destino" -ForegroundColor Green
            Write-Host 'Súbelo al Partner Center tal cual: Microsoft lo firma al publicar.'
        }
    } finally {
        Remove-Item -LiteralPath $contenido -Recurse -Force -ErrorAction SilentlyContinue
    }
}

if (-not $Modo) {
    $indice = Preguntar-Opcion '¿Qué desea hacer?' @(
        'Release local (Retroly.exe)',
        'MSIX para la Microsoft Store',
        'Subir versión',
        'Sincronizar con WSL',
        'Crear instalador .exe',
        'Quitar archivos nulos',
        'Hacer limpieza',
        'Modo dev (recompilar y relanzar al guardar)'
    )
    $Modo = @('local', 'msix', 'version', 'wsl', 'instalador', 'nul', 'limpiar', 'dev')[$indice]
}

if ($Modo -eq 'version') {
    Subir-Version -VersionDestino $Version
    return
}

if ($Modo -eq 'wsl') {
    Sincronizar-Wsl -Distro $Distro -Destino $Destino -ModoWsl $ModoWsl -SinBorrar:$SinBorrar
    return
}

if ($Modo -eq 'nul') {
    Quitar-ArchivosNulos
    return
}

if ($Modo -eq 'limpiar') {
    if (-not $Limpieza) {
        $indice = Preguntar-Opcion '¿Qué limpieza quieres hacer?' @(
            'Rutina (debug, temporales, carpetas de prueba de actualización, restos sueltos y PDB; conserva la caché release)',
            'Máxima (cargo clean: borra todo target\)'
        )
        $Limpieza = @('rutina', 'maxima')[$indice]
    }
    if (-not $Donde) {
        $indice = Preguntar-Opcion '¿Dónde quieres limpiar?' @(
            'Windows (target\ de este equipo)',
            'Linux/WSL (destino sincronizado)',
            'Ambos'
        )
        $Donde = @('windows', 'wsl', 'ambos')[$indice]
    }
    if ($Donde -ne 'wsl') {
        if ($Limpieza -eq 'maxima') {
            Limpiar-TargetMaxima
        } else {
            Limpiar-Target
        }
    }
    if ($Donde -ne 'windows') {
        Limpiar-Wsl -Distro $Distro -Destino $Destino -Limpieza $Limpieza
    }
    return
}

if ($Modo -eq 'dev') {
    Iniciar-Desarrollo
    return
}

if (-not $Firma) {
    $indice = Preguntar-Opcion '¿Desea firmarlo localmente?' @(
        'Firmar',
        'No firmar'
    )
    $Firma = @('firmar', 'sinfirmar')[$indice]
}

Compilar-Release

switch ($Modo) {
    'local' {
        if ($Firma -eq 'firmar') {
            Firmar-Archivo -Ruta $exe
            Write-Host ''
            Write-Host "Release local firmado: $exe" -ForegroundColor Green
            Write-Host 'Recuerda repetir la firma después de cada `cargo build --release`.'
        } else {
            Write-Host ''
            Write-Host "Release local sin firmar: $exe" -ForegroundColor Green
            Write-Host 'Windows mostrará "editor desconocido" al ejecutarlo en otro equipo.'
        }
    }
    'msix' {
        Empaquetar-Msix
    }
    'instalador' {
        & $instalador
        $textoCargo = [System.IO.File]::ReadAllText((Join-Path $raiz 'Cargo.toml'))
        $coincidencia = [regex]::Match($textoCargo, '(?m)^version\s*=\s*"(\d+)\.(\d+)\.(\d+)"')
        if (-not $coincidencia.Success) {
            throw 'No se pudo leer la versión de Cargo.toml.'
        }
        $versionInstalador = '{0}.{1}.{2}' -f $coincidencia.Groups[1].Value, $coincidencia.Groups[2].Value, $coincidencia.Groups[3].Value
        $instaladorExe = Join-Path $release "retroly_$versionInstalador.exe"
        if (-not (Test-Path -LiteralPath $instaladorExe)) {
            throw "No se generó '$instaladorExe'."
        }
        if ($Firma -eq 'firmar') {
            Firmar-Archivo -Ruta $instaladorExe
            Write-Host ''
            Write-Host "Instalador .exe firmado: $instaladorExe" -ForegroundColor Green
        } else {
            Write-Host ''
            Write-Host "Instalador .exe sin firmar: $instaladorExe" -ForegroundColor Green
        }
    }
}
