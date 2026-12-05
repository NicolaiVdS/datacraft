#requires -Version 7
<#
.SYNOPSIS
Local line-coverage gate on Windows (or any OS) without the command-line
limit of a direct `llvm-cov export` call.

.DESCRIPTION
Runs the instrumented suite (`cargo llvm-cov --no-report`), merges the
run's raw profiles into `datacraft.profdata` with `llvm-profdata`, then
writes the llvm-cov arguments to a response file and calls
`llvm-cov export @file` once. The lcov is parsed with the exact `DA:`
definition `ci.yml` uses, so the local verdict is the same arithmetic
even though CI remains the binding gate. `-SkipTests` reuses the merged
`target/llvm-cov-target/datacraft.profdata` for a fast re-export.

.PARAMETER SkipTests
Reuse `target/llvm-cov-target/datacraft.profdata` instead of rerunning the
instrumented suite.
#>
param([switch]$SkipTests)
$ErrorActionPreference = 'Stop'

$root    = Split-Path -Parent $PSScriptRoot
$target  = Join-Path $root 'target'
$cov     = Join-Path $target 'llvm-cov-target'
$deps    = Join-Path (Join-Path $cov 'debug') 'deps'
$profdata = Join-Path $cov 'datacraft.profdata'
$lcov     = Join-Path $root 'lcov.info'
$response = Join-Path $cov 'export.args'
$rawArgs  = Join-Path $cov 'profraw.args'

if (-not $SkipTests) {
    Write-Output 'running the instrumented suite (cargo llvm-cov --no-report)…'
    # Drop an earlier run's raw profiles: the merge below must describe
    # this run only, never a tree the binaries no longer match.
    Get-ChildItem $cov -Filter *.profraw -File -ErrorAction SilentlyContinue |
        Remove-Item -Force
    & cargo llvm-cov --workspace --exclude datacraft-ui --no-report
    if ($LASTEXITCODE -ne 0) { throw "cargo llvm-cov failed with exit code $LASTEXITCODE" }
}
if ($SkipTests -and -not (Test-Path $profdata)) {
    throw "profdata missing at $profdata - run without -SkipTests first"
}
if (-not (Test-Path $deps)) { throw "instrumented deps missing at $deps" }

# llvm-cov ships in the rustup toolchain's lib/rustlib/<host>/bin, not on
# PATH. The sysroot and host keep this correct per channel.
$sysroot = (& rustc --print sysroot).Trim()
$rustHost = ((& rustc -vV) | Select-String '^host:' | ForEach-Object { $_.Line }) -replace '^host:\s*', ''
$binDir = Join-Path $sysroot "lib/rustlib/$rustHost/bin"
$llvmCov = @((Join-Path $binDir 'llvm-cov.exe'), (Join-Path $binDir 'llvm-cov')) |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $llvmCov) { throw "llvm-cov not found under $sysroot (install the llvm-tools component)" }

function Quote-Arg([string]$arg) {
    if ($arg -match '\s') { return '"' + $arg + '"' }
    return $arg
}

# `--no-report` leaves raw profiles behind but does not merge them; the
# direct export below needs the merged profile. Without this merge the
# export silently scores the previous tree's profdata (F22).
if (-not $SkipTests) {
    $profraws = @(Get-ChildItem $cov -Filter *.profraw -File)
    if ($profraws.Count -eq 0) { throw "no profraws in $cov after the suite" }
    $llvmProfdata = @((Join-Path $binDir 'llvm-profdata.exe'), (Join-Path $binDir 'llvm-profdata')) |
        Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $llvmProfdata) { throw "llvm-profdata not found under $sysroot" }
    $rawLines = $profraws | ForEach-Object { Quote-Arg $_.FullName }
    [IO.File]::WriteAllLines($rawArgs, $rawLines, [Text.UTF8Encoding]::new($false))
    & $llvmProfdata merge -o $profdata "@$rawArgs"
    if ($LASTEXITCODE -ne 0) { throw "llvm-profdata merge failed with exit code $LASTEXITCODE" }
}

# One -object per instrumented binary: every test executable left by the
# instrumented build. On Windows they end in .exe; on Unix they have no
# extension. Library and dependency artefacts are skipped by that filter.
$objects = Get-ChildItem $deps -File | Where-Object { $_.Extension -in @('', '.exe') }
if ($objects.Count -eq 0) { throw "no instrumented binaries in $deps" }

$lines = @(
    '-format=lcov'
    (Quote-Arg "-instr-profile=$profdata")
    '-ignore-filename-regex=(^|[/\\])(\.cargo|\.rustup|target)([/\\]|$)'
)
$lines += $objects | ForEach-Object { Quote-Arg "-object=$($_.FullName)" }
[IO.File]::WriteAllLines($response, $lines, [Text.UTF8Encoding]::new($false))

Write-Output "exporting $($objects.Count) objects through a response file…"
$output = & $llvmCov export "@$response" 2>&1
if ($LASTEXITCODE -ne 0) {
    $output | ForEach-Object { Write-Error $_ }
    throw "llvm-cov export failed with exit code $LASTEXITCODE"
}
Set-Content -Path $lcov -Value $output -Encoding utf8

# The exact definition ci.yml parses: every DA line, a hit when the count
# is greater than zero.
$hits = 0
$found = 0
foreach ($line in Get-Content $lcov -Encoding utf8) {
    if ($line -match '^DA:(\d+),(\d+)') {
        $found++
        if ([int]$Matches[2] -gt 0) { $hits++ }
    }
}
if ($found -eq 0) { throw "no DA lines in $lcov" }

$rate = 100.0 * $hits / $found
Write-Output "line coverage: $hits/$found = $($rate.ToString('F3')) %"
Write-Output "report: $lcov"
if ($rate -lt 95.0) {
    Write-Output 'coverage gate FAILED (below 95 %)'
    exit 1
}
Write-Output 'coverage gate passed (>= 95 %)'
exit 0
