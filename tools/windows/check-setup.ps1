# Installs Seaglass with the installer that tools\windows\build.ps1 made, installs
# it again while a session goes on, and removes it. For a computer where nobody
# uses Seaglass. The pictures come to build\pictures.
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..\..')
$pictures = "$PWD\build\pictures"
New-Item -ItemType Directory -Force $pictures | Out-Null
$setup = Get-ChildItem build\seaglass-windows\Seaglass-*-Windows-Setup.exe
$place = "$env:LOCALAPPDATA\Programs\Seaglass"
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{8C1B7C52-6B0B-4C0F-9E53-5D0E6E6A7C41}_is1'
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Seaglass.lnk"
$known = 'HKCU:\Software\Classes\AppUserModelId\io.github.kutaibashi.Seaglass'
$settings = "$env:LOCALAPPDATA\seaglass"
if (Test-Path $place) { throw 'Somebody has it here already.' }

function Test-That($what, $holds) {
    if (-not $holds) { throw "not so: $what" }
    "ok      $what"
}
function Wait-For($what, $seconds, $test) {
    foreach ($try in 1..($seconds * 4)) {
        if (& $test) { return Test-That $what $true }
        Start-Sleep -Milliseconds 250
    }
    Test-That $what $false
}
function Invoke-Setup($file, $log) {
    $run = Start-Process $file -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$pictures\$log`"" -PassThru
    $null = $run.Handle
    if (-not $run.WaitForExit(180000)) { $run.Kill(); throw "$file does not come to an end" }
    $run.ExitCode
}
function Get-Ours($name) {
    @(Get-Process $name -ErrorAction Ignore | Where-Object { $_.Path -like "$place\*" })
}
function Save-Screen($name) {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $size = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = [System.Drawing.Bitmap]::new($size.Width, $size.Height)
    $pen = [System.Drawing.Graphics]::FromImage($picture)
    $pen.CopyFromScreen($size.Location, [System.Drawing.Point]::Empty, $size.Size)
    $picture.Save("$pictures\$name.png")
}

# How it looks, in both languages. A picture is no reason to fail.
foreach ($language in 'en', 'ar') {
    $run = Start-Process $setup -ArgumentList "/LANG=$language" -PassThru
    Start-Sleep 6
    try { Save-Screen "setup-$language" } catch { "no picture: $_" }
    Get-Process | Where-Object { $_.ProcessName -like 'Seaglass-*-Windows-Setup*' } | Stop-Process -Force
}

# For the first time.
Test-That 'it installs without a question' ((Invoke-Setup $setup 'setup-first.txt') -eq 0)
foreach ($needed in 'seaglass.exe', 'seaglass-keeper.exe', 'conpty.dll', 'OpenConsole.exe', 'vcruntime140.dll', 'fonts', 'voice', 'qml', 'LICENSE.txt', 'OTHERS.txt') {
    if (-not (Test-Path "$place\$needed")) { throw "$needed is missing" }
}
Test-That 'everything is there' $true
Test-That 'it is in the menu' (Test-Path $menu)
$about = Get-ItemProperty $entry
Test-That 'Windows lists it, with its version' ($about.DisplayName -eq 'Seaglass' -and $setup.Name -eq "Seaglass-$($about.DisplayVersion)-Windows-Setup.exe")

# Its window opens, and the session goes on when it closes.
$window = Start-Process $menu -PassThru -ErrorAction Ignore
Wait-For 'it opens from the menu' 30 { Get-Ours seaglass | Where-Object { $_.MainWindowHandle -ne 0 } }
Wait-For 'a session runs' 30 { Get-Ours seaglass-keeper }
Start-Sleep 3
try { Save-Screen 'setup-opened' } catch { "no picture: $_" }
Test-That 'it does not install over an open window' ((Invoke-Setup $setup 'setup-open.txt') -ne 0)
Get-Ours seaglass | ForEach-Object { $null = $_.CloseMainWindow() }
Wait-For 'its window closes' 20 { -not (Get-Ours seaglass) }
$keepers = (Get-Ours seaglass-keeper).Id | Sort-Object
Test-That 'the session goes on' ($keepers.Count -gt 0)

# A newer version comes while it does.
Test-That 'it installs again beside a session that goes on' ((Invoke-Setup $setup 'setup-again.txt') -eq 0)
Test-That 'that session still goes on' (-not (Compare-Object $keepers @((Get-Process -Id $keepers -ErrorAction Ignore).Id | Sort-Object)))
Test-That 'the new files are there' ((Test-Path "$place\seaglass-keeper.exe") -and (Test-Path "$place\*.gone-1"))
$null = Start-Process $menu -PassThru -ErrorAction Ignore
Wait-For 'it opens again' 30 { Get-Ours seaglass | Where-Object { $_.MainWindowHandle -ne 0 } }
Start-Sleep 5
Test-That 'it takes the session up again and starts no other' (@(Get-Process seaglass-keeper).Count -eq @($keepers).Count)
try { Save-Screen 'setup-taken-up' } catch { "no picture: $_" }
Get-Ours seaglass | ForEach-Object { $null = $_.CloseMainWindow() }
Wait-For 'its window closes again' 20 { -not (Get-Ours seaglass) }

# And it goes.
Test-That 'it can be removed' ((Invoke-Setup "$place\unins000.exe" 'setup-removed.txt') -eq 0)
Wait-For 'nothing of it is left' 20 { -not (Test-Path $place) }
Test-That 'nothing of it runs' (-not (Get-Process seaglass-keeper -ErrorAction Ignore))
Test-That 'the menu and the list are as before' (-not (Test-Path $menu) -and -not (Test-Path $entry) -and -not (Test-Path $known))
Test-That 'the settings and sessions stay' (Test-Path $settings)
'the installer is good'
