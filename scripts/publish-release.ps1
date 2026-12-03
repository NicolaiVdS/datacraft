# Publish and tag the family release (docs/PUBLISHING.md, release checklist
# steps 4-6). The checklist is the source of truth; this script only executes
# it hands-free:
#
#   1. guards   version == workspace, changelog section, tag free, tree clean
#               (except the local .gitignore), HEAD == origin/main, CI green
#   2. publish  the eleven released crates in order, resumable: a crate whose
#               version is already on the registry is skipped, every crate's
#               version is polled in the index before the next one uploads
#               (that is what a dependent crate's own verification needs)
#   3. verify   cargo install datacraft-mcp --version <v> and its JSON-RPC
#               version answer
#   4. tag      annotated v<version>, pushed; the release workflow drafts the
#               GitHub release (a human reviews and publishes it)
#
# Examples:
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/publish-release.ps1 -Plan
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/publish-release.ps1
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/publish-release.ps1 -SkipTag
#
# The upload is irreversible (a version cannot be replaced). -Plan performs
# every read-only guard and prints the exact plan without uploading anything.

[CmdletBinding()]
param(
    [string]$Version = '',
    [switch]$Plan,
    [switch]$SkipInstallVerify,
    [switch]$SkipTag,
    [switch]$AllowDirty,
    [int]$IndexTimeoutSeconds = 300
)

$ErrorActionPreference = 'Continue'
Set-Location (Split-Path -Parent $PSScriptRoot)

# Publish order (PUBLISHING.md "Publish order"): dependencies first, the
# dependent-feature crate (mcp) last. datacraft-ui and datacraft-cli stay
# unpublished by decision.
$crates = @(
    'datacraft-types', 'datacraft-expr', 'datacraft-query', 'datacraft-core',
    'datacraft-import', 'datacraft-jet', 'datacraft-sqlite', 'datacraft-csv',
    'datacraft-xlsx', 'datacraft-storage', 'datacraft-mcp'
)

$failures = @()
function Fail([string]$message) {
    $script:failures += $message
    Write-Output ("FAIL: " + $message)
}
function Pass([string]$message) {
    Write-Output ("ok:   " + $message)
}
function Invoke-Native([string[]]$arguments) {
    # cargo and git write progress to stderr; with 'Stop' in effect that would
    # be an exception, not output. Keep the caller's preference untouched.
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $output = & cargo @arguments 2>&1
    $code = $LASTEXITCODE
    $ErrorActionPreference = $previous
    return [pscustomobject]@{ ExitCode = $code; Output = $output }
}

# --- guards ---------------------------------------------------------------
if (-not $Version) {
    $meta = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
    $Version = ($meta.packages | Where-Object { $_.name -eq 'datacraft-core' }).version
}
Write-Output ("release version: " + $Version)

if (-not (Select-String -Path CHANGELOG.md -Pattern ("^## \[" + [regex]::Escape($Version) + "\]") -Quiet)) {
    Fail "CHANGELOG.md has no '## [$Version]' section"
} else { Pass "changelog section exists" }

$tag = "v$Version"
$existingTag = git tag -l $tag
if ($existingTag) { Fail "tag $tag already exists" } else { Pass "tag $tag is free" }

$branch = (git branch --show-current).Trim()
if ($branch -ne 'main') { Fail "not on main (on '$branch')" } else { Pass "on main" }

git fetch origin --quiet
$head = (git rev-parse HEAD).Trim()
$trunk = (git rev-parse origin/main).Trim()
if ($head -ne $trunk) { Fail "HEAD $($head.Substring(0,7)) is not origin/main $($trunk.Substring(0,7)) - push first" }
else { Pass "HEAD equals origin/main ($($head.Substring(0,7)))" }

$dirty = @(git status --porcelain | Where-Object { $_ -notmatch '^ M \.gitignore$' })
if ($dirty.Count -gt 0) {
    if ($AllowDirty) {
        Write-Output ("warn: dirty tree allowed: " + ($dirty -join '; '))
    } else {
        Fail ("working tree is not clean: " + ($dirty -join '; '))
    }
} else { Pass "working tree clean (the local .gitignore edit is tolerated)" }

