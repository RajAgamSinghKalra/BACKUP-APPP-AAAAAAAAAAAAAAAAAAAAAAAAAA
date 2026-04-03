param(
  [switch]$VerifyOnly,
  [switch]$SkipAndroidEmulator,
  [switch]$SkipAndroid
)

$ErrorActionPreference = "Stop"

function Write-Step {
  param([string]$Message)
  Write-Host ""
  Write-Host "==> $Message"
}

function Test-Command {
  param([string]$Name)
  return [bool](Get-Command $Name -ErrorAction SilentlyContinue)
}

function Assert-BuildTools {
  $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
  if (-not (Test-Path $vswhere)) {
    throw "Visual Studio Build Tools were not detected. Install 'Desktop development with C++' first."
  }

  $installationPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
  if (-not $installationPath) {
    throw "Microsoft C++ Build Tools were not detected. Install 'Desktop development with C++' first."
  }
}

function Assert-WebView2 {
  $runtimeRoot = Join-Path ${env:ProgramFiles(x86)} "Microsoft\EdgeWebView\Application"
  if (-not (Test-Path $runtimeRoot)) {
    throw "WebView2 runtime is missing. Install Microsoft.EdgeWebView2Runtime."
  }
}

function Ensure-Rust {
  if (-not (Test-Command "rustup")) {
    if ($VerifyOnly) {
      throw "rustup is missing."
    }

    Write-Step "Installing Rustup"
    winget install --id Rustlang.Rustup --accept-package-agreements --accept-source-agreements --silent
    $cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
    $env:Path = "$cargoBin;$env:Path"
  }

  Write-Step "Installing Rust stable toolchain"
  rustup toolchain install stable-x86_64-pc-windows-msvc --profile minimal
  rustup default stable-x86_64-pc-windows-msvc
  rustup component add clippy rustfmt
}

function Ensure-Wix {
  Write-Step "Restoring WiX dotnet tool"
  dotnet tool restore
}

function Resolve-AndroidSdkRoot {
  if ($env:ANDROID_SDK_ROOT) {
    return $env:ANDROID_SDK_ROOT
  }

  if ($env:ANDROID_HOME) {
    return $env:ANDROID_HOME
  }

  return Join-Path $env:LOCALAPPDATA "Android\Sdk"
}

function Ensure-AndroidCmdlineTools {
  param([string]$SdkRoot)

  $sdkManager = Join-Path $SdkRoot "cmdline-tools\latest\bin\sdkmanager.bat"
  if (Test-Path $sdkManager) {
    return $sdkManager
  }

  if ($VerifyOnly) {
    throw "Android command-line tools are missing."
  }

  Write-Step "Downloading Android command-line tools"
  New-Item -ItemType Directory -Force -Path $SdkRoot | Out-Null
  $archivePath = Join-Path $env:TEMP "commandlinetools-win.zip"
  Invoke-WebRequest -Uri "https://dl.google.com/android/repository/commandlinetools-win-14742923_latest.zip" -OutFile $archivePath

  $extractRoot = Join-Path $SdkRoot "cmdline-tools"
  $latestRoot = Join-Path $extractRoot "latest"
  Remove-Item $latestRoot -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force -Path $latestRoot | Out-Null
  Expand-Archive -Path $archivePath -DestinationPath $latestRoot -Force

  $nested = Join-Path $latestRoot "cmdline-tools"
  if (Test-Path $nested) {
    Get-ChildItem $nested -Force | ForEach-Object {
      Move-Item $_.FullName $latestRoot -Force
    }
    Remove-Item $nested -Recurse -Force
  }

  return (Join-Path $latestRoot "bin\sdkmanager.bat")
}

function Ensure-AndroidSdkPackages {
  param(
    [string]$SdkRoot,
    [string]$SdkManagerPath
  )

  $packages = @(
    "platform-tools",
    "build-tools;35.0.0",
    "platforms;android-35"
  )

  if (-not $SkipAndroidEmulator) {
    $packages += @(
      "emulator",
      "system-images;android-35;google_apis;x86_64"
    )
  }

  Write-Step "Installing Android SDK packages"
  $acceptLicenses = ('y' + [Environment]::NewLine) * 20
  $acceptLicenses | & $SdkManagerPath --sdk_root=$SdkRoot --licenses | Out-Null
  & $SdkManagerPath --sdk_root=$SdkRoot $packages | Out-Host
}

function Ensure-AndroidEnvironment {
  param([string]$RepoRoot)

  $sdkRoot = Resolve-AndroidSdkRoot
  $sdkManager = Ensure-AndroidCmdlineTools -SdkRoot $sdkRoot

  if (-not $VerifyOnly) {
    Ensure-AndroidSdkPackages -SdkRoot $sdkRoot -SdkManagerPath $sdkManager
  }

  [Environment]::SetEnvironmentVariable("ANDROID_SDK_ROOT", $sdkRoot, "User")
  [Environment]::SetEnvironmentVariable("ANDROID_HOME", $sdkRoot, "User")
  $env:ANDROID_SDK_ROOT = $sdkRoot
  $env:ANDROID_HOME = $sdkRoot

  $localPropertiesPath = Join-Path $RepoRoot "apps\android\local.properties"
  $escaped = $sdkRoot.Replace("\", "\\")
  Set-Content -Path $localPropertiesPath -Value "sdk.dir=$escaped"

  return $sdkRoot
}

function Ensure-GradleWrapper {
  param([string]$RepoRoot)

  $wrapperPath = Join-Path $RepoRoot "apps\android\gradlew.bat"
  if (Test-Path $wrapperPath) {
    return
  }

  if ($VerifyOnly) {
    throw "Android Gradle wrapper is missing."
  }

  Write-Step "Generating Android Gradle wrapper"
  $archivePath = Join-Path $env:TEMP "gradle-8.7-bin.zip"
  $extractRoot = Join-Path $env:TEMP "gradle-8.7"
  if (-not (Test-Path $archivePath)) {
    Invoke-WebRequest -Uri "https://services.gradle.org/distributions/gradle-8.7-bin.zip" -OutFile $archivePath
  }

  Remove-Item $extractRoot -Recurse -Force -ErrorAction SilentlyContinue
  Expand-Archive -Path $archivePath -DestinationPath $extractRoot -Force
  $gradleBat = Join-Path $extractRoot "gradle-8.7\bin\gradle.bat"

  Push-Location (Join-Path $RepoRoot "apps\android")
  try {
    & $gradleBat wrapper --gradle-version 8.7
  }
  finally {
    Pop-Location
  }
}

$repoRoot = Split-Path -Parent $PSScriptRoot

Write-Step "Checking Windows prerequisites"
Assert-BuildTools
Assert-WebView2

Write-Step "Checking Node toolchain"
if (-not (Test-Command "node")) { throw "Node.js 24.x is required." }
if (-not (Test-Command "pnpm")) { throw "pnpm 9.15.9 is required." }

Ensure-Rust
Ensure-Wix

if (-not $SkipAndroid) {
  $sdkRoot = Ensure-AndroidEnvironment -RepoRoot $repoRoot
  Ensure-GradleWrapper -RepoRoot $repoRoot
}

Write-Step "Bootstrap complete"
if ($sdkRoot) {
  Write-Host "ANDROID_SDK_ROOT=$sdkRoot"
}
Write-Host "Run 'pnpm run doctor' to verify the final toolchain state."
