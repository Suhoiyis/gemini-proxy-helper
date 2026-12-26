$ErrorActionPreference = 'Stop'

# Build GeminiProxyHelper.exe with the .NET Framework C# compiler (no SDK required).
# Usage: powershell -ExecutionPolicy Bypass -File build\build.ps1

$root = Split-Path -Parent $PSScriptRoot
$srcDir = Join-Path $root 'src'
$outDir = Join-Path $root 'dist'

$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
if (-not (Test-Path $csc)) {
    $csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework\v4.0.30319\csc.exe'
}
if (-not (Test-Path $csc)) {
    throw 'csc.exe not found. This build needs .NET Framework 4.x (built into Windows 8 and later).'
}

New-Item -ItemType Directory -Force -Path $outDir | Out-Null
$outFile = Join-Path $outDir 'GeminiProxyHelper.exe'
$staleRsp = Join-Path $outDir 'build.rsp'
if (Test-Path $staleRsp) {
    Remove-Item -Path $staleRsp -Force
}

$sources = Get-ChildItem -Path $srcDir -Filter '*.cs' | Sort-Object Name | ForEach-Object { $_.FullName }

$libDir = Split-Path -Parent $csc
$argsList = @(
    '/nologo',
    '/target:winexe',
    '/optimize+',
    '/debug-',
    '/platform:anycpu',
    '/codepage:65001',
    '/utf8output',
    ('/out:' + $outFile),
    ('/reference:' + (Join-Path $libDir 'System.dll')),
    ('/reference:' + (Join-Path $libDir 'System.Core.dll')),
    ('/reference:' + (Join-Path $libDir 'System.Drawing.dll')),
    ('/reference:' + (Join-Path $libDir 'System.Windows.Forms.dll')),
    ('/reference:' + (Join-Path $libDir 'System.Web.Extensions.dll'))
)

$manifest = Join-Path $PSScriptRoot 'app.manifest'
if (Test-Path $manifest) {
    $argsList += ('/win32manifest:' + $manifest)
}
$icon = Join-Path $PSScriptRoot 'app.ico'
if (Test-Path $icon) {
    $argsList += ('/win32icon:' + $icon)
    $argsList += ('/resource:' + $icon + ',GeminiProxyHelper.app.ico')
}
$logoPng = Join-Path (Join-Path $root 'assets') 'logo.png'
if (Test-Path $logoPng) {
    $argsList += ('/resource:' + $logoPng + ',GeminiProxyHelper.logo.png')
}
$argsList += @($sources)

$rsp = [System.IO.Path]::GetTempFileName()
try {
    $lines = $argsList | ForEach-Object { '"' + $_ + '"' }
    [System.IO.File]::WriteAllLines($rsp, $lines, (New-Object System.Text.UTF8Encoding($false)))

    & $csc ('@' + $rsp)
    if ($LASTEXITCODE -ne 0) {
        throw ('csc failed with exit code ' + $LASTEXITCODE)
    }
}
finally {
    if (Test-Path $rsp) {
        Remove-Item -Path $rsp -Force
    }
}

$hash = (Get-FileHash -Path $outFile -Algorithm SHA256).Hash
Write-Output ('built: ' + $outFile)
Write-Output ('size: ' + (Get-Item $outFile).Length)
Write-Output ('SHA256: ' + $hash)