$run = @(gh run list --commit $head --workflow ci.yml --limit 1 --json conclusion,databaseId 2>$null | ConvertFrom-Json)
# Windows PowerShell 5.1 delivers a parsed JSON array as one pipeline item,
# PowerShell 7 enumerates it. Flatten exactly one level (M149) so the element
# accesses below see a run, never the whole array.
$run = @($run | ForEach-Object { $_ })
if ($run.Count -gt 0 -and $run[0].conclusion -eq 'success') {
    Pass ("CI run " + $run[0].databaseId + " is green for " + $head.Substring(0,7))
} else {
    Fail "no green CI run for the HEAD commit - push and wait for ci.yml"
}

# --- registry state ------------------------------------------------------
function Get-RegistryVersion([string]$crate, [string]$version) {
    try {
        Invoke-RestMethod -Uri "https://crates.io/api/v1/crates/$crate/$version" -Headers @{ 'User-Agent' = 'datacraft-release' } | Out-Null
        return $true
    } catch {
        $status = $_.Exception.Response.StatusCode.value__
        if (-not $status) { $status = [int]$_.Exception.Response.StatusCode }
        if ($status -eq 404) { return $false }
        throw
    }
}

Write-Output ''
Write-Output 'plan:'
$pending = @()
foreach ($crate in $crates) {
    $published = Get-RegistryVersion $crate $Version
    if ($published) {
        Write-Output ("  skip   {0,-18} {1} already on crates.io" -f $crate, $Version)
    } else {
        Write-Output ("  upload {0,-18} {1}" -f $crate, $Version)
        $pending += $crate
    }
}
Write-Output ''

if ($failures.Count -gt 0) {
    Write-Output ("guards failed (" + $failures.Count + "): " + ($failures -join ' | '))
    exit 1
}
if ($Plan) {
    Write-Output ("plan only, nothing uploaded: " + $pending.Count + " crate(s) pending, then " +
        ($(if ($SkipInstallVerify) { 'install verify skipped' } else { 'cargo install datacraft-mcp verify' })) +
        ", " + ($(if ($SkipTag) { 'no tag' } else { "annotated $tag + draft" })))
    exit 0
}

# --- publish -------------------------------------------------------------
New-Item -ItemType Directory -Force -Path .zcode | Out-Null
$log = ".zcode/release-$Version-" + (Get-Date -Format 'yyyyMMdd-HHmmss') + ".log"
Start-Transcript -Path $log | Out-Null
Write-Output ("log: " + $log)

function Wait-Index([string]$crate, [string]$version, [int]$timeout) {
    $deadline = (Get-Date).AddSeconds($timeout)
    while ((Get-Date) -lt $deadline) {
        if (Get-RegistryVersion $crate $version) {
            Write-Output ("INDEX_OK " + $crate + " " + $version)
            return $true
        }
        Start-Sleep -Seconds 5
    }
    Write-Output ("INDEX_TIMEOUT " + $crate + " " + $version)
    return $false
}

foreach ($crate in $pending) {
    if (Get-RegistryVersion $crate $Version) {
        Write-Output ("skip " + $crate + ": already published")
        continue
    }
    $attempt = 0
    while ($true) {
        $attempt++
        $dry = Invoke-Native @('publish', '--dry-run', '-p', $crate, '--locked')
        if ($dry.ExitCode -ne 0) {
            $dry.Output | Select-Object -Last 12
            Fail "$crate dry-run failed (attempt $attempt)"
            break
        }
        $pub = Invoke-Native @('publish', '-p', $crate, '--locked')
        $text = ($pub.Output -join "`n")
        if ($pub.ExitCode -eq 0) { break }
        if ($text -match 'already uploaded') { break }   # resumed run: treat as published
        $retryable = $text -match 'Too Many Requests|429|too recently|try again|already uploaded|server error|500'
        if (-not $retryable -or $attempt -ge 10) {
            $pub.Output | Select-Object -Last 15
            Fail "$crate publish failed (attempt $attempt)"
            break
        }
        Write-Output ("retry $crate in 60 s (attempt $attempt): " + (($text -split "`n" | Select-Object -Last 1)))
        Start-Sleep -Seconds 60
    }
    if ($failures.Count -gt 0) { break }
    if (-not (Wait-Index $crate $Version $IndexTimeoutSeconds)) {
        Fail "$crate did not appear in the index within $IndexTimeoutSeconds s"
        break
    }
}

