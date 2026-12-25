$ErrorActionPreference = 'Stop'

# Compile and run the zero-dependency unit test suite.
# Usage: powershell -ExecutionPolicy Bypass -File build\test.ps1

$root = Split-Path -Parent $PSScriptRoot
$srcDir = Join-Path $root 'src'
$testFile = Join-Path $root 'tests\Tests.cs'

$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
if (-not (Test-Path $csc)) {
    $csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework\v4.0.30319\csc.exe'
}
if (-not (Test-Path $csc)) {
    throw 'csc.exe not found. This test runner needs .NET Framework 4.x.'
}

$sources = Get-ChildItem -Path $srcDir -Filter '*.cs' | Sort-Object Name | ForEach-Object { $_.FullName }
$libDir = Split-Path -Parent $csc
$outExe = Join-Path $env:TEMP ('GeminiProxyHelper.Tests.' + [Guid]::NewGuid().ToString('N') + '.exe')
$rsp = [System.IO.Path]::GetTempFileName()

try {
    $argsList = @(
        '/nologo',
        '/target:exe',
        '/warn:4',
        '/warnaserror',
        '/platform:anycpu',
        '/codepage:65001',
        '/utf8output',
        '/main:GeminiProxyHelper.Tests.TestRunner',
        ('/out:' + $outExe),
        ('/reference:' + (Join-Path $libDir 'System.dll')),
        ('/reference:' + (Join-Path $libDir 'System.Core.dll')),
        ('/reference:' + (Join-Path $libDir 'System.Drawing.dll')),
        ('/reference:' + (Join-Path $libDir 'System.Windows.Forms.dll')),
        ('/reference:' + (Join-Path $libDir 'System.Web.Extensions.dll'))
    )
    $argsList += @($sources)
    $argsList += @($testFile)

    $lines = $argsList | ForEach-Object { '"' + $_ + '"' }
    [System.IO.File]::WriteAllLines($rsp, $lines, (New-Object System.Text.UTF8Encoding($false)))

    & $csc ('@' + $rsp)
    if ($LASTEXITCODE -ne 0) {
        throw ('Test compilation failed with exit code ' + $LASTEXITCODE)
    }

    & $outExe
    $testExit = $LASTEXITCODE
    if ($testExit -ne 0) {
        exit $testExit
    }
}
finally {
    if (Test-Path $rsp) { Remove-Item -Path $rsp -Force }
    if (Test-Path $outExe) { Remove-Item -Path $outExe -Force }
}
