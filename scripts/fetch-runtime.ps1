<#
.SYNOPSIS
    Download the AI models Skryver needs into bench\models (about 2.1 GB).

.DESCRIPTION
    Every file comes from a fixed revision and is checked against the SHA-256
    below. Files that are already there are kept, so it is safe to run again.

    Parakeet is pinned to its August 2025 revision on purpose. The archive on
    sherpa-onnx's release page was repackaged in December 2026 with the encoder
    weights in a separate file, and sherpa-onnx 1.12.9, which Skryver builds
    on, can't load that layout.
#>

$ErrorActionPreference = 'Stop'

$RepoRoot = Split-Path -Parent $PSScriptRoot
$Models   = Join-Path $RepoRoot 'bench\models'

$Parakeet  = 'https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/resolve/1ab9323565ddb038682214b292f588070a538ce2'
$Moonshine = 'https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8/resolve/052b0798ad1bf046a140fdd4efcd9426530fa3f5'
$Qwen      = 'https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/91cad51170dc346986eccefdc2dd33a9da36ead9'

$ParakeetDir  = 'sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8'
$MoonshineDir = 'sherpa-onnx-moonshine-base-en-int8'

$Files = @(
    @{ Url = "$Parakeet/encoder.int8.onnx"; Path = "$ParakeetDir\encoder.int8.onnx"; Hash = 'a32b12d17bbbc309d0686fbbcc2987b5e9b8333a7da83fa6b089f0a2acd651ab' }
    @{ Url = "$Parakeet/decoder.int8.onnx"; Path = "$ParakeetDir\decoder.int8.onnx"; Hash = 'b6bb64963457237b900e496ee9994b59294526439fbcc1fecf705b31a15c6b4e' }
    @{ Url = "$Parakeet/joiner.int8.onnx";  Path = "$ParakeetDir\joiner.int8.onnx";  Hash = '7946164367946e7f9f29a122407c3252b680dbae9a51343eb2488d057c3c43d2' }
    @{ Url = "$Parakeet/tokens.txt";        Path = "$ParakeetDir\tokens.txt";        Hash = 'ec182b70dd42113aff6c5372c75cac58c952443eb22322f57bbd7f53977d497d' }
    @{ Url = "$Moonshine/preprocess.onnx";           Path = "$MoonshineDir\preprocess.onnx";           Hash = 'ffa630d395c5ccf76f5d4954be5b882df76aaf6491519ec01fd82ea7a3819fb2' }
    @{ Url = "$Moonshine/encode.int8.onnx";          Path = "$MoonshineDir\encode.int8.onnx";          Hash = '7e38770f776f2e5583a53b052936005df2ba5c833d7e09c2a5fd796b94bf73e2' }
    @{ Url = "$Moonshine/uncached_decode.int8.onnx"; Path = "$MoonshineDir\uncached_decode.int8.onnx"; Hash = 'c01f4b35093bcac20d352d23a75a539e772964579f9d024a90e5e6f09cae9987' }
    @{ Url = "$Moonshine/cached_decode.int8.onnx";   Path = "$MoonshineDir\cached_decode.int8.onnx";   Hash = '2db74e51cedf64a8b1be3c8192e0bb5e4923af0e90bd9e87f8e8771873f8ea03' }
    @{ Url = "$Moonshine/tokens.txt";                Path = "$MoonshineDir\tokens.txt";                Hash = '1165c2aeb9f72f457a83be2d459a09054f27490acd9b41bd43794dfd25e296ea' }
    @{ Url = "$Moonshine/LICENSE";                   Path = "$MoonshineDir\LICENSE";                   Hash = '29f60769d1779eb7e196d96b8d2dd471d0263cf8200c79e55c0c00183971ee1b' }
    @{ Url = "$Qwen/qwen2.5-1.5b-instruct-q4_k_m.gguf"; Path = 'qwen2.5-1.5b-instruct-q4_k_m.gguf'; Hash = '6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e' }
)

function Get-Sha256($Path) { (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash.ToLowerInvariant() }

$different = @()
foreach ($f in $Files) {
    $dest = Join-Path $Models $f.Path
    if (Test-Path -LiteralPath $dest) {
        if ((Get-Sha256 $dest) -eq $f.Hash) {
            Write-Host "Already there: $($f.Path)"
        } else {
            $different += $dest
        }
        continue
    }

    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dest) | Out-Null
    Write-Host "Downloading $($f.Path)" -ForegroundColor Cyan
    $part = "$dest.part"
    & curl.exe --fail --location --retry 3 --progress-bar --output $part $f.Url
    if ($LASTEXITCODE -ne 0) {
        throw "Download failed (curl exit code $LASTEXITCODE): $($f.Url)"
    }
    $actual = Get-Sha256 $part
    if ($actual -ne $f.Hash) {
        throw "Wrong checksum for $($f.Path). Expected $($f.Hash), got $actual. The download is at $part."
    }
    Move-Item -LiteralPath $part -Destination $dest
}

if ($different.Count -gt 0) {
    Write-Warning "These files differ from the versions this script downloads. They were left alone. Delete them and run this again to replace them:"
    $different | ForEach-Object { Write-Warning "  $_" }
}
Write-Host "Models are in $Models" -ForegroundColor Green
