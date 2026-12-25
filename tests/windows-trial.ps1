# Only for fresh disposable GitHub-hosted Windows machines.
param([Parameter(Mandatory)][string]$Folder, [Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Use the Windows release check workflow on a fresh hosted runner.'
}
$install = Join-Path $env:LOCALAPPDATA 'Programs\lark-bridge'
$exe = Join-Path $install 'Larky.exe'
$uninstall = Join-Path $install 'Uninstall.exe'
$reg = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\lark-bridge'
$programs = [Environment]::GetFolderPath('Programs')
$link = Join-Path $programs 'Larky.lnk'
$guideLink = Join-Path $programs 'Larky 使用说明.lnk'
$setup = Join-Path $Folder "Larky $Version Windows x64 Setup.exe"
$guide = Join-Path $Folder "Larky $Version 使用说明书.pdf"
foreach ($path in @($install,$reg,$link,$guideLink,"$env:LOCALAPPDATA\local.larkbridge.desktop")) {
    if (Test-Path -LiteralPath $path) { throw 'Expected an empty machine' }
}
function Wait-Condition([scriptblock]$Check, [string]$Description) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    do {
        if (& $Check) { Write-Host "OK $Description"; return }
        Start-Sleep -Milliseconds 400
    } while ($watch.Elapsed.TotalSeconds -lt 35)
    throw "Timed out waiting for $Description"
}
function Invoke-Setup([string]$Path, [int]$Expected) {
    $process = Start-Process -FilePath $Path -ArgumentList '/S' -PassThru
    if (!$process.WaitForExit(60000)) { throw "Timeout running $Path" }
    if ($process.ExitCode -ne $Expected) { throw "$Path returned $($process.ExitCode), expected $Expected" }
    Write-Host "OK $Path exited $Expected"
}
$wv = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
function Get-RuntimeVersion {
    foreach ($key in @("HKLM:\SOFTWARE\WOW6432Node\$wv","HKCU:\Software\$wv")) {
        $pv = Get-ItemPropertyValue -Path $key -Name pv -ErrorAction SilentlyContinue
        if ($pv -and $pv -ne '0.0.0.0') { return $pv }
    }
}
if (!(Get-RuntimeVersion)) {
    $installer = Join-Path $env:RUNNER_TEMP 'MicrosoftEdgeWebview2Setup.exe'
    Invoke-WebRequest 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $installer
    $signature = Get-AuthenticodeSignature $installer
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'CN=Microsoft Corporation,') {
        throw 'Microsoft WebView2 signature check failed'
    }
    Start-Process -FilePath $installer -ArgumentList '/silent','/install' -Wait
    Wait-Condition { Get-RuntimeVersion } 'WebView2 Runtime installation'
}
Write-Host "WebView2 $(Get-RuntimeVersion)"
Invoke-Setup $setup 0
if ((Get-ItemPropertyValue $reg DisplayVersion) -ne $Version) { throw 'Wrong installed version' }
if ((Get-FileHash $guide).Hash -ne (Get-FileHash "$install\guide.pdf").Hash) { throw 'Installed PDF differs' }
$shell = New-Object -ComObject WScript.Shell
$linkErrors = @()
foreach ($pair in @(@($link,$exe),@($guideLink,"$install\guide.pdf"))) {
    $path,$target = $pair
    if (!(Test-Path -LiteralPath $path)) {
        $linkErrors += "Missing $path"
        Get-ChildItem -LiteralPath $programs -Filter 'Larky*' | ForEach-Object { Write-Host "Found $($_.Name)" }
        continue
    }
    # WScript.Shell may fail to read a Unicode link name on an English host.
    # Preserve the actual .lnk bytes and use an ASCII path for inspection.
    $copy = Join-Path $env:RUNNER_TEMP 'verify-shortcut.lnk'
    Copy-Item -LiteralPath $path -Destination $copy -Force
    $actual = [Environment]::ExpandEnvironmentVariables($shell.CreateShortcut($copy).TargetPath)
    Write-Host "Link $path -> $actual (expected $target)"
    if (!(Test-Path -LiteralPath $actual) -or (Get-Item -LiteralPath $actual).FullName -ne $target) {
        $linkErrors += "Incorrect shortcut $path"
    }
}
Write-Host 'OK version and guide'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class LarkyWindow {
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr handle);
}
'@
$app = Start-Process -FilePath $exe -PassThru
try {
    Wait-Condition { $app.Refresh(); !$app.HasExited -and $app.MainWindowTitle -like 'Larky*' -and $app.Responding } 'visible main window'
    Wait-Condition {
        Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe' AND ParentProcessId=$($app.Id)"
    } 'WebView2 child process'
    $window = $app.MainWindowHandle
    if (![LarkyWindow]::IsWindowVisible($window)) { throw 'Expected visible window' }
    if (!$app.CloseMainWindow()) { throw 'Could not close window' }
    Wait-Condition { $app.Refresh(); !$app.HasExited -and ![LarkyWindow]::IsWindowVisible($window) } 'resident app with a hidden window'
    Invoke-Setup $setup 32
    $second = Start-Process -FilePath $exe -PassThru
    Wait-Condition {
        $app.Refresh()
        $second.HasExited -and !$app.HasExited -and [LarkyWindow]::IsWindowVisible($window) -and $app.MainWindowTitle -like 'Larky*' -and $app.Responding
    } 'single instance restored from the background'
} finally {
    if (!$app.HasExited) { $app.Kill($true); $app.WaitForExit() }
}
Invoke-Setup $setup 0
Invoke-Setup $uninstall 0
Wait-Condition {
    @($install,$reg,$link,$guideLink | Where-Object { Test-Path -LiteralPath $_ }).Count -eq 0
} 'removed application, uninstall registration and shortcuts'
if ($linkErrors.Count) { throw ($linkErrors -join ', ') }
Write-Host 'OK both shortcuts'
