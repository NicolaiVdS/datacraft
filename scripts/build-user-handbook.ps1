#requires -Version 7
<#
.SYNOPSIS
Builds the English user handbook package from the Markdown sources.

.DESCRIPTION
Preprocesses the 37 handbook pages into one book source (five parts,
chapters, cover and TOC markers; scripts/handbook_prep.py), typesets DOCX
and PDF with WordCraft (docs/handbook/format.json), verifies the formatted
document, and writes a checksummed zip under .zcode/handbook/. The Markdown
tree under docs/user/ stays the truth; the package is a build artifact and
is never committed.

.PARAMETER SkipTypeset
Builds the combined Markdown and the md/ package without running WordCraft
(useful on a machine without it).
#>
param([switch]$SkipTypeset)
$ErrorActionPreference = 'Stop'

$root      = Split-Path -Parent $PSScriptRoot
$sourceDir = Join-Path $root 'docs\user'
$work      = Join-Path $root '.zcode\handbook'
$prep      = Join-Path $PSScriptRoot 'handbook_prep.py'
$generator = Join-Path $PSScriptRoot 'handbook_format.py'
$template  = Join-Path $root 'docs\handbook\format.template.json'
$format    = Join-Path $work 'format.json'
$wordcraft = 'C:\Program Files\WordCraft\wordcraft-cli.exe'
$cargo     = Get-Content -Raw -Encoding utf8 (Join-Path $root 'Cargo.toml')
$version   = [regex]::Match($cargo, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
if (-not $version) { throw 'could not read the workspace version from Cargo.toml' }

$source = Join-Path $work "datacraft-user-handbook-$version.md"
$raw    = Join-Path $work 'datacraft-user-handbook-raw.docx'
$docx   = Join-Path $work 'datacraft-user-handbook.docx'
$pdf    = Join-Path $work 'datacraft-user-handbook.pdf'
$stage  = Join-Path $work 'pkg'
$zip    = Join-Path $work "datacraft-user-handbook-$version.zip"

New-Item -ItemType Directory -Force $work | Out-Null

# --- preprocess ------------------------------------------------------------
& python $prep --source $sourceDir --out $source
if ($LASTEXITCODE -ne 0) { throw 'handbook preprocessing failed' }

# --- typeset ---------------------------------------------------------------
if (-not $SkipTypeset) {
    if (-not (Test-Path $wordcraft)) { throw "WordCraft CLI not found at $wordcraft" }
    if (-not (Test-Path $template)) { throw "format template missing: $template" }

    & python $generator --template $template --book $source --out $format
    if ($LASTEXITCODE -ne 0) { throw 'format script generation failed' }

    & $wordcraft convert $source $raw
    if ($LASTEXITCODE -ne 0) { throw 'markdown to DOCX conversion failed' }

    & $wordcraft run --file $raw --script $format --save $docx
    if ($LASTEXITCODE -ne 0) { throw 'the formatting script failed' }

    & $wordcraft validate $docx | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'the formatted DOCX failed validation' }

    & $wordcraft convert $docx $pdf --update-fields --strict
    if ($LASTEXITCODE -ne 0) { throw 'DOCX to PDF conversion failed' }

    # The footer must read "X of Y" (L74): the PAGE field, the literal
    # separator and the NUMPAGES field in one centered footer paragraph.
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead((Resolve-Path $docx))
    try {
        $footer = $archive.Entries |
            Where-Object { $_.FullName -like 'word/footer*.xml' } |
            ForEach-Object {
                $reader = New-Object IO.StreamReader($_.Open())
                try { $reader.ReadToEnd() } finally { $reader.Close() }
            } |
            Where-Object { $_ -match '<w:ftr' } |
            Select-Object -First 1
    } finally {
        $archive.Dispose()
    }
    if (-not $footer) { throw 'the formatted DOCX carries no footer' }
    foreach ($needle in @('> PAGE <', '> of <', '> NUMPAGES <')) {
        if ($footer -notmatch [regex]::Escape($needle)) {
            throw "the handbook footer is missing $needle"
        }
    }

    $structure = & $wordcraft inspect $docx | ConvertFrom-Json
    $parts = @($structure.blocks |
        Where-Object { $_.type -eq 'paragraph' -and $_.style -eq 'Heading1' }).Count
    $chapters = @($structure.blocks |
        Where-Object { $_.type -eq 'paragraph' -and $_.style -eq 'Heading2' }).Count
    if ($parts -ne 5) { throw "expected five parts, got $parts" }
    if ($chapters -ne 38) { throw "expected 38 chapters, got $chapters" }
    $markers = @($structure.blocks | Where-Object { $_.text -match '<<' })
    if ($markers.Count -gt 0) { throw "unreplaced markers: $($markers.Count)" }

    $info = & $wordcraft info $docx | ConvertFrom-Json
    Write-Output "docx: $($info.pages) pages, $($info.words) words, $parts parts, $chapters chapters"
}

# --- package ---------------------------------------------------------------
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $stage 'md') | Out-Null
if (-not $SkipTypeset) {
    Copy-Item $docx, $pdf $stage
}
Copy-Item (Join-Path $sourceDir '*') (Join-Path $stage 'md') -Recurse
Copy-Item $source (Join-Path $stage 'md\datacraft-user-handbook.md')

$lines = Get-ChildItem $stage -Recurse -File | Sort-Object FullName | ForEach-Object {
    $hash = (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    $relative = $_.FullName.Substring($stage.Length + 1).Replace('\', '/')
    "$hash  $relative"
}
$checksums = Join-Path $stage 'checksums-sha256.txt'
[IO.File]::WriteAllLines($checksums, $lines, [Text.UTF8Encoding]::new($false))

# Verify the manifest before zipping: a package that cannot verify is not one.
foreach ($line in $lines) {
    $hash, $relative = $line -split '  ', 2
    $actual = (Get-FileHash (Join-Path $stage $relative) -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $hash) { throw "checksum mismatch for $relative" }
}

if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
Write-Output "package: $zip ($([math]::Round((Get-Item $zip).Length / 1KB)) KB)"
Write-Output "files: $((Get-ChildItem $stage -Recurse -File).Count), manifest verified"
