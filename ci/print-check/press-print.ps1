# Waraq release print check, the exe part, for SlidesWaraq (Windows PowerShell 5.1: it needs UI Automation).
# Taken from SheetsWaraq's ci/print-check/press-print.ps1 (d0a8f022) and fitted to Slides.
#
# Drives the SHIPPED exe the way a person does, with no switch in the exe:
# starts it with a presentation, sizes the window, switches the interface to Arabic, opens read-only if
# the licence card asks (printing is allowed there), then one part:
#   -Part english: File > Print > the page's Print button          -> printed-1-button.pdf;
#                  back to the slide, Ctrl+P (physical keys), Print -> printed-2-ctrlp-english.pdf;
#   -Part arabic:  the Arabic keyboard (0401) is the default input language before the program starts
#                  (as an Arabic user has it); Ctrl+P, Print        -> printed-3-ctrlp-arabic.pdf;
#                  back to the slide, Ctrl+P again, Print           -> printed-4-ctrlp-arabic-again.pdf;
#   -Part cancel:  a heavy presentation; Print, then the page's «Cancel printing» while the job runs,
#                  with a picture of the button and of what the program says after. It passes only when
#                  the program says the print was cancelled and nothing reached the file printer; a job
#                  already in the queue offers no Cancel, so missing the button fails too.
#   -Part range:   File > Print; «Slides» 2-3 and «Copies» 2 typed as a person types them, Print
#                                                                   -> range-2-3-copies-2.pdf (4 pages).
#   -Part quit:    the window's close (WM_CLOSE) with one window, then with two (the exe started a second
#                  time), timing quit to the end of every SlidesWaraq process. It reports; it fails only when
#                  the program has not ended 60 s after the close.
# Ctrl+P counts as opening Print only when the program's own log shows the P key AND the Back entry
# is there (the accessibility tree can lag a frame behind the screen).
# Saves a picture of every step for the design gate.
#
# The printer is setup-file-printer.ps1's file printer, made the default first. Names come from the
# accessibility tree (AccessKit -> UI Automation), in either language.
param(
    [Parameter(Mandatory)] [string] $Exe,
    [Parameter(Mandatory)] [string] $Deck,
    [Parameter(Mandatory)] [string] $Pictures,
    [Parameter(Mandatory)] [ValidateSet('english', 'arabic', 'cancel', 'range', 'quit')] [string] $Part,
    [string] $Printer = $env:WARAQ_CI_PRINTER,
    [string] $PrintFile = $env:WARAQ_CI_PRINT_FILE
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class WaraqNative {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool repaint);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
    [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr LoadKeyboardLayout(string id, uint flags);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr pid);
    [DllImport("user32.dll")] public static extern IntPtr GetKeyboardLayout(uint thread);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint action, uint param, ref IntPtr value, uint flags);
}
"@
[WaraqNative]::SetProcessDPIAware() | Out-Null
$AE = [System.Windows.Automation.AutomationElement]
New-Item -ItemType Directory -Force $Pictures | Out-Null

function Wait-Until([scriptblock] $Test, [int] $Seconds, [string] $What) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline) {
        $r = & $Test
        if ($r) { return $r }
        Start-Sleep -Milliseconds 500
    }
    throw "timed out after $Seconds s waiting for $What"
}

function Window-Rect {
    $r = New-Object WaraqNative+RECT
    [WaraqNative]::GetWindowRect($script:hwnd, [ref] $r) | Out-Null
    $r
}

