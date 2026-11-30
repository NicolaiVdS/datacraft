# damage.ps1 - builds the damage-model fixture corpus (phase 112, step 112.1)
# from the pinned pristine fixtures by deterministic, documented byte edits.
#
# The corpus is clean-room evidence: no Microsoft Access, no third-party
# reader or writer, no fixture is opened by a writer-capable tool. Every
# mutation is a pure byte edit on a scratch copy of a base fixture whose
# sha256 is verified against `fixtures/manifest` before the edit runs.
#
# Output (fixtures/damage/):
#   jet4LostPages.mdb        D3 unknown page type, D6 broken record
#                            directory, D8 broken index leaf, D9 inconsistent
#                            usage map - all in one Jet4 file, catalog and
#                            most rows intact.
#   aceLostCatalogEntry.accdb D4 broken catalog row directory, D5 broken TDEF
#                            block - names and one table are lost, other data
#                            pages survive.
#   truncatedCyclic.mdb      D2 body truncation (tail pages gone) and D10
#                            self-referencing TDEF chain pointer.
#
# The recipe lives in docs/FIXTURE-SOURCES.md ("Damage-model corpus"); the
# resulting sha256 values are pinned in fixtures/manifest. Regeneration is
# byte-identical (no timestamps are touched).
#
# Prerequisites: PowerShell only (Windows or pwsh). Never part of CI; CI
# verifies the committed hashes offline.
#
# Usage:  powershell -NoProfile -ExecutionPolicy Bypass -File damage.ps1
#         [-OutDir <scratch>] [-Install]
param(
    [string]$OutDir = "",
    [switch]$Install
)
$ErrorActionPreference = 'Stop'

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$repoRoot = (Resolve-Path (Join-Path $scriptDir "..\..")).Path
$fixtures = Join-Path $repoRoot "fixtures"
if (-not $OutDir) {
    $OutDir = Join-Path $env:TEMP ("datacraft-damage-fixtures-" + [Guid]::NewGuid().ToString('N').Substring(0, 8))
}
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$damageDir = Join-Path $OutDir "damage"
New-Item -ItemType Directory -Force -Path $damageDir | Out-Null

# Base pins: the mutation is only valid over these exact bytes.
$basePins = @{
    "queryTestV2000.mdb" = "03b303034e1d64779d9dff1e19d9e21d59d8fa440dc5da9dbcfd85ad051eb5ea"
    "testV2010.accdb"    = "3cf2ff01454374abce0ee2203b89d166fe0120fb4f235894c0bbacce2abe8e18"
    "testV1997.mdb"      = "27788b47e17412427830e80c2cb69366885aa11b12c61422de73029194bef135"
}

function Get-Sha256([string]$path) {
    (Get-FileHash -Algorithm SHA256 -Path $path).Hash.ToLowerInvariant()
}

function Read-Base([string]$name) {
    $path = Join-Path $fixtures $name
    if (-not (Test-Path $path)) { throw "base fixture missing: $path" }
    $actual = Get-Sha256 $path
    if ($actual -ne $basePins[$name]) {
        throw "base fixture $name drifted: expected $($basePins[$name]), found $actual"
    }
    return , ([IO.File]::ReadAllBytes($path))
}

function Get-PageType([byte[]]$bytes, [int]$page, [int]$pageSize) {
    $bytes[$page * $pageSize]
}

function Get-U16([byte[]]$bytes, [int]$offset) {
    [BitConverter]::ToUInt16($bytes, $offset)
}

function Get-U32([byte[]]$bytes, [int]$offset) {
    [BitConverter]::ToUInt32($bytes, $offset)
}

function Set-U16([byte[]]$bytes, [int]$offset, [uint16]$value) {
    $raw = [BitConverter]::GetBytes($value)
    [Array]::Copy($raw, 0, $bytes, $offset, 2)
}

function Set-U32([byte[]]$bytes, [int]$offset, [uint32]$value) {
    $raw = [BitConverter]::GetBytes($value)
    [Array]::Copy($raw, 0, $bytes, $offset, 4)
}

$LVAL_OWNER = 0x4C56414C

# ---------------------------------------------------------------- Jet4 ----
$jet4 = Read-Base "queryTestV2000.mdb"
$jet4PageSize = 4096
$jet4Pages = [int]($jet4.Length / $jet4PageSize)

# D3: append a page whose type byte is outside the observed set.
$jet4 = [byte[]]($jet4 + (New-Object byte[] $jet4PageSize))
$unknownPage = $jet4Pages
$jet4[$unknownPage * $jet4PageSize] = 0x7F

# D6: break the record directory of the first user data page with >= 3 rows.
$brokenDataPage = -1
for ($p = 1; $p -lt $jet4Pages; $p++) {
    $at = $p * $jet4PageSize
    if ((Get-PageType $jet4 $p $jet4PageSize) -ne 0x01) { continue }
    $owner = Get-U32 $jet4 ($at + 4)
    if ($owner -in 0, 1, 2, $LVAL_OWNER) { continue }
    if ((Get-U16 $jet4 ($at + 0x0C)) -lt 3) { continue }
    $brokenDataPage = $p
    break
}
if ($brokenDataPage -lt 0) { throw "no user data page with >= 3 rows in queryTestV2000.mdb" }
Set-U16 $jet4 ($brokenDataPage * $jet4PageSize + 0x0E + 2) 0x3FFF

