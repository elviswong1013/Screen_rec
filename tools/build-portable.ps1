param(
    [switch]$SkipBuild
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location $repoRoot

if (-not $SkipBuild) {
    & cargo build --release -p screen-rec
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

$out = Join-Path $repoRoot 'dist\Screen_rec-portable'
$ffOut = Join-Path $out 'ffmpeg'
$licOut = Join-Path $out 'licenses'
New-Item -ItemType Directory -Path $ffOut, $licOut -Force | Out-Null

Copy-Item 'target\release\screen-rec.exe' $out -Force
Copy-Item 'tools\ffmpeg\ffmpeg-n8.1-latest-win64-lgpl-8.1\bin\ffmpeg.exe' $ffOut -Force
Copy-Item 'tools\ffmpeg\ffmpeg-n8.1-latest-win64-lgpl-8.1\bin\ffprobe.exe' $ffOut -Force
Copy-Item 'src-tauri\resources\licenses\*' $licOut -Force

Write-Host "Portable bundle ready: $out" -ForegroundColor Green
Get-ChildItem $out -Recurse -File | Select-Object FullName, Length
