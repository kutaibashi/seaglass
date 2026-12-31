# Fetches what Windows itself doesn't have: the Zig compiler that builds Ghostty's
# engine, Microsoft's own terminal device, and the fonts. Each is compared with its sum.
#
#     tools\windows\get.ps1 zig conpty fonts
#
# They go to tools\zig-windows, tools\conpty and tools\fonts.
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
    fonts {
        $place = "$tools\fonts"
        New-Item -ItemType Directory -Force $place | Out-Null
        $plex = 'https://github.com/IBM/plex/releases/download/%40ibm'
        $parts = @(
            @('mono', "$plex/plex-mono%401.1.0/ibm-plex-mono.zip", '4bfc936d0e1fd19db6327a3786eabdbc3dc0d464500576f6458f6706df68d26c'),
            @('sans', "$plex/plex-sans%401.1.0/ibm-plex-sans.zip", 'fb365d910566e6d199cc2c15579a7dd9a267128e18431a394ed81f1970c69200'),
            @('arabic', "$plex/plex-sans-arabic%401.1.0/ibm-plex-sans-arabic.zip", 'f03915581aea37d82792c188b08064023a73494d679b8e19f85f5971db714013'),
            @('naskh', 'https://github.com/notofonts/arabic/releases/download/NotoNaskhArabic-v2.021/NotoNaskhArabic-v2.021.zip', '6c050ab9bd087d69b733c505a7576e60c528c2f33cd7b91005a5bd7da4514032'),
            # The signs of programs, such as those of Claude Code. Windows has narrower ones.
            @('signs', 'https://github.com/dejavu-fonts/dejavu-fonts/releases/download/version_2_37/dejavu-fonts-ttf-2.37.zip', '7576310b219e04159d35ff61dd4a4ec4cdba4f35c00e002a136f00e96a908b0a'),
            @('symbols', 'https://github.com/notofonts/symbols/releases/download/NotoSansSymbols2-v2.008/NotoSansSymbols2-v2.008.zip', '346c930bbe8eb946701a05c54e9c11a2094dee1d93c387bf1771c0a3e335688f')
        )
        foreach ($part in $parts) {
            $in = Get-Part @part
            # The four that the program uses, and those that slant. Not the ones without hints.
            Get-ChildItem $in -Recurse -Filter *.ttf |
                Where-Object { $_.BaseName -match '^DejaVuSansMono(-Bold)?$|^(?!DejaVu).*-(Regular|Medium|SemiBold|Bold)?(Italic)?$' -and $_.FullName -notmatch '\\(unhinted|full|googlefonts)\\' } |
                Copy-Item -Destination $place
            Get-ChildItem $in -Recurse -Include LICENSE.txt, OFL.txt, LICENSE | Select-Object -First 1 |
                Copy-Item -Destination "$place\LICENSE-$($part[0]).txt"
        }
    }
    default { throw "There is no $_." }
}
Get-ChildItem $tools -Directory -Filter 'download-*' | Remove-Item -Recurse -Force
