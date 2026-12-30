# Goes through the program that tools\windows\build.ps1 made, on a computer where
# nobody uses Seaglass. The pictures come to build\pictures.
param([Parameter(Mandatory)] [string] $Qt)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..\..')
$place = "$PWD\build\try"
$pictures = "$PWD\build\pictures"
$person = "$PWD\build\person"
foreach ($folder in $place, $pictures, $person) {
    if (Test-Path $folder) { Remove-Item -Recurse -Force $folder }
}
Copy-Item build\seaglass-windows\Seaglass $place -Recurse
Copy-Item build\windows\seaglass-check.exe, "$Qt\bin\Qt6Test.dll" $place
New-Item -ItemType Directory $pictures, "$person\bin" | Out-Null
Copy-Item build\windows\claude.exe "$person\bin"

# Nothing of Qt but what stands beside the program, and our stand-in for Claude
# Code before the real one.
$env:Path = "$person\bin;" + (($env:Path -split ';' | Where-Object { $_ -notmatch '\\Qt\\' }) -join ';')
# The real Claude Code as well, if it can be had. It is asked nothing.
pwsh -NoProfile -Command 'Invoke-RestMethod https://claude.ai/install.ps1 | Invoke-Expression'
$run = Start-Process "$place\seaglass-check.exe" -ArgumentList "`"$pictures`" -o `"$pictures\result.txt,txt`"" -PassThru -NoNewWindow `
    -RedirectStandardError "$pictures\errors.txt"
# Otherwise it forgets how it ended.
$null = $run.Handle
$ended = $run.WaitForExit(480000)
# Its sessions go on, as they should, and hold on to the file with the results.
Get-Process seaglass-keeper -ErrorAction Ignore | Where-Object { $_.Path -like "$place\*" } | ForEach-Object {
    $_.Kill($true)
    $null = $_.WaitForExit(10000)
}
Get-Content -Encoding utf8 "$pictures\result.txt", "$pictures\errors.txt"
if (-not $ended) {
    $run.Kill()
    throw 'It did not come to an end.'
}
if ($run.ExitCode -ne 0) { throw "It ended with $($run.ExitCode)." }
