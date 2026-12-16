<#
.SYNOPSIS
  Run a command inside the project's Linux toolchain container.
.EXAMPLE
  ./scripts/docker.ps1 bun install
  ./scripts/docker.ps1 bun run build
  ./scripts/docker.ps1 -Ports bun run dev     # publishes http://localhost:1420
  ./scripts/docker.ps1 -Build                 # (re)build the toolchain image
  ./scripts/docker.ps1 -Android -Build        # (re)build the Android toolchain image
  ./scripts/docker.ps1 -Android bun run tauri android build --apk --target aarch64
  ./scripts/docker.ps1 -Windows -Build        # (re)build the Windows cross-compile image
  ./scripts/docker.ps1 -Windows bun run tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis
#>
param(
  [switch]$Ports,
  [switch]$Build,
  # Use the Android toolchain service (JDK, Android SDK/NDK, Rust Android targets).
  [switch]$Android,
  # Use the Windows cross-compile service (NSIS, LLVM, cargo-xwin, MSVC target).
  [switch]$Windows,
  [Parameter(ValueFromRemainingArguments = $true)]
  [string[]]$Command
)

# 'Stop' would turn Docker's progress output on stderr into a terminating
# NativeCommandError under Windows PowerShell 5.1; exit codes are checked instead.
$ErrorActionPreference = 'Continue'
Set-Location (Join-Path $PSScriptRoot '..')

if ($Android -and $Windows) {
  Write-Error 'Use either -Android or -Windows, not both.'
  exit 2
}

$service = if ($Android) { 'android' } elseif ($Windows) { 'windows-cross' } else { 'dev' }

if ($Build) {
  # The Android and Windows images build on top of the dev image, so build that first.
  docker compose build dev
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  if ($Android) { docker compose --profile android build android }
  if ($Windows) { docker compose --profile windows build windows-cross }
  exit $LASTEXITCODE
}

if (-not $Command -or $Command.Count -eq 0) { $Command = @('bash') }

$runArgs = @('compose')
if ($Android) { $runArgs += @('--profile', 'android') }
if ($Windows) { $runArgs += @('--profile', 'windows') }
$runArgs += @('run', '--rm')
if ($Ports) { $runArgs += '--service-ports' }
$runArgs += $service
$runArgs += $Command

& docker @runArgs
exit $LASTEXITCODE
