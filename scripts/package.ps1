<#
.SYNOPSIS
    Build the release zip: dist\Skryver-<version>-windows-x64.zip.

.DESCRIPTION
    Puts the release build, the AI models and everything they need into
    dist\Skryver, which runs outside the repo, then zips it:

        Skryver\skryver.exe + its DLLs
        Skryver\models\     speech and cleanup models
        Skryver\llama\      llama-server.exe + its DLLs
        Skryver\licenses\   licence texts, with README.txt, LICENSE and
                            THIRD_PARTY.md beside the app

    skryver-core finds this layout by itself (default_models_root and
    find_server_exe).

    Run scripts\fetch-runtime.ps1 and
    `cargo build --release --locked -p skryver-app` first.

.NOTES
    dist\Skryver and the zip are deleted and made again on every run.
#>

[CmdletBinding()]
param(
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'

$RepoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $RepoRoot

$Release  = Join-Path $RepoRoot 'target\release'
$Models   = Join-Path $RepoRoot 'bench\models'
$LlamaDir = Join-Path $RepoRoot 'tools\llama'
$DistRoot = Join-Path $RepoRoot 'dist'
$Dist     = Join-Path $DistRoot 'Skryver'
$Tar      = Join-Path $env:SystemRoot 'System32\tar.exe' # not Git's tar, which can't write zips
$Target   = 'x86_64-pc-windows-msvc'

# Named one by one, because a models folder can also hold test recordings.
$ModelFiles = @(
    'sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8\encoder.int8.onnx'
    'sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8\decoder.int8.onnx'
    'sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8\joiner.int8.onnx'
    'sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8\tokens.txt'
    'sherpa-onnx-moonshine-base-en-int8\preprocess.onnx'
    'sherpa-onnx-moonshine-base-en-int8\encode.int8.onnx'
    'sherpa-onnx-moonshine-base-en-int8\uncached_decode.int8.onnx'
    'sherpa-onnx-moonshine-base-en-int8\cached_decode.int8.onnx'
    'sherpa-onnx-moonshine-base-en-int8\tokens.txt'
    'sherpa-onnx-moonshine-base-en-int8\LICENSE'
    'qwen2.5-1.5b-instruct-q4_k_m.gguf'
)

# The sherpa-onnx library in target\release includes espeak-ng, which is GPL.
# Skryver never uses speech synthesis, so ship the official build of the same
# version without it.
$SherpaName = 'sherpa-onnx-v1.12.9-win-x64-shared-no-tts'
$SherpaUrl  = "https://github.com/k2-fsa/sherpa-onnx/releases/download/v1.12.9/$SherpaName.tar.bz2"
$SherpaHash = 'ddd697771ffbf8db35bda6232b898f0c7778db9ac39ed01cd800f79af5d7180a'

function Find-One($Pattern, $What) {
    $found = Get-ChildItem $Pattern -ErrorAction SilentlyContinue | Sort-Object FullName | Select-Object -Last 1
    if (-not $found) { throw "Can't find $What. Looked for $Pattern" }
    $found.FullName
}

function Test-Sha256($Path, $Hash) { (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash -eq $Hash }

$needed = @((Join-Path $Release 'skryver.exe'), (Join-Path $LlamaDir 'llama-server.exe')) +
    ($ModelFiles | ForEach-Object { Join-Path $Models $_ })
$missing = @($needed | Where-Object { -not (Test-Path -LiteralPath $_) })
if ($missing.Count -gt 0) {
    throw "Missing:`n  $($missing -join "`n  ")`nRun scripts\fetch-runtime.ps1 and cargo build --release --locked -p skryver-app first."
}
$version = [regex]::Match((Get-Content -Raw Cargo.toml), '(?m)^version = "(.+?)"').Groups[1].Value
if (-not $version) { throw 'No version in Cargo.toml' }

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = & $vswhere -latest -products * -property installationPath
if (-not $vs) { throw "Can't find Visual Studio or its Build Tools" }
$Dumpbin = Find-One "$vs\VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe" 'dumpbin.exe'
$Redist  = Split-Path -Parent (Find-One "$vs\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT\vcruntime140.dll" "Visual Studio's redistributable C++ runtime")

if ($DryRun) {
    Write-Host "Everything needed for Skryver $version is here. Nothing was copied." -ForegroundColor Yellow
    return
}

$Cache = Join-Path $RepoRoot 'target\package'
$Sherpa = Join-Path $Cache "$SherpaName\lib"
New-Item -ItemType Directory -Force -Path $Cache | Out-Null
$archive = Join-Path $Cache "$SherpaName.tar.bz2"
if (-not ((Test-Path $archive) -and (Test-Sha256 $archive $SherpaHash))) {
    & curl.exe --fail --location --retry 3 --silent --show-error --output $archive $SherpaUrl
    if ($LASTEXITCODE -ne 0) { throw "Download failed: $SherpaUrl" }
    if (-not (Test-Sha256 $archive $SherpaHash)) { throw "Wrong checksum for $archive" }
}
& $Tar -x -f $archive -C $Cache
if ($LASTEXITCODE -ne 0) { throw "Couldn't unpack $archive" }

# Copy programs with every DLL they import, and theirs in turn. The Microsoft
# C++ runtime goes in too: a PC without it can't start the programs.
function Copy-WithDlls($Files, $From, $To) {
    New-Item -ItemType Directory -Force -Path $To | Out-Null
    $queue = New-Object System.Collections.Queue
    $Files | ForEach-Object { $queue.Enqueue($_) }
    $done = @{}
    while ($queue.Count -gt 0) {
        $file = $queue.Dequeue()
        $name = (Split-Path -Leaf $file).ToLowerInvariant()
        if ($done[$name]) { continue }
        $done[$name] = $true
        Copy-Item -LiteralPath $file -Destination $To
        $imports = & $Dumpbin /nologo /dependents $file | Select-String '^\s+(\S+\.dll)\s*$' |
            ForEach-Object { $_.Matches[0].Groups[1].Value }
        foreach ($dll in $imports) {
            if (Test-Path (Join-Path $From $dll)) {
                $queue.Enqueue((Join-Path $From $dll))
            } elseif (Test-Path (Join-Path $Redist $dll)) {
                $queue.Enqueue((Join-Path $Redist $dll))
            } elseif ($dll -notlike 'api-ms-win-*' -and -not (Test-Path "$env:SystemRoot\System32\$dll")) {
                throw "$name needs $dll, which isn't part of the package or of Windows"
            }
        }
    }
}

# Rust libraries that end up in the app, with the licence files they came with.
function Write-RustLicences($Path) {
    $registry = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    $crates = & cargo tree --locked -p skryver-app --target $Target -e normal --prefix none --format '{p}|{l}'
    if ($LASTEXITCODE -ne 0) { throw 'cargo tree failed' }
    $out = New-Object System.Text.StringBuilder
    [void]$out.AppendLine('Rust libraries in skryver.exe, each with its own licence.')
    $count = 0
    foreach ($line in ($crates | Sort-Object -Unique)) {
        if ($line -notmatch '^(\S+) v(\S+)[^|]*\|(.*)$' -or $line -like 'skryver-*') { continue }
        $name, $ver, $licence = $Matches[1], $Matches[2], ($Matches[3] -replace ' \(\*\)$')
        $dir = Find-One "$registry\registry\src\*\$name-$ver" "the source of $name $ver"
        [void]$out.AppendLine("`r`n$('=' * 72)`r`n$name $ver`r`nLicence: $licence`r`n$('=' * 72)")
        Get-ChildItem $dir -File | Where-Object { $_.Name -match '^(licen[cs]e|copying|copyright|notice|unlicense)' } |
            ForEach-Object { [void]$out.AppendLine("`r`n--- $($_.Name) ---`r`n" + [IO.File]::ReadAllText($_.FullName)) }
        $count++
    }
    if ($count -lt 50) { throw "Only $count Rust libraries found, so something is wrong with the list" }
    [IO.File]::WriteAllText($Path, $out.ToString())
}

Write-Host "Gathering Skryver $version" -ForegroundColor Cyan
if (Test-Path $Dist) { Remove-Item -Recurse -Force $Dist }

# Swap in the build without speech synthesis before following its imports.
$App = Join-Path $Cache 'app'
if (Test-Path $App) { Remove-Item -Recurse -Force $App }
New-Item -ItemType Directory -Force -Path $App | Out-Null
Copy-Item (Join-Path $Release '*.dll') $App
Copy-Item (Join-Path $Sherpa '*.dll') $App -Force
Copy-WithDlls @(Join-Path $Release 'skryver.exe') $App $Dist

# llama-server picks the ggml-cpu DLL for the PC it runs on, so take them all.
$llama = @(Join-Path $LlamaDir 'llama-server.exe') +
    (Get-ChildItem (Join-Path $LlamaDir 'ggml-cpu-*.dll') | ForEach-Object { $_.FullName })
Copy-WithDlls $llama $LlamaDir (Join-Path $Dist 'llama')

foreach ($file in $ModelFiles) {
    $to = Join-Path $Dist "models\$file"
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $to) | Out-Null
    Copy-Item -LiteralPath (Join-Path $Models $file) -Destination $to
}

Copy-Item LICENSE, THIRD_PARTY.md $Dist
Copy-Item scripts\release-readme.txt (Join-Path $Dist 'README.txt')
Copy-Item licenses $Dist -Recurse
Write-RustLicences (Join-Path $Dist 'licenses\rust-libraries.txt')

Write-Host 'Zipping' -ForegroundColor Cyan
$zipName = "Skryver-$version-windows-x64.zip"
$zip = Join-Path $DistRoot $zipName
if (Test-Path $zip) { Remove-Item -Force $zip }
& $Tar -a -c -f $zip -C $DistRoot Skryver
if ($LASTEXITCODE -ne 0) { throw 'Zipping failed' }
$size = (Get-Item $zip).Length
if ($size -ge 1.9GB) { throw "$zipName is $size bytes, too close to GitHub's 2 GiB limit" }
$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()
[IO.File]::WriteAllText((Join-Path $DistRoot 'SHA256SUMS.txt'), "$hash  $zipName`n")

$unpacked = (Get-ChildItem -Recurse -File $Dist | Measure-Object Length -Sum).Sum
Write-Host ("{0}: {1:N2} GB, {2:N2} GB unpacked" -f $zip, ($size / 1e9), ($unpacked / 1e9)) -ForegroundColor Green
Write-Host "SHA-256 $hash"
