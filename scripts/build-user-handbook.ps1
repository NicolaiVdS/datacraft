#requires -Version 7
<#
.SYNOPSIS
Builds the English user handbook package from the Markdown sources.

.DESCRIPTION
Concatenates the 37 handbook pages in reading order, typesets DOCX and
PDF with WordCraft, and writes a checksummed zip under .zcode/handbook/.
The Markdown tree under docs/user/ stays the truth; the package is a
build artifact and is never committed.

.PARAMETER SkipTypeset
Builds the combined Markdown and the md/ package without running
WordCraft (useful on a machine without it).
#>
param([switch]$SkipTypeset)
$ErrorActionPreference = 'Stop'

$root      = Split-Path -Parent $PSScriptRoot
$sourceDir = Join-Path $root 'docs\user'
$work      = Join-Path $root '.zcode\handbook'
$wordcraft = 'C:\Program Files\WordCraft\wordcraft-cli.exe'
$cargo     = Get-Content -Raw -Encoding utf8 (Join-Path $root 'Cargo.toml')
$version   = [regex]::Match($cargo, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
if (-not $version) { throw 'could not read the workspace version from Cargo.toml' }

$source = Join-Path $work "datacraft-user-handbook-$version.md"
$docx   = Join-Path $work 'datacraft-user-handbook.docx'
$pdf    = Join-Path $work 'datacraft-user-handbook.pdf'
$stage  = Join-Path $work 'pkg'
$zip    = Join-Path $work "datacraft-user-handbook-$version.zip"

# Reading order: the map in index.md, then the four sections.
$pages = @(
    'index.md'
    'getting-started/install.md'
    'getting-started/first-steps.md'
    'getting-started/concepts.md'
    'getting-started/glossary.md'
    'tutorials/first-table.md'
    'tutorials/query-and-filter.md'
    'tutorials/form-and-report.md'
    'tutorials/import-and-export.md'
    'tutorials/convert-and-compact.md'
    'how-to/open-a-database.md'
    'how-to/edit-rows.md'
    'how-to/sort-filter-find.md'
    'how-to/design-a-table.md'
    'how-to/build-a-query.md'
    'how-to/design-a-form.md'
    'how-to/design-a-report.md'
    'how-to/import-and-export-tables.md'
    'how-to/relationships.md'
    'how-to/compact-and-salvage.md'
    'how-to/migrate-from-access.md'
    'how-to/customize.md'
    'reference/ui-map.md'
    'reference/keyboard-shortcuts.md'
    'reference/dialogs-and-windows.md'
    'reference/data-types.md'
    'reference/expressions-and-criteria.md'
    'reference/cli.md'
    'reference/mcp.md'
    'reference/files-and-sidecar.md'
    'reference/limitations.md'
    'reference/errors.md'
    'explanation/clean-room-and-access.md'
    'explanation/sidecar-vs-native.md'
    'explanation/no-vba-execution.md'
    'explanation/one-command-one-action.md'
    'explanation/safety-and-privacy.md'
)

$missing = $pages | Where-Object { -not (Test-Path (Join-Path $sourceDir $_)) }
if ($missing) { throw "handbook pages missing: $($missing -join ', ')" }

New-Item -ItemType Directory -Force $work | Out-Null

$book = "# DataCraft user handbook`n`n" +
        "Edition $version — English sources. Generated from docs/user/; " +
        "the Markdown tree is the truth.`n`n"
foreach ($page in $pages) {
    $text = Get-Content -Raw -Encoding utf8 (Join-Path $sourceDir $page)
    # DOCX cannot follow repository links; keep the link text. Images keep
    # their Markdown form (the negative lookbehind spares `![alt](path)`),
    # so the typesetter can place them and the alt text can become the
    # caption (M153/M154).
    $text = [regex]::Replace($text, '(?<!!)\[([^\]]+)\]\([^)]+\)', '$1')
    # The book is one file in $work: point its images at the copy next to it.
    $text = [regex]::Replace($text, '\]\((?:\.\./)*images/([^)]+)\)', '](images/$1)')
    # One book H1; every page becomes a chapter, its sections one level down.
    $text = $text -replace '⌘', 'Cmd+'
    $text = [regex]::Replace($text, '(?m)^## ', '### ')
    $text = [regex]::Replace($text, '(?m)^# ', '## ')
    $book += $text.TrimEnd() + "`n`n"
}
Set-Content -Path $source -Value $book -Encoding utf8 -NoNewline
Write-Output "source: $source ($($pages.Count) pages)"

# The concatenated source references images/ next to itself (the tree copy
# stays the truth for the md package).
$imageSource = Join-Path $sourceDir 'images'
if (Test-Path $imageSource) {
    Copy-Item $imageSource (Join-Path $work 'images') -Recurse -Force
}

# --- typeset ---------------------------------------------------------------
if (-not $SkipTypeset) {
    if (-not (Test-Path $wordcraft)) { throw "WordCraft CLI not found at $wordcraft" }
    & $wordcraft convert $source $docx | Out-Null
    & $wordcraft convert $docx $pdf | Out-Null
    $info = & $wordcraft info $docx | ConvertFrom-Json
    Write-Output "docx: $($info.pages) pages, $($info.words) words"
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
