# Tries the built program on a throwaway Windows machine and takes pictures. For CI only: it changes user settings,
# and installs WinRust's bar (-Mode winrust) or NekoDrop itself (-Mode real).
param([Parameter(Mandatory)][string]$Exe, [string]$Fake, [string]$Out = 'shots', [ValidateSet('windows', 'winrust', 'real')][string]$Mode = 'windows')
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This is meant for CI.' }
New-Item -ItemType Directory -Force $Out | Out-Null
$Exe = (Resolve-Path $Exe).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32")] public static extern bool SetProcessDPIAware();
  [DllImport("user32")] public static extern bool SetCursorPos(int x, int y);
}
'@
[void][W]::SetProcessDPIAware()
$clock = [Diagnostics.Stopwatch]::StartNew()
Write-Host "UAC: $((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System').EnableLUA)"; whoami /groups | Select-String 'Mandatory Label'

function Check($what, $ok) { if ($ok) { Write-Host "ok   $what" } else { Shot 'failed'; throw "FAILED: $what" } }
function Until($what, [scriptblock]$test, $seconds = 15) {
    for ($i = 0; $i -lt $seconds * 5; $i++) { if (& $test) { Write-Host "ok   $what"; return }; Start-Sleep -Milliseconds 200 }
    Shot 'failed'; throw "FAILED: $what"
}
function Window { [W]::FindWindowW('NekoDropBar', [NullString]::Value) }
function Open { [W]::IsWindowVisible((Window)) }
function Shot($name) {
    $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($i)
    $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $i.Save("$((Resolve-Path $Out).Path)\$name.png"); $g.Dispose(); $i.Dispose()
}
function At($x, $y) { [IntPtr]($x -bor ($y -shl 16)) }
function Click($x, $y) { [void][W]::PostMessageW((Window), 0x202, [IntPtr]0, (At $x $y)) }
# what the tray sends: 0x400 for a click, 0x7B for a right click
function Tray($event, $x = 800, $y = 744) { [void][W]::PostMessageW((Window), 0x8001, (At $x $y), [IntPtr]($event -bor (1 -shl 16))) }

(New-Object -ComObject Shell.Application).MinimizeAll()
$note = [W]::FindWindowW('#32770', 'System Properties') # the runner's own message about its paging file
if ($note -ne [IntPtr]::Zero) { [void][W]::PostMessageW($note, 0x10, [IntPtr]0, [IntPtr]0) }
if ($Mode -ne 'windows') {
    New-Item -ItemType Directory -Force "$env:ProgramData\WinRust" | Out-Null
    Set-Content "$env:ProgramData\WinRust\tray-all.txt" 1
    $setup = "$env:RUNNER_TEMP\WinRust.exe"
    (New-Object Net.WebClient).DownloadFile('https://github.com/HuhDept/WinRust/releases/latest/download/WinRust.exe', $setup)
    # not -Wait: that also waits for the bar, which the installer starts and which never ends
    $r = Start-Process $setup 'install topbar --yes' -PassThru; [void]$r.Handle
    Check 'the WinRust installer ends' $r.WaitForExit(120000)
    Until 'the WinRust bar runs' { Get-Process topbar -ErrorAction SilentlyContinue } 40
}

