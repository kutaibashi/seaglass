# Fetches what Windows itself doesn't have: the Zig compiler that builds Ghostty's
# engine, Microsoft's own terminal device, and the fonts. Each is compared with its sum.
#
#     tools\windows\get.ps1 zig conpty plex
#
# They go to tools\zig-windows, tools\conpty and tools\plex.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$tools = Split-Path $PSScriptRoot

function Get-Part($name, $address, $sum) {
    $place = Join-Path $tools "download-$name"
    New-Item -ItemType Directory -Force $place | Out-Null
    Invoke-WebRequest $address -OutFile "$place\it.zip"
    if ((Get-FileHash "$place\it.zip").Hash -ne $sum) { throw "$name is not what it should be" }
    Expand-Archive -Force "$place\it.zip" "$place\in"
    "$place\in"
}

switch ($args) {
    zig {
        if (Test-Path "$tools\zig-windows\zig.exe") { continue }
        $in = Get-Part zig https://ziglang.org/download/0.17.1/zig-x86_64-windows-0.17.1.zip b03f477a1943673e02aca0f570e8030dffd536ce1f45cbc4d3326ec31159562e
        Move-Item "$in\zig-x86_64-windows-0.17.1" "$tools\zig-windows"
    }
    conpty {
        $in = Get-Part conpty https://api.nuget.org/v3-flatcontainer/microsoft.windows.console.conpty/1.25.261109001/microsoft.windows.console.conpty.1.25.261109001.nupkg 3d77f535df848e44225c2a8912ac844fecb23f3057732b639f3034b587496f09
        New-Item -ItemType Directory -Force "$tools\conpty" | Out-Null
        Copy-Item "$in\runtimes\win-x64\native\conpty.dll", "$in\build\native\runtimes\x64\OpenConsole.exe" "$tools\conpty"
    }
    plex {
        New-Item -ItemType Directory -Force "$tools\plex" | Out-Null
        $mono = Get-Part mono 'https://github.com/IBM/plex/releases/download/%40ibm/plex-mono%401.1.0/ibm-plex-mono.zip' 4bfc936d0e1fd19db6327a3786eabdbc3dc0d464500576f6458f6706df68d26c
        $arabic = Get-Part arabic 'https://github.com/IBM/plex/releases/download/%40ibm/plex-sans-arabic%401.1.0/ibm-plex-sans-arabic.zip' f03915581aea37d82792c188b08064023a73494d679b8e19f85f5971db714013
        Get-ChildItem $mono, $arabic -Recurse -Include *.ttf, LICENSE.txt | Copy-Item -Destination "$tools\plex"
    }
    default { throw "There is no $_." }
}
Get-ChildItem $tools -Directory -Filter 'download-*' | Remove-Item -Recurse -Force