if ($failures.Count -eq 0 -and -not $SkipInstallVerify) {
    $root = Join-Path ([System.IO.Path]::GetTempPath()) ("datacraft-install-" + [guid]::NewGuid().ToString('N'))
    Write-Output ("install verify into " + $root)
    $install = & cargo install datacraft-mcp --version $Version --root $root --locked 2>&1
    if ($LASTEXITCODE -ne 0) {
        $install | Select-Object -Last 15
        Fail "cargo install datacraft-mcp --version $Version failed"
    } else {
        $request = '{"jsonrpc":"2.0","id":1,"method":"version"}'
        $exe = if ($env:OS -eq 'Windows_NT') { 'bin/datacraft-mcp.exe' } else { 'bin/datacraft-mcp' }
        $answer = $request | & (Join-Path $root $exe) 2>&1
        if (($answer -join "`n") -match [regex]::Escape('"' + $Version + '"')) {
            Pass "installed datacraft-mcp answers version $Version"
        } else {
            Fail ("installed datacraft-mcp did not answer ${Version}: " + ($answer -join ' '))
        }
        Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
    }
}

if ($failures.Count -eq 0 -and -not $SkipTag) {
    Write-Output ("tagging " + $tag)
    git tag -a $tag -m ("DataCraft " + $Version)
    if ($LASTEXITCODE -ne 0) { Fail "git tag failed" }
    if ($failures.Count -eq 0) {
        git push origin $tag
        if ($LASTEXITCODE -ne 0) { Fail "git push $tag failed" }
    }
    if ($failures.Count -eq 0) {
        # The workflow run for the tag can take a moment to appear; never
        # fall back to an older release run.
        $deadline = (Get-Date).AddMinutes(5)
        $releaseRun = @()
        while ((Get-Date) -lt $deadline) {
            $runs = @(gh run list --workflow release.yml --limit 5 --json databaseId,status,conclusion,headBranch |
                ConvertFrom-Json)
            # Flatten before filtering: piping ConvertFrom-Json into
            # Where-Object hands PowerShell 5.1 the whole array as one item,
            # which made the filter match the array and every id ride as the
            # "single" run id (M149).
            $runs = @($runs | ForEach-Object { $_ })
            $releaseRun = @($runs | Where-Object { $_.headBranch -eq $tag })
            if ($releaseRun.Count -gt 0) { break }
            Start-Sleep -Seconds 10
        }
        if ($releaseRun.Count -gt 1) {
            Write-Output ("warn: " + $releaseRun.Count + " release runs for $tag - watching the newest")
        }
        if ($releaseRun.Count -gt 0) {
            Write-Output ("release run " + $releaseRun[0].databaseId + " (" + $releaseRun[0].status + ")")
            gh run watch $releaseRun[0].databaseId --exit-status --interval 60 | Out-Null
            if ($LASTEXITCODE -ne 0) { Fail "release workflow failed" }
        } else {
            Fail "no release.yml run found for $tag within 5 minutes"
        }
        Write-Output "draft: see https://github.com/RealRauch/datacraft/releases - review and publish by hand"
    }
}

Stop-Transcript | Out-Null
if ($failures.Count -gt 0) {
    Write-Output ("release stopped: " + ($failures -join ' | '))
    Write-Output ("resume with the same command - published crates are skipped, log: " + $log)
    exit 1
}
Write-Output ("release " + $Version + " complete: published, verified, tagged, draft created")