function Save-Picture([string] $Name) {
    $r = Window-Rect
    $w = $r.Right - $r.Left; $h = $r.Bottom - $r.Top
    $bmp = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($r.Left, $r.Top, 0, 0, $bmp.Size)
    $bmp.Save((Join-Path $Pictures "$Part-$Name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
    Write-Output "picture: $Part-$Name.png"
}

# A name as a person reads it: no Arabic diacritics, no access-key marks, trimmed.
function Plain([string] $Name) {
    if (-not $Name) { return '' }
    ($Name -replace '[\u064B-\u0652\u0670&]', '').Trim()
}

# Every element of the window with a name and a place on screen. The app draws only when something
# happens, and AccessKit sends its tree on the next frame after the first query: a pointer move over
# the window gives it that frame.
function All-Named {
    $r = Window-Rect
    $script:jiggle = -$script:jiggle
    [WaraqNative]::SetCursorPos([int](($r.Left + $r.Right) / 2) + $script:jiggle, $r.Bottom - 60) | Out-Null
    Start-Sleep -Milliseconds 150
    $root = $AE::FromHandle($script:hwnd)
    @($root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)) |
        Where-Object { $_.Current.Name -and -not $_.Current.BoundingRectangle.IsEmpty -and $_.Current.BoundingRectangle.Width -gt 0 }
}

# The elements named one of $Names: the same name first, else a name that holds it. Never the title
# bar's own buttons (its quick-access Print is not the File menu's Print).
function Find-All([string[]] $Names) {
    $top = (Window-Rect).Top
    $all = @(All-Named | Where-Object { $_.Current.BoundingRectangle.Bottom -gt $top + 42 })
    $script:lastSeen = $all
    $want = $Names | ForEach-Object { Plain $_ }
    $same = @($all | Where-Object { $want -contains (Plain $_.Current.Name) })
    if ($same.Count) { return $same }
    @($all | Where-Object { $n = Plain $_.Current.Name; @($want | Where-Object { $n.Contains($_) }).Count -gt 0 })
}

function Save-Seen {
    try {
        $root = $AE::FromHandle($script:hwnd)
        $c = $root.Current
        $script:rootInfo = @(("root: {0} '{1}' class '{2}' framework '{3}' pid {4}" -f $c.ControlType.ProgrammaticName, $c.Name, $c.ClassName, $c.FrameworkId, $c.ProcessId))
    } catch { $script:rootInfo = @("root: $_") }
    $lines = @($script:lastSeen | ForEach-Object { $b = $_.Current.BoundingRectangle; "{0}`t{1}`t{2:0},{3:0} {4:0}x{5:0}" -f $_.Current.ControlType.ProgrammaticName, $_.Current.Name, $b.X, $b.Y, $b.Width, $b.Height })
    [System.IO.File]::WriteAllLines((Join-Path $Pictures "$Part-exe-uia-names.txt"), [string[]] (@("$($lines.Count) named elements") + $script:rootInfo + $lines), (New-Object System.Text.UTF8Encoding $false))
}

function Find-One([string[]] $Names, [int] $Seconds = 30) {
    Wait-Until { $all = @(Find-All $Names); if ($all.Count) { $all[0] } else { $null } } $Seconds ($Names -join ' / ')
}

# The Print page's own Print button: a button named Print that is not the File menu's Print entry
# (the entry we clicked, whose rectangle is kept) and not a heading.
function Find-Print-Button([int] $Seconds = 30) {
    Wait-Until {
        $nav = $script:navPrint
        $buttons = @(Find-All @('طباعة', 'Print') | Where-Object {
            $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -and
            -not ($nav -and [Math]::Abs($_.Current.BoundingRectangle.X - $nav.X) -lt 4 -and [Math]::Abs($_.Current.BoundingRectangle.Y - $nav.Y) -lt 4)
        })
        # The File menu's own Print entry is a wide row; the page's button is the small square one
        # (after Ctrl+P no entry was clicked, so its rectangle is not known).
        if ($buttons.Count) { $buttons | Sort-Object { $_.Current.BoundingRectangle.Width * $_.Current.BoundingRectangle.Height } | Select-Object -First 1 } else { $null }
    } $Seconds 'the Print page''s Print button'
}

function Click([System.Windows.Automation.AutomationElement] $El) {
    [WaraqNative]::SetForegroundWindow($script:hwnd) | Out-Null
    $b = $El.Current.BoundingRectangle
    [WaraqNative]::SetCursorPos([int]($b.X + $b.Width / 2), [int]($b.Y + $b.Height / 2)) | Out-Null
    Start-Sleep -Milliseconds 150
    [WaraqNative]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 60
    [WaraqNative]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 900
}

function Press-Scan([byte] $Scan, [switch] $Up) {
    $flags = 0x0008; if ($Up) { $flags = $flags -bor 0x0002 }
    [WaraqNative]::keybd_event(0, $Scan, $flags, [UIntPtr]::Zero)
}

function Wait-Printed([string] $Keep) {
    $file = Wait-Until {
        if (-not (Test-Path $PrintFile)) { return $null }
        $len = (Get-Item $PrintFile).Length
        if ($len -gt 0 -and $len -eq $script:lastLen) {
            $bytes = [System.IO.File]::ReadAllBytes($PrintFile)
            $tail = [System.Text.Encoding]::ASCII.GetString($bytes, [Math]::Max(0, $bytes.Length - 32), [Math]::Min(32, $bytes.Length))
            if ($tail.TrimEnd() -match '%%EOF$') { return $PrintFile }
        }
        $script:lastLen = $len
        $null
    } 180 "the file printer's PDF"
    Copy-Item $file $Keep -Force
    Remove-Item $PrintFile -Force
    $script:lastLen = -1
    Write-Output "printed: $Keep ($((Get-Item $Keep).Length) bytes)"
}

function Log-File {
    Get-ChildItem -Path $env:APPDATA, $env:LOCALAPPDATA -Recurse -Filter 'slideswaraq.log' -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
}

# How many P key presses the program's own log has seen (egui-winit's trace).
function Keys-Seen {
    $f = Log-File
    if (-not $f) { return -1 }
    @(Get-Content $f.FullName -Encoding UTF8 | Select-String -SimpleMatch 'physical Code(KeyP)').Count
}

# Whether Ctrl+P opened File on its Print page: the P key is in the program's log AND the Back
# entry is there.
function Print-Page-Open([int] $KeysBefore) {
    (Keys-Seen) -gt $KeysBefore -and @(Find-All @('رجوع', 'Back')).Count -gt 0
}

# Escape to the slide and a click in the empty space beside it, so the canvas has the keyboard.
function Back-To-Slide {
    [WaraqNative]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero); [WaraqNative]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
    Start-Sleep -Seconds 1
    $r = Window-Rect
    [WaraqNative]::SetForegroundWindow($script:hwnd) | Out-Null
    [WaraqNative]::SetCursorPos($r.Left + [int](($r.Right - $r.Left) / 2), $r.Bottom - 90) | Out-Null
    [WaraqNative]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero); [WaraqNative]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Seconds 1
}

