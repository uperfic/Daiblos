param(
    [ValidateSet("debug", "release")]
    [string]$Profile = "release",
    [string]$InstallDir = "bin"
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
$script:LogPath = Join-Path $RepoRoot "build.log"
Set-Content -LiteralPath $script:LogPath -Value "Daiblos build log (profile: $Profile)" -Encoding UTF8

function Write-Log {
    param(
        [Parameter(Mandatory = $true)][AllowEmptyString()][string]$Message,
        [string]$Level = "INFO"
    )
    $stamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
    $line = "[$stamp] [$Level] $Message"
    Add-Content -LiteralPath $script:LogPath -Value $line -Encoding UTF8
    Write-Host $line
}

function Get-FileSha256Lower {
    param([Parameter(Mandatory = $true)][string]$Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Invoke-LoggedCommand {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath,
        [Parameter(Mandatory = $true)][string[]]$Arguments
    )
    $previousErrorAction = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $exitCode = 0
    try {
        & $FilePath @Arguments 2>&1 | ForEach-Object {
            if ($_ -is [System.Management.Automation.ErrorRecord]) {
                $line = if ($_.Exception -and $_.Exception.Message) { $_.Exception.Message } else { $_.ToString() }
            } else {
                $line = [string]$_
            }
            Write-Log $line
        }
        $exitCode = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previousErrorAction
    }
    return [int]$exitCode
}

function Get-PinnedMpvDll {
    param([Parameter(Mandatory = $true)][string]$RepoRoot)

    $mpvTag = "2026-12-19-af46702b05"
    $mpvAsset = "mpv-dev-lgpl-x86_64-20261219-git-af46702b05.7z"
    $expectedArchiveSha256 = "af91fbd64da407caa519c5df7ac045e7306bba08fe71e839b154d835d08012c3"
    $expectedDllSha256 = "cf0c240d16cb0c0761c700e9f1ba0a93f0722b77e2241b6521c1cd625665d069"

    $mpvDir = Join-Path $RepoRoot "third_party\mpv"
    $mpvDll = Join-Path $mpvDir "libmpv-2.dll"
    $needsFetch = -not (Test-Path -LiteralPath $mpvDll)
    if (-not $needsFetch) {
        $cachedSha256 = Get-FileSha256Lower -Path $mpvDll
        if ($cachedSha256 -ne $expectedDllSha256) {
            Write-Log "Cached libmpv-2.dll hash does not match pinned release ($mpvTag); re-fetching..."
            $needsFetch = $true
        }
    }

    if ($needsFetch) {
        Write-Log "Fetching pinned LGPL-2.1 libmpv-2.dll ($mpvTag) from zhongfly/mpv-winbuild..."
        $url = "https://github.com/zhongfly/mpv-winbuild/releases/download/$mpvTag/$mpvAsset"
        New-Item -ItemType Directory -Force -Path $mpvDir | Out-Null
        $archive = Join-Path $mpvDir $mpvAsset
        Invoke-WebRequest -Uri $url -OutFile $archive
        $actualArchiveSha256 = Get-FileSha256Lower -Path $archive
        if ($actualArchiveSha256 -ne $expectedArchiveSha256) {
            Remove-Item -Force -LiteralPath $archive
            throw "libmpv archive SHA-256 mismatch: expected $expectedArchiveSha256, got $actualArchiveSha256"
        }

        tar -xf $archive -C $mpvDir "libmpv-2.dll"
        if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $mpvDll)) {
            7z e $archive "libmpv-2.dll" "-o$mpvDir" -y | Out-Null
        }
        Remove-Item -Force -LiteralPath $archive
        if (-not (Test-Path -LiteralPath $mpvDll)) {
            throw "Failed to extract libmpv-2.dll from $mpvAsset"
        }
        $actualDllSha256 = Get-FileSha256Lower -Path $mpvDll
        if ($actualDllSha256 -ne $expectedDllSha256) {
            Remove-Item -Force -LiteralPath $mpvDll
            throw "libmpv-2.dll SHA-256 mismatch: expected $expectedDllSha256, got $actualDllSha256"
        }
    }

    return $mpvDll
}

try {
    # This build script is for native Windows only. Do not run it from WSL/Linux.
    if ($IsLinux -or $IsMacOS -or ($env:OS -ne "Windows_NT")) {
        throw "scripts/build.ps1 must be run from Windows PowerShell (not WSL/Linux)."
    }

    Set-Location -LiteralPath $RepoRoot

    $cargo = Get-Command cargo.exe -ErrorAction SilentlyContinue
    if (-not $cargo) {
        throw "cargo.exe was not found in PATH. Install the Rust toolchain for Windows first."
    }

    $cargoArgs = @(
        "build",
        "--locked",
        "-p", "daiblos-ui",
        "-p", "daiblos-tools"
    )
    if ($Profile -eq "release") {
        $cargoArgs += "--release"
    }

    Write-Log "Running: cargo.exe $($cargoArgs -join ' ')"
    $cargoExitCode = Invoke-LoggedCommand -FilePath $cargo.Source -Arguments $cargoArgs
    if ($cargoExitCode -ne 0) {
        throw "cargo build failed with exit code $cargoExitCode"
    }

    $outDir = Join-Path $RepoRoot "target\$Profile"

    $uiSrc = Join-Path $outDir "daiblos-ui.exe"
    $uiDst = Join-Path $outDir "daiblos.exe"
    if (-not (Test-Path -LiteralPath $uiSrc)) {
        throw "Expected build output not found: $uiSrc"
    }
    Move-Item -LiteralPath $uiSrc -Destination $uiDst -Force
    Write-Log "Renamed daiblos-ui.exe -> daiblos.exe"

    $mpvDll = Get-PinnedMpvDll -RepoRoot $RepoRoot
    $outMpvDll = Join-Path $outDir "libmpv-2.dll"
    Copy-Item -LiteralPath $mpvDll -Destination $outMpvDll -Force

    $toolsExe = Join-Path $outDir "daiblos-tools.exe"
    # Portable install directory: relative paths resolve under the repository root.
    $binDir = if ([System.IO.Path]::IsPathRooted($InstallDir)) {
        $InstallDir
    } else {
        Join-Path $RepoRoot $InstallDir
    }
    New-Item -ItemType Directory -Force -Path $binDir | Out-Null
    Copy-Item -LiteralPath $uiDst -Destination (Join-Path $binDir "daiblos.exe") -Force
    Copy-Item -LiteralPath $toolsExe -Destination (Join-Path $binDir "daiblos-tools.exe") -Force
    Copy-Item -LiteralPath $outMpvDll -Destination (Join-Path $binDir "libmpv-2.dll") -Force

    Write-Log "Build complete:"
    Write-Log "  $uiDst"
    Write-Log "  $toolsExe"
    Write-Log "  $outMpvDll"
    Write-Log "Copied build artifacts to:"
    Write-Log "  $binDir"
    Write-Log "  $(Join-Path $binDir 'daiblos.exe')"
    Write-Log "  $(Join-Path $binDir 'daiblos-tools.exe')"
    Write-Log "  $(Join-Path $binDir 'libmpv-2.dll')"
    Write-Log "Install directory (portable): $binDir"
    Write-Log "Build log saved to: $script:LogPath"
} catch {
    Write-Log "BUILD FAILED: $($_.Exception.Message)" "ERROR"
    if ($_.ScriptStackTrace) {
        Write-Log $_.ScriptStackTrace "ERROR"
    }
    throw
}