# D8: mark an out-of-range entry end in the first non-catalog index leaf.
$brokenLeafPage = -1
for ($p = 1; $p -lt $jet4Pages; $p++) {
    $at = $p * $jet4PageSize
    if ((Get-PageType $jet4 $p $jet4PageSize) -ne 0x04) { continue }
    if ((Get-U32 $jet4 ($at + 4)) -eq 2) { continue }
    $brokenLeafPage = $p
    break
}
if ($brokenLeafPage -lt 0) { throw "no non-catalog index leaf in queryTestV2000.mdb" }
$jet4[$brokenLeafPage * $jet4PageSize + 0x1DF] = 0x80

# D9: flip the allocation bit of page 0 in the global usage map (page 1,
# slot 0: [0x00][start_page u32][bitmap]; bit set = free/absent).
$globalMapAt = 1 * $jet4PageSize
$globalMapStart = (Get-U16 $jet4 ($globalMapAt + 0x0E)) -band 0x1FFF
if ($jet4[$globalMapAt + $globalMapStart] -ne 0x00) {
    throw "page 1 slot 0 is not a type-0 usage map (first byte $($jet4[$globalMapAt + $globalMapStart]))"
}
$bitmapAt = $globalMapAt + $globalMapStart + 5
$jet4[$bitmapAt] = $jet4[$bitmapAt] -bxor 0x01

$jet4Out = Join-Path $damageDir "jet4LostPages.mdb"
[IO.File]::WriteAllBytes($jet4Out, $jet4)

# ----------------------------------------------------------------- ACE ----
$ace = Read-Base "testV2010.accdb"
$acePageSize = 4096
$acePages = [int]($ace.Length / $acePageSize)

# D4: break the record directory of the catalog's data page (owner 2).
$catalogDataPage = -1
for ($p = 1; $p -lt $acePages; $p++) {
    $at = $p * $acePageSize
    if ((Get-PageType $ace $p $acePageSize) -ne 0x01) { continue }
    if ((Get-U32 $ace ($at + 4)) -ne 2) { continue }
    if ((Get-U16 $ace ($at + 0x0C)) -lt 3) { continue }
    $catalogDataPage = $p
    break
}
if ($catalogDataPage -lt 0) { throw "no catalog data page with >= 3 rows in testV2010.accdb" }
Set-U16 $ace ($catalogDataPage * $acePageSize + 0x0E + 2) 0x3FFF

# D5: break the TDEF block of the first user table (a TDEF page beyond the
# catalog pages 2..5 that owns at least one data page).
$brokenTdefPage = -1
for ($p = 6; $p -lt $acePages; $p++) {
    if ((Get-PageType $ace $p $acePageSize) -ne 0x02) { continue }
    $ownsData = $false
    for ($q = 1; $q -lt $acePages; $q++) {
        if ((Get-PageType $ace $q $acePageSize) -ne 0x01) { continue }
        if ((Get-U32 $ace ($q * $acePageSize + 4)) -eq $p) { $ownsData = $true; break }
    }
    if (-not $ownsData) { continue }
    $brokenTdefPage = $p
    break
}
if ($brokenTdefPage -lt 0) { throw "no user TDEF page with a data page in testV2010.accdb" }
Set-U32 $ace ($brokenTdefPage * $acePageSize + 8) ([uint32]::MaxValue)

$aceOut = Join-Path $damageDir "aceLostCatalogEntry.accdb"
[IO.File]::WriteAllBytes($aceOut, $ace)

# ---------------------------------------------------------------- Jet3 ----
$jet3 = Read-Base "testV1997.mdb"
$jet3PageSize = 2048
$jet3Pages = [int]($jet3.Length / $jet3PageSize)

# D2: drop the tail (54 of 58 pages survive; the header stays intact, so the
# file still opens and the loss is silent today).
$keepPages = 54
$jet3 = [byte[]]$jet3[0..($keepPages * $jet3PageSize - 1)]

# D10: point page 2's TDEF chain at itself.
Set-U32 $jet3 (2 * $jet3PageSize + 4) 2

$jet3Out = Join-Path $damageDir "truncatedCyclic.mdb"
[IO.File]::WriteAllBytes($jet3Out, $jet3)

# ---------------------------------------------------------------- report ---
Write-Host "damage corpus built in $damageDir"
foreach ($file in @("jet4LostPages.mdb", "aceLostCatalogEntry.accdb", "truncatedCyclic.mdb")) {
    $path = Join-Path $damageDir $file
    $size = (Get-Item $path).Length
    Write-Host ("  {0,-28} {1,9} bytes  sha256 {2}" -f $file, $size, (Get-Sha256 $path))
}
Write-Host "  jet4: unknown page $unknownPage, broken data page $brokenDataPage, broken leaf $brokenLeafPage"
Write-Host "  ace:  catalog data page $catalogDataPage, broken TDEF page $brokenTdefPage"
Write-Host "  jet3: kept $keepPages of $jet3Pages pages, page 2 chain points at itself"

if ($Install) {
    $target = Join-Path $fixtures "damage"
    New-Item -ItemType Directory -Force -Path $target | Out-Null
    foreach ($file in @("jet4LostPages.mdb", "aceLostCatalogEntry.accdb", "truncatedCyclic.mdb")) {
        Copy-Item (Join-Path $damageDir $file) (Join-Path $target $file) -Force
    }
    Write-Host "installed into $target (update fixtures/manifest and docs/FIXTURE-SOURCES.md)"
}