# Ctrl+P as a keyboard sends it (scan codes: the layout picks the character), then as virtual keys
# if that did nothing. Returns how it opened Print, or $null.
function Try-CtrlP([string] $Tag) {
    [WaraqNative]::SetForegroundWindow($script:hwnd) | Out-Null
    $fg = [WaraqNative]::GetForegroundWindow()
    Write-Host ("{0} keyboard: the foreground window is {1}" -f $Tag, $(if ($fg -eq $script:hwnd) { 'the program' } else { "another window (0x{0:X})" -f $fg.ToInt64() }))
    $before = Keys-Seen
    Press-Scan 0x1D; Press-Scan 0x19; Start-Sleep -Milliseconds 80; Press-Scan 0x19 -Up; Press-Scan 0x1D -Up
    Start-Sleep -Seconds 3
    Save-Picture "exe-ctrlp-$Tag" | Out-Host
    if (Print-Page-Open $before) { Write-Host "${Tag}: P presses in the log $before -> $(Keys-Seen)"; return 'scan codes' }
    [WaraqNative]::keybd_event(0x11, 0x1D, 0, [UIntPtr]::Zero); [WaraqNative]::keybd_event(0x50, 0x19, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 80
    [WaraqNative]::keybd_event(0x50, 0x19, 2, [UIntPtr]::Zero); [WaraqNative]::keybd_event(0x11, 0x1D, 2, [UIntPtr]::Zero)
    Start-Sleep -Seconds 3
    Save-Picture "exe-ctrlp-$Tag-vk" | Out-Host
    if (Print-Page-Open $before) { Write-Host "${Tag}: P presses in the log $before -> $(Keys-Seen)"; return 'virtual keys' }
    $null
}

# A text or number field by its name (the field, not its label): click it, select all, type the
# characters as virtual keys (digits and '-' are the same on every layout we start), then Tab.
function Type-In-Field([string[]] $Names, [string] $Text) {
    $field = Wait-Until {
        $all = @(Find-All $Names | Where-Object { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit -or $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Spinner })
        if ($all.Count) { $all[0] } else { $null }
    } 20 ("the field " + ($Names -join ' / '))
    Click $field
    [WaraqNative]::keybd_event(0x11, 0x1D, 0, [UIntPtr]::Zero); [WaraqNative]::keybd_event(0x41, 0x1E, 0, [UIntPtr]::Zero)
    [WaraqNative]::keybd_event(0x41, 0x1E, 2, [UIntPtr]::Zero); [WaraqNative]::keybd_event(0x11, 0x1D, 2, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 200
    foreach ($ch in $Text.ToCharArray()) {
        $vk = if ($ch -eq '-') { 0xBD } else { [byte][char]$ch }
        [WaraqNative]::keybd_event([byte]$vk, 0, 0, [UIntPtr]::Zero); [WaraqNative]::keybd_event([byte]$vk, 0, 2, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 120
    }
    [WaraqNative]::keybd_event(0x09, 0x0F, 0, [UIntPtr]::Zero); [WaraqNative]::keybd_event(0x09, 0x0F, 2, [UIntPtr]::Zero)
    Start-Sleep -Seconds 1
    Write-Output ("typed '{0}' into {1}" -f $Text, ($Names -join ' / '))
}

function Print-Now([string] $Keep, [string] $Picture) {
    Start-Sleep -Seconds 2
    Save-Picture "$Picture-page" | Out-Host
    Click (Find-Print-Button 20)
    Wait-Printed (Join-Path $Pictures $Keep)
    Save-Picture "$Picture-after" | Out-Host
}

if (-not $Printer -or -not $PrintFile) { throw 'run setup-file-printer.ps1 first (WARAQ_CI_PRINTER, WARAQ_CI_PRINT_FILE)' }
Get-CimInstance Win32_Printer -Filter "Name='$Printer'" | Invoke-CimMethod -MethodName SetDefaultPrinter | Out-Null
Remove-Item $PrintFile -Force -ErrorAction SilentlyContinue
$script:lastLen = -1
$script:lastSeen = @()
$script:jiggle = 7
$script:rootInfo = @()
$script:navPrint = $null

$env:RUST_LOG = 'info,egui_winit=trace'
if ($Part -eq 'arabic') {
    # SPI_SETDEFAULTINPUTLANG: the default input language for new threads. Switching a running
    # window's layout left the runner delivering no key at all (SheetsWaraq, bcf6fef3).
    # SPI alone left new windows on 0409 on the runner: the Arabic keyboard must first be in the
    # user's language list, and the default input method set the way Settings sets it.
    $list = New-WinUserLanguageList 'ar-SA'
    $list[0].InputMethodTips.Clear(); $list[0].InputMethodTips.Add('0401:00000401')
    $list.Add('en-US')
    Set-WinUserLanguageList $list -Force
    Set-WinDefaultInputMethodOverride -InputTip '0401:00000401'
    $hklArabic = [WaraqNative]::LoadKeyboardLayout('00000401', 1)
    if (-not [WaraqNative]::SystemParametersInfo(0x005A, 0, [ref] $hklArabic, 2)) { throw 'could not make the Arabic keyboard the default' }
    Write-Output "languages: $((Get-WinUserLanguageList | ForEach-Object { $_.LanguageTag + ' ' + ($_.InputMethodTips -join ',') }) -join '; '); default input: $((Get-WinDefaultInputMethodOverride).InputMethodTip)"
}
$proc = Start-Process -FilePath $Exe -ArgumentList "`"$Deck`"" -PassThru
# The program's visible top-level window (not winit's hidden event-target window).
function App-Window {
    $proc.Refresh()
    if ($proc.HasExited) { throw "the exe exited ($($proc.ExitCode))" }
    $cond = New-Object System.Windows.Automation.PropertyCondition($AE::ProcessIdProperty, $proc.Id)
    $wins = @([System.Windows.Automation.AutomationElement]::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, $cond)) |
        Where-Object { $_.Current.ClassName -ne 'Winit Thread Event Target' -and $_.Current.Name -and -not $_.Current.BoundingRectangle.IsEmpty } |
        Sort-Object { $_.Current.BoundingRectangle.Width * $_.Current.BoundingRectangle.Height } -Descending
    if ($wins) { Write-Output ("window: '{0}' class '{1}'" -f $wins[0].Current.Name, $wins[0].Current.ClassName) | Out-Host; [IntPtr] $wins[0].Current.NativeWindowHandle }
}
$script:hwnd = Wait-Until { App-Window } 90 'the exe window'
[WaraqNative]::ShowWindow($script:hwnd, 9) | Out-Null
Add-Type -AssemblyName System.Windows.Forms
$area = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
$W = [Math]::Min(1400, $area.Width); $H = [Math]::Min(820, $area.Height)
Write-Output "screen work area $($area.Width) x $($area.Height); window $W x $H"
[WaraqNative]::MoveWindow($script:hwnd, 0, 0, $W, $H, $true) | Out-Null
Start-Sleep -Seconds 6
Save-Picture 'exe-01-start'
try { $n = Wait-Until { $c = @(All-Named).Count; if ($c -gt 20) { $c } } 30 'the accessibility tree'; Write-Output "accessibility tree: $n named elements" } catch { Write-Output "accessibility tree: $_" }
$script:lastSeen = @(All-Named); Save-Seen

try {
    $ro = $null
    try { $ro = Find-One @('تابع للقراءة فقط', 'Continue read-only', 'افتح للقراءة فقط', 'Open read-only') 20 } catch { Write-Output 'no licence card' }
    if ($ro) { Save-Picture 'exe-02-licence-card'; Click $ro }
    # The Arabic interface: the title bar's language button (it sits in the title bar, so it is
    # looked up without Find-All's title-bar rule).
    try {
        $lang = Wait-Until { @(All-Named | Where-Object { (Plain $_.Current.Name) -eq 'العربية' })[0] } 10 'the language button'
        Click $lang
    } catch { Write-Output 'no language button' }
    Start-Sleep -Seconds 2
    Save-Picture 'exe-03-deck-ar'
    foreach ($w in 900, 760) {
        [WaraqNative]::MoveWindow($script:hwnd, 0, 0, $w, $H, $true) | Out-Null
        Start-Sleep -Seconds 2
        Save-Picture "exe-narrow-$w"
    }
    [WaraqNative]::MoveWindow($script:hwnd, 0, 0, $W, $H, $true) | Out-Null
    Start-Sleep -Seconds 2

    if ($Part -eq 'english') {
        # File > Print > Print.
        Click (Find-One @('ملف', 'File'))
        Save-Picture 'exe-file-home'
        $entry = Find-One @('طباعة', 'Print')
        $script:navPrint = $entry.Current.BoundingRectangle
        Click $entry
        Print-Now 'printed-1-button.pdf' 'exe-1-button'
        # Back to the slide; Ctrl+P on the English keyboard; Print again in the same session.
        Back-To-Slide
        $english = Try-CtrlP 'english'
        if (-not $english) { throw "Ctrl+P on the English keyboard did not open Print (P presses in the log: $(Keys-Seen))" }
        Write-Output "Ctrl+P on the English keyboard ($english) opened Print"
        Print-Now 'printed-2-ctrlp-english.pdf' 'exe-2-ctrlp-english'
        Write-Output 'press-print english: two prints in one session'
    } elseif ($Part -eq 'arabic') {
        $thread = [WaraqNative]::GetWindowThreadProcessId($script:hwnd, [IntPtr]::Zero)
        $layout = ([WaraqNative]::GetKeyboardLayout($thread).ToInt64() -band 0xFFFF)
        Write-Output ("keyboard layout of the window: 0x{0:X4}" -f $layout)
        if ($layout -ne 0x0401) {
            [WaraqNative]::PostMessage($script:hwnd, 0x0050, [IntPtr]::Zero, $hklArabic) | Out-Null   # WM_INPUTLANGCHANGEREQUEST
            Start-Sleep -Seconds 2
            $layout = ([WaraqNative]::GetKeyboardLayout($thread).ToInt64() -band 0xFFFF)
            Write-Output ("keyboard layout after asking the window: 0x{0:X4}" -f $layout)
        }
        if ($layout -ne 0x0401) { throw ("the window's keyboard is 0x{0:X4}, not Arabic (0x0401): the fault is in the script" -f $layout) }
        foreach ($round in @(@('printed-3-ctrlp-arabic.pdf', 'exe-3-ctrlp-arabic'), @('printed-4-ctrlp-arabic-again.pdf', 'exe-4-ctrlp-arabic-again'))) {
            Back-To-Slide
            $keysBefore = Keys-Seen
            $arabic = Try-CtrlP 'arabic'
            if (-not $arabic) {
                $keysAfter = Keys-Seen
                Write-Output "P presses in the program's log: $keysBefore before, $keysAfter after"
                $verdict = if ($keysAfter -le $keysBefore) { 'the script: no key press reached the program' } else { 'the program: the P key reached it on the Arabic keyboard and Print did not open' }
                throw "Ctrl+P on the Arabic keyboard did not open Print; the fault is in $verdict"
            }
            Write-Output "Ctrl+P on the Arabic keyboard ($arabic) opened Print"
            Print-Now $round[0] $round[1]
        }
        Write-Output 'press-print arabic: Ctrl+P on the Arabic keyboard opened Print twice, two prints in one session'
    } elseif ($Part -eq 'quit') {
        # The program's visible top-level windows across every process of this exe.
        function Exe-Procs { @(Get-Process | Where-Object { $_.Path -eq (Resolve-Path $Exe).Path }) }
        function Exe-Windows {
            $out = @()
            foreach ($p in Exe-Procs) {
                $cond = New-Object System.Windows.Automation.PropertyCondition($AE::ProcessIdProperty, $p.Id)
                $out += @([System.Windows.Automation.AutomationElement]::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, $cond)) |
                    Where-Object { $_.Current.ClassName -ne 'Winit Thread Event Target' -and $_.Current.Name -and -not $_.Current.BoundingRectangle.IsEmpty } |
                    ForEach-Object { [IntPtr] $_.Current.NativeWindowHandle }
            }
            $out
        }
        function Time-Quit([string] $Tag) {
            $wins = @(Exe-Windows); $procs = @(Exe-Procs)
            Save-Picture "exe-quit-$Tag-before"
            $sw = [Diagnostics.Stopwatch]::StartNew()
            foreach ($h in $wins) { [WaraqNative]::PostMessage($h, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }   # WM_CLOSE
            while ($sw.Elapsed.TotalSeconds -lt 60 -and @(Exe-Procs).Count -gt 0) { Start-Sleep -Milliseconds 50 }
            $left = @(Exe-Procs)
            if ($left.Count -gt 0) {
                Save-Picture "exe-quit-$Tag-not-ended"
                $left | ForEach-Object { $_.Kill() }
                throw "quit ($Tag): $($wins.Count) window(s) in $($procs.Count) process(es), the program had not ended 60 s after the close"
            }
            Write-Output ("quit ({0}): {1} window(s) in {2} process(es), quit to end {3:N2} s" -f $Tag, $wins.Count, $procs.Count, $sw.Elapsed.TotalSeconds)
        }
        Time-Quit 'one-window'
        # Two windows: the exe started twice, the second with a copy of the presentation.
        $second = Join-Path (Split-Path $Deck) 'quit-second.pptx'
        Copy-Item $Deck $second -Force
        $proc = Start-Process -FilePath $Exe -ArgumentList "`"$Deck`"" -PassThru
        Wait-Until { if (@(Exe-Windows).Count -ge 1) { $true } } 90 'the first window' | Out-Null
        Start-Sleep -Seconds 6
        Start-Process -FilePath $Exe -ArgumentList "`"$second`"" | Out-Null
        Wait-Until { if (@(Exe-Windows).Count -ge 2) { $true } } 90 'the second window' | Out-Null
        Start-Sleep -Seconds 6
        Time-Quit 'two-windows'
    } elseif ($Part -eq 'range') {
        Click (Find-One @('ملف', 'File'))
        $entry = Find-One @('طباعة', 'Print')
        $script:navPrint = $entry.Current.BoundingRectangle
        Click $entry
        Start-Sleep -Seconds 2
        Type-In-Field @('الشرائح', 'Slides') '2-3'
        Type-In-Field @('النسخ', 'Copies') '2'
        Save-Seen
        Print-Now 'range-2-3-copies-2.pdf' 'exe-range'
        Write-Output 'press-print range: slides 2-3, two copies, printed'
    } else {
        Click (Find-One @('ملف', 'File'))
        $entry = Find-One @('طباعة', 'Print')
        $script:navPrint = $entry.Current.BoundingRectangle
        Click $entry
        Start-Sleep -Seconds 2
        Save-Picture 'exe-cancel-page'
        Click (Find-Print-Button 20)
        # The Cancel button exists only while the job runs: look for it at once, without the
        # pointer jiggle's pause where possible.
        # A direct search by name (no pointer jiggle, no whole-tree walk): the button lives only
        # until the job's pages start reaching the queue.
        $names = @('إلغاء الطباعة', 'Cancel printing') | ForEach-Object { New-Object System.Windows.Automation.PropertyCondition($AE::NameProperty, $_) }
        $either = New-Object System.Windows.Automation.OrCondition($names)
        $root = $AE::FromHandle($script:hwnd)
        $found = $null
        $deadline = (Get-Date).AddSeconds(90)
        while (-not $found -and (Get-Date) -lt $deadline) {
            $found = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $either)
            if ($found -and $found.Current.BoundingRectangle.IsEmpty) { $found = $null }
            if (-not $found -and (Test-Path $PrintFile) -and (Get-Item $PrintFile).Length -gt 0) { break }
            if (-not $found) { Start-Sleep -Milliseconds 50 }
        }
        if ($found) {
            Save-Picture 'exe-cancel-shown'
            Click $found
            Write-Output 'cancel: the Cancel printing button was shown while the job ran, and was pressed'
            Start-Sleep -Seconds 1
            Save-Picture 'exe-cancel-after'
            Start-Sleep -Seconds 4
            Save-Picture 'exe-cancel-after-5s'
            $said = @(All-Named | ForEach-Object { Plain $_.Current.Name } | Where-Object { $_ -match 'أُلغيت|ألغيت|cancelled|قائمة انتظار|print queue' })
            Write-Output "cancel: the program says: $($said -join ' | ')"
            Start-Sleep -Seconds 20
            $wrote = if (Test-Path $PrintFile) { (Get-Item $PrintFile).Length } else { 0 }
            if ($wrote -gt 0) { Write-Output "cancel: the file printer still wrote $wrote bytes" } else { Write-Output 'cancel: nothing reached the file printer' }
            $cancelledSaid = @($said | Where-Object { $_ -match 'لم يرسل شيء|Nothing was sent' }).Count -gt 0
            if (-not $cancelledSaid) { throw 'cancel: the program did not say the print was cancelled with nothing sent' }
            if ($wrote -gt 0) { throw "cancel: the program said cancelled, but the file printer wrote $wrote bytes" }
            Write-Output 'cancel: proven - the program said the print was cancelled, and nothing reached the printer'
        } else {
            Save-Picture 'exe-cancel-missed'
            throw 'cancel: the Cancel printing button was not seen before the job reached the queue'
        }
    }
} catch {
    Save-Picture 'exe-failed'
    Save-Seen
    throw
} finally {
    $proc.Refresh(); if (-not $proc.HasExited) { $proc.Kill() }
    Start-Sleep -Seconds 1
    $log = Log-File
    if ($log) {
        Copy-Item $log.FullName (Join-Path $Pictures "$Part-exe-slideswaraq.log")
        Write-Output "program log: $($log.FullName)"
    } else { Write-Output 'program log: not found' }
}