if ($Mode -eq 'real') {
    & $Exe --check missing.txt; Until 'says that NekoDrop is missing' { (Test-Path missing.txt) -and (Get-Content missing.txt) -eq 'Missing' }
    $v = (Invoke-RestMethod https://api.github.com/repos/zheznanohana/nekodrop/releases/latest -Headers @{ Authorization = "Bearer $env:GH_TOKEN" })
    $a = $v.assets | Where-Object name -like '*-setup.exe' | Select-Object -First 1
    $setup = "$env:RUNNER_TEMP\nekodrop-setup.exe"
    (New-Object Net.WebClient).DownloadFile($a.browser_download_url, $setup)
    $r = Start-Process $setup '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LANG=en' -PassThru; [void]$r.Handle
    if ($r.WaitForExit(150000)) { Write-Host "$($a.name): exit code $($r.ExitCode)" } else { Shot 'setup'; throw 'FAILED: NekoDrop setup takes too long' }
    Get-ChildItem "$env:ProgramFiles\nekodrop\nekodrop*.exe" | ForEach-Object { Write-Host "  $($_.Name)" }
    Get-Process nekodrop -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
    & $Exe --check closed.txt; Until 'says that NekoDrop is closed' { (Test-Path closed.txt) -and (Get-Content closed.txt) -eq 'Closed' }
    & $Exe --quiet --show
    Until 'the panel opens' { Open }
    Start-Sleep 2; Shot 'real-closed'
    Click 170 185 # Start NekoDrop
    Until 'its button starts NekoDrop' { Get-Process nekodrop -ErrorAction SilentlyContinue } 20
    for ($i = 0; $i -lt 20; $i++) {
        Start-Sleep 1; & $Exe --check state.txt; Start-Sleep 1
        $state = Get-Content state.txt -ErrorAction SilentlyContinue
        if ($state -eq 'ReadOnly' -or $state -like 'Devices*') { break }
    }
    Write-Host "NekoDrop $($v.tag_name) answers: $state"
    Start-Sleep 2; Shot 'real-running'
    $list = "$env:APPDATA\topbar-hide-tray-icons.txt"
    Check 'NekoDrop is on the list of hidden icons' ((Get-Content $list) -like 'nekodrop.exe*')
    Check 'the real NekoDrop answers through its bridge' ($state -eq 'ReadOnly' -or $state -like 'Devices*')
    & $Exe --quit
    Until 'quits' { -not (Get-Process nekodrop-bar -ErrorAction SilentlyContinue) }
    Check 'the list is as before' (-not (Test-Path $list))
    Start-Sleep 3; Shot 'real-icon-back'
    # now with NekoDrop's icon there first, and two copies started at once
    & $Exe --quiet; & $Exe --quiet; Start-Sleep 4; Shot 'real-one-icon'
    Check 'two starts at once make one copy' (@(Get-Process nekodrop-bar).Count -eq 1)
    & $Exe --quit
    Until 'quits again' { -not (Get-Process nekodrop-bar -ErrorAction SilentlyContinue) }
    Check 'its bridge ends with it' (-not (Get-Process nekodrop-mcp -ErrorAction SilentlyContinue))
    Write-Host "all good after $([int]$clock.Elapsed.TotalSeconds) s"; exit 0
}

$dir = "$env:RUNNER_TEMP\fake"; New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item $Fake "$dir\nekodrop-mcp.exe"
function State($s) { Set-Content "$dir\state.txt" $s }
function Called($line) { (Test-Path "$dir\calls.txt") -and ((Get-Content "$dir\calls.txt") -contains $line) }
New-Item -ItemType Directory -Force "$env:APPDATA\NekoDrop Bar" | Out-Null
Set-Content "$env:APPDATA\NekoDrop Bar\nekodrop-bar.ini" "Alert=1`nNekoDropFolder=$dir"
[void][W]::SetCursorPos(20, 400)

State 'readonly'
& $Exe --quiet
Until 'starts' { (Window) -ne [IntPtr]::Zero }
$p = Get-Process nekodrop-bar
Start-Sleep 1
Check 'stays closed at first' (-not (Open))
Tray 0x400
Until 'a click on the tray icon opens it' { Open }
Start-Sleep 1; Shot 'readonly'
State 'nobody'; Start-Sleep 3; Shot 'nobody'
State 'devices'; Start-Sleep 2; Shot 'devices'
Click 304 76 # the clipboard button of the first device
Until 'sends the clipboard' { Called 'send_clipboard {"device":"a"}' }
Start-Sleep 3; Shot 'sending'
Click 304 76 # now the same place cancels
Until 'cancels' { Called 'transfer_cancel {"device":"a"}' }
Start-Sleep 1

$files = 1..3 | ForEach-Object { $f = "$env:RUNNER_TEMP\photo $_.jpg"; Set-Content $f 'x'; $f }
& $Exe --send $files[0] $files[1] $files[2]
Start-Sleep 1; Shot 'staged'
Click 100 170 # the second device: the first row starts at 86 now
$json = '{"device":"b","paths":[' + (($files | ForEach-Object { '"' + $_.Replace('\', '\\') + '"' }) -join ',') + ']}'
Until 'sends the files that waited' { Called "send_files $json" }
& $Exe --send $env:RUNNER_TEMP
Start-Sleep 1; Shot 'folder'
Check 'does not send a folder' ((Get-Content "$dir\calls.txt" | Where-Object { $_ -like 'send_files*' }).Count -le 1)

Tray 0x400
Until 'a second click closes it' { -not (Open) }
State 'asking'
Until 'alerts by itself for a request' { Open }
Click 240 119; Start-Sleep 1; Shot 'asking'
Check 'a click in that very moment does not accept it' (-not (Called 'receive_answer {"accept":true,"request":"rx"}'))
Click 240 119
Until 'accepts' { Called 'receive_answer {"accept":true,"request":"rx"}' }
Start-Sleep 2; Shot 'receiving'
Start-Sleep 5; Shot 'arrived'
Click 240 119
Until 'shows the file that arrived' { Called 'history_item {"id":"new","operation":"locate"}' }
Until 'closes the alert after that' { -not (Open) }
Tray 0x400; Until 'opens in full again' { Open }
State 'many'; Start-Sleep 2; Shot 'many'
Tray 0x7B 700 700; Start-Sleep 1; Shot 'menu'; [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 500
Check 'the menu closes the panel' (-not (Open))
Tray 0x400; Until 'opens again' { Open }
State 'off'; Start-Sleep 3; Shot 'off'
Get-Process nekodrop-mcp | Stop-Process -Force
State 'devices'
Until 'starts the bridge again after it died' { Get-Process nekodrop-mcp -ErrorAction SilentlyContinue }
Start-Sleep 2; Shot 'recovered'

$q = Get-Process nekodrop-bar
Check 'still the same process' ($q.Id -eq $p.Id)
Write-Host "memory $([math]::Round($q.PrivateMemorySize64 / 1MB, 1)) MB, processor $([math]::Round($q.TotalProcessorTime.TotalSeconds, 2)) s, handles $($q.HandleCount), exe $([math]::Round((Get-Item $Exe).Length / 1KB)) KB"
& $Exe --quit
Until 'quits when told to' { -not (Get-Process nekodrop-bar -ErrorAction SilentlyContinue) }
Check 'its bridge ends with it' (-not (Get-Process nekodrop-mcp -ErrorAction SilentlyContinue))
& $Exe --uninstall
Check 'no autostart entry is left' (-not (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue).'NekoDrop Bar')
Write-Host "all good after $([int]$clock.Elapsed.TotalSeconds) s"
