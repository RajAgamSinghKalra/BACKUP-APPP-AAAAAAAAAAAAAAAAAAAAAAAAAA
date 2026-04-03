param(
  [Parameter(Mandatory = $true)]
  [string]$MsiPath
)

$ErrorActionPreference = "Stop"

function Write-Step {
  param([string]$Message)
  Write-Host ""
  Write-Host "==> $Message"
}

if (-not (Test-Path $MsiPath)) {
  throw "MSI not found at $MsiPath"
}

$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
$isAdmin = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin -and $env:CI -ne "true") {
  Write-Warning "Skipping MSI smoke because the current shell is not elevated."
  exit 0
}

$logRoot = Join-Path (Split-Path -Parent $MsiPath) "logs"
New-Item -ItemType Directory -Force -Path $logRoot | Out-Null
$installLog = Join-Path $logRoot "backup-device-install.log"
$uninstallLog = Join-Path $logRoot "backup-device-uninstall.log"
$installDir = Join-Path ${env:ProgramFiles} "Backup Device"
$serviceName = "BackupDeviceService"

Write-Step "Installing MSI"
$install = Start-Process msiexec.exe -ArgumentList @("/i", "`"$MsiPath`"", "/qn", "/norestart", "/l*v", "`"$installLog`"") -Wait -PassThru
if ($install.ExitCode -ne 0) {
  throw "MSI install failed with exit code $($install.ExitCode). See $installLog"
}

Write-Step "Validating installed files"
$desktopExe = Join-Path $installDir "backup_platform_desktop.exe"
if (-not (Test-Path $desktopExe)) {
  throw "Desktop executable not found at $desktopExe"
}

Write-Step "Validating service registration"
$service = Get-Service -Name $serviceName -ErrorAction Stop
if (-not $service) {
  throw "Service $serviceName was not registered."
}

Start-Service -Name $serviceName
Start-Sleep -Seconds 3
$service = Get-Service -Name $serviceName
if ($service.Status -notin @("Running", "StartPending")) {
  throw "Service $serviceName failed to start. Status: $($service.Status)"
}

Stop-Service -Name $serviceName -Force

Write-Step "Uninstalling MSI"
$productCode = (Get-WmiObject -Class Win32_Product | Where-Object { $_.Name -eq "Backup Device" } | Select-Object -First 1 -ExpandProperty IdentifyingNumber)
if (-not $productCode) {
  throw "Could not resolve installed MSI product code for Backup Device."
}

$uninstall = Start-Process msiexec.exe -ArgumentList @("/x", $productCode, "/qn", "/norestart", "/l*v", "`"$uninstallLog`"") -Wait -PassThru
if ($uninstall.ExitCode -ne 0) {
  throw "MSI uninstall failed with exit code $($uninstall.ExitCode). See $uninstallLog"
}

if (Get-Service -Name $serviceName -ErrorAction SilentlyContinue) {
  throw "Service $serviceName still exists after uninstall."
}

Write-Host "MSI smoke test completed successfully."
