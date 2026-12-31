# Builds Seaglass and puts everything it needs into one folder that runs on any
# Windows, without Qt or a compiler.
#
#     tools\windows\get.ps1 zig conpty fonts
#     tools\windows\build.ps1 -Qt C:\Qt\6.10.2\msvc2022_64
#
# The folder is build\seaglass-windows\Seaglass. With Inno Setup 6, there is an
# installer beside it.
param([Parameter(Mandatory)] [string] $Qt)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '..\..')

# What the compiler of Microsoft wants to know.
$where = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$studio = & $where -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
cmd /c "call `"$studio\VC\Auxiliary\Build\vcvars64.bat`" >nul && set" | ForEach-Object {
    $name, $value = $_ -split '=', 2
    if ($name -and $value) { Set-Item -LiteralPath "Env:$name" $value }
}

$prefix = $Qt -replace '\\', '/'
cmake -S . -B build/windows -G Ninja -DCMAKE_CXX_COMPILER=cl -DCMAKE_BUILD_TYPE=Release "-DCMAKE_PREFIX_PATH=$prefix"
cmake --build build/windows

$whole = 'build\seaglass-windows\Seaglass'
if (Test-Path build\seaglass-windows) { Remove-Item -Recurse build\seaglass-windows }
New-Item -ItemType Directory $whole | Out-Null
Copy-Item build\windows\seaglass.exe, build\windows\seaglass-keeper.exe, tools\conpty\* $whole
Copy-Item tools\fonts $whole\fonts -Recurse
New-Item -ItemType Directory $whole\voice | Out-Null
Copy-Item third-party\voices\*.gz $whole\voice
Copy-Item packaging\logo\seaglass-256.png $whole\seaglass.png
Copy-Item LICENSE $whole\LICENSE.txt
python -I tools\notices.py "$PWD\$whole\OTHERS.txt" "$PWD\build\windows\names.txt"
& "$Qt\bin\windeployqt.exe" --release --no-translations --no-compiler-runtime --qmldir app\qml "$whole\seaglass.exe"
Copy-Item "$env:VCToolsRedistDir\x64\Microsoft.VC*.CRT\*.dll" $whole
foreach ($needed in 'vcruntime140.dll', 'msvcp140.dll', 'conpty.dll', 'OpenConsole.exe') {
    if (-not (Test-Path "$whole\$needed")) { throw "$needed is missing" }
}
$maker = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
if (Test-Path $maker) {
    $version = (Select-String '^project\(seaglass VERSION ([0-9.]+)' CMakeLists.txt).Matches[0].Groups[1].Value
    & $maker /Qp "/DVersion=$version" packaging\windows\seaglass.iss
} else {
    'There is no Inno Setup 6 here, so there is no installer.'
}
'{0:n0} MB' -f ((Get-ChildItem $whole -Recurse | Measure-Object Length -Sum).Sum / 1MB)
