# PowerShell reads this after the person's own profile.
#
# It tells the terminal where prompts, typed commands and their output begin,
# how each command ended, and which folder the shell is in. It changes no file.

$global:__terminal = @{
    # The marks carry a secret, so that no program can pass for this shell.
    Mark       = $env:SEAGLASS_MARK
    File       = $env:SEAGLASS_ACCOUNT
    OwnAccount = $env:CLAUDE_CONFIG_DIR
    Account    = ''
    Folder     = ''
    Follows    = $env:SEAGLASS_FOLLOWS
    Looked     = $false
    Running    = $false
    Error      = $null
    Read       = $null
    Prompt     = $function:prompt
    Escape     = [string][char]27
    Bell       = [string][char]7
}
Remove-Item Env:SEAGLASS_MARK, Env:SEAGLASS_ACCOUNT, Env:SEAGLASS_FOLLOWS -ErrorAction Ignore

# Claude Code draws pictures by itself only in terminals that it knows. Whoever
# has set one of these to 0 in their profile gets no pictures.
if ($null -eq $env:CLAUDE_CODE_IMAGE_THUMBNAILS) { $env:CLAUDE_CODE_IMAGE_THUMBNAILS = '1' }
if ($null -eq $env:CLAUDE_CODE_FORCE_TERMINAL_IMAGES) { $env:CLAUDE_CODE_FORCE_TERMINAL_IMAGES = '1' }

# The account of Claude Code that this session's project uses stands in a file.
# Nothing in it means the shell's own. The terminal changes the file at any time,
# so it is looked at before each command.
function global:__terminal_choose_account {
    $terminal = $global:__terminal
    if (-not $terminal.File) { return }
    $account = ''
    try { $account = [IO.File]::ReadAllText($terminal.File).TrimEnd([char]0) } catch { }
    if ($account -eq $terminal.Account) { return }
    $terminal.Account = $account
    if (-not $account) { $account = $terminal.OwnAccount }
    # Claude Code finds its usual folder only when nothing is set.
    if (-not $account -or $account -eq (Join-Path $HOME '.claude')) {
        Remove-Item Env:CLAUDE_CONFIG_DIR -ErrorAction Ignore
    } else {
        $env:CLAUDE_CONFIG_DIR = $account
    }
}
__terminal_choose_account

function global:__terminal_mark([string] $words) {
    $terminal = $global:__terminal
    "$($terminal.Escape)]133;$words;mark=$($terminal.Mark)$($terminal.Bell)"
}

# Runs when a line was typed, just before it is carried out.
function global:__terminal_started([string] $line) {
    __terminal_choose_account
    $told = ''
    # One that begins with a blank stays the person's own. Too long a text is left
    # out, because half a command is another one.
    if ($line -notmatch '^\s' -and $line.Length -le 4000) {
        try { $told = [Uri]::EscapeDataString($line) } catch { }
    }
    $global:__terminal.Running = $true
    $global:__terminal.Error = if ($global:Error.Count) { $global:Error[0] }
    [Console]::Write((__terminal_mark "C;cmdline_url=$told"))
}

# Where no script files are allowed, the module that reads lines isn't loaded, and
# with it go the colours, the history and our mark. The library in it is allowed.
function global:__terminal_find_reader {
    if ($global:__terminal.Looked) { return }
    $global:__terminal.Looked = $true
    try {
        $place = (Get-Module PSReadLine -ListAvailable | Select-Object -First 1).ModuleBase
        $library = Get-ChildItem -LiteralPath $place -Filter 'Microsoft.PowerShell.PSReadLine*.dll' |
            Where-Object Name -NotLike '*Polyfiller*' | Select-Object -First 1
        Import-Module $library.FullName -Global -ErrorAction Stop
    } catch { }
    $reader = 'Microsoft.PowerShell.PSConsoleReadLine' -as [type]
    if ($reader) {
        $short = $reader.GetMethods() | Where-Object { $_.Name -eq 'ReadLine' -and $_.GetParameters().Count -eq 2 }
        if ($short) {
            function global:PSConsoleHostReadLine {
                [Microsoft.PowerShell.PSConsoleReadLine]::ReadLine($Host.Runspace, $ExecutionContext)
            }
        } else {
            # Newer ones also want to hear how the last command ended.
            function global:PSConsoleHostReadLine {
                [Microsoft.PowerShell.PSConsoleReadLine]::ReadLine($Host.Runspace, $ExecutionContext, $true)
            }
        }
    } else {
        function global:PSConsoleHostReadLine { $Host.UI.ReadLine() }
    }
}

function global:__terminal_set_keys {
    try {
        # The terminal presses this key, which no keyboard has, to empty the line.
        Set-PSReadLineKeyHandler -Chord 'F24' -ScriptBlock {
            [Microsoft.PowerShell.PSConsoleReadLine]::RevertLine()
        }
    } catch { }
    try {
        # The terminal reads what is typed from the screen, and would take what is only
        # proposed for typed.
        if ($global:__terminal.Follows) { Set-PSReadLineOption -PredictionSource None }
    } catch { }
}

function global:prompt {
    # These two come first: everything else changes them.
    $worked = $global:?
    $code = $global:LASTEXITCODE
    $terminal = $global:__terminal
    $told = ''
    if ($terminal.Running) {
        $terminal.Running = $false
        $newest = if ($global:Error.Count) { $global:Error[0] }
        $ended = 0
        if (-not $worked) {
            $ended = 1
            if ([object]::ReferenceEquals($newest, $terminal.Error)) {
                # No fault of PowerShell's own: a program ended with this number.
                if ($code) { $ended = $code }
            } elseif ("$($newest.FullyQualifiedErrorId)" -like 'CommandNotFound*') {
                $ended = 127
            }
        }
        $told += __terminal_mark "D;$ended"
    }
    $place = $executionContext.SessionState.Path.CurrentLocation
    if ($place.Provider.Name -eq 'FileSystem' -and $place.ProviderPath -ne $terminal.Folder) {
        $terminal.Folder = $place.ProviderPath
        # One on another computer is told as well, and the terminal takes no notice.
        $address = $terminal.Folder.Replace('\', '/')
        try {
            $told += "$($terminal.Escape)]7;file:///$([Uri]::EscapeDataString($address))$($terminal.Bell)"
        } catch { }
    }
    if (-not $function:PSConsoleHostReadLine) { __terminal_find_reader }
    # The module that reads lines may be loaded late, or anew.
    if ($function:PSConsoleHostReadLine -and "$function:PSConsoleHostReadLine" -notlike '*__terminal_started*') {
        $terminal.Read = $function:PSConsoleHostReadLine
        __terminal_set_keys
        function global:PSConsoleHostReadLine {
            $line = & $global:__terminal.Read
            if ("$line".Trim()) { __terminal_started $line }
            $line
        }
    }
    $told += __terminal_mark 'A;redraw=0'
    # The person's prompt may look at how the last command ended.
    $global:LASTEXITCODE = $code
    if (-not $worked) { Write-Error 'failed' -ErrorAction Ignore }
    $own = (& $terminal.Prompt) -join "`n"
    if (-not $own) { $own = 'PS> ' }
    $global:LASTEXITCODE = $code
    $told + $own + "$($terminal.Escape)]133;B$($terminal.Bell)"
}
