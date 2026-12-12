Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -TypeDefinition @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public struct RECT { public int Left, Top, Right, Bottom; }

public static class SrProbeWin32 {
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern IntPtr GetThreadDesktop(uint tid);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern bool GetUserObjectInformationW(IntPtr hObj, int nIndex, StringBuilder pvInfo, int nLength, out int needed);
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc cb, IntPtr lParam);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr hWnd, uint cmd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetClassNameW(IntPtr hWnd, StringBuilder sb, int max);
    [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr hWnd, int attr, out RECT rect, int cb);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr after, int x, int y, int w, int h, uint flags);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int cmd);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr hWnd, uint msg, IntPtr wp, IntPtr lp);
    [DllImport("user32.dll")] public static extern bool SystemParametersInfoW(uint action, uint p, out RECT rc, uint winIni);

    public static List<IntPtr> FindTopChromeWindows(uint targetPid) {
        var list = new List<IntPtr>();
        EnumWindows((h, _) => {
            uint pid; GetWindowThreadProcessId(h, out pid);
            if (pid != targetPid || !IsWindowVisible(h) || GetWindow(h, 4) != IntPtr.Zero) return true;
            var sb = new StringBuilder(64);
            GetClassNameW(h, sb, 64);
            if (sb.ToString() == "Chrome_WidgetWin_1") list.Add(h);
            return true;
        }, IntPtr.Zero);
        return list;
    }
}
"@

# 1. Interactive Default desktop guard + PMv2
$dsb = New-Object System.Text.StringBuilder 256; $dn = 0
[void][SrProbeWin32]::GetUserObjectInformationW([SrProbeWin32]::GetThreadDesktop([SrProbeWin32]::GetCurrentThreadId()), 2, $dsb, 256, [ref]$dn)
$desktop = $dsb.ToString()
if ($desktop -ne 'Default') {
    Write-Host "BLOCKED: current Win32 desktop is '$desktop' (must run on interactive 'Default' desktop)." -ForegroundColor Yellow
    exit 2
}
[void][SrProbeWin32]::SetProcessDpiAwarenessContext([IntPtr](-4)) # PER_MONITOR_AWARE_V2

$chromePath = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\chrome.exe' -ErrorAction SilentlyContinue).'(default)'
if (-not $chromePath) { $chromePath = (Get-ItemProperty 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\chrome.exe' -ErrorAction SilentlyContinue).'(default)' }
if (-not $chromePath -or -not (Test-Path $chromePath)) { Write-Host 'BLOCKED: chrome.exe not found.'; exit 2 }
$chromeVer = (Get-Item $chromePath).VersionInfo.ProductVersion

function Get-DwmRect([IntPtr]$hwnd) {
    $r = New-Object RECT
    if ([SrProbeWin32]::DwmGetWindowAttribute($hwnd, 9, [ref]$r, [System.Runtime.InteropServices.Marshal]::SizeOf($r)) -ne 0) { return $null }
    return @{ L = $r.Left; T = $r.Top; R = $r.Right; B = $r.Bottom; W = ($r.Right - $r.Left); H = ($r.Bottom - $r.Top) }
}

function Get-DocCandidates([IntPtr]$hwnd, [int]$chromePid) {
    $dwm = Get-DwmRect $hwnd
    if (-not $dwm) { return @() }
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
    $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Document)
    $docs = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cond)
    $walker = [System.Windows.Automation.TreeWalker]::RawViewWalker
    $out = @()
    for ($i = 0; $i -lt $docs.Count; $i++) {
        $el = $docs.Item($i)
        if ($el.Current.ProcessId -ne $chromePid -or $el.Current.IsOffscreen) { continue }
        $b = $el.Current.BoundingRectangle
        if ($b.IsEmpty -or $b.Width -le 0 -or $b.Height -le 0) { continue }
        if ($b.Left -lt ($dwm.L - 2) -or $b.Top -lt ($dwm.T - 2) -or $b.Right -gt ($dwm.R + 2) -or $b.Bottom -gt ($dwm.B + 2)) { continue }
        $hasDocAnc = $false; $p = $walker.GetParent($el)
        while ($p -and $p -ne $root) {
            if ($p.Current.ControlType -eq [System.Windows.Automation.ControlType]::Document) { $hasDocAnc = $true; break }
            $p = $walker.GetParent($p)
        }
        if (-not $hasDocAnc) {
            $out += @{ L = [int][Math]::Round($b.Left); T = [int][Math]::Round($b.Top); R = [int][Math]::Round($b.Right); B = [int][Math]::Round($b.Bottom); W = [int][Math]::Round($b.Width); H = [int][Math]::Round($b.Height) }
        }
    }
    return ,$out
}

function Get-FixtureState([int]$port, [string]$tok) {
    try { return Invoke-RestMethod -Uri "http://127.0.0.1:$port/$tok/state" -TimeoutSec 2 } catch { return $null }
}

function Test-DimMatch($uia, $fx, [string]$refKind) {
    $cw = if ($refKind -eq 'inner') { $fx.innerW } else { $fx.clientW }
    $ch = if ($refKind -eq 'inner') { $fx.innerH } else { $fx.clientH }
    $tol = [int][Math]::Ceiling([double]$fx.dpr)
    return ([Math]::Abs($uia.W - [int][Math]::Round($cw * $fx.dpr)) -le $tol) -and ([Math]::Abs($uia.H - [int][Math]::Round($ch * $fx.dpr)) -le $tol)
}

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$repoRoot = (Resolve-Path (Join-Path $scriptDir '..\..\..')).Path
$profileDir = Join-Path $env:TEMP ("sr_008b_profile_" + [Guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory -Path $profileDir -Force | Out-Null

$nodeProc = $null; $chromeProc = $null
$steps = [ordered]@{}
$verdict = 'BLOCKED'
$refKind = $null

try {
    # Start local fixture server
    $psi = New-Object System.Diagnostics.ProcessStartInfo('node', "`"$(Join-Path $scriptDir 'fixture-server.mjs')`"")
    $psi.RedirectStandardOutput = $true; $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true
    $nodeProc = [System.Diagnostics.Process]::Start($psi)
    $boot = ($nodeProc.StandardOutput.ReadLine() | ConvertFrom-Json)
    $port = [int]$boot.port; $tok = [string]$boot.token

    # Launch clean Chrome (no invasive flags)
    $args = @("--user-data-dir=`"$profileDir`"", '--no-first-run', '--no-default-browser-check', "http://127.0.0.1:$port/$tok/main", "http://127.0.0.1:$port/$tok/bg")
    $chromeProc = Start-Process -FilePath $chromePath -ArgumentList $args -PassThru
    $hwnd = [IntPtr]::Zero
    for ($i = 0; $i -lt 40; $i++) {
        Start-Sleep -Milliseconds 500
        if ($chromeProc.HasExited) { throw 'BLOCKED: Chrome launcher exited early' }
        $wins = [SrProbeWin32]::FindTopChromeWindows([uint32]$chromeProc.Id)
        if ($wins.Count -eq 1) { $hwnd = $wins[0]; break }
    }
    if ($hwnd -eq [IntPtr]::Zero) { throw 'BLOCKED: Chrome_WidgetWin_1 not found within 20s' }

    # Wait for 1 Document candidate + fixture report
    $baseUia = $null; $baseDwm = $null; $baseFx = $null; $candCount = 0
    for ($i = 0; $i -lt 30; $i++) {
        Start-Sleep -Milliseconds 500
        $cands = Get-DocCandidates $hwnd $chromeProc.Id
        $candCount = $cands.Count
        $fx = Get-FixtureState $port $tok
        if ($candCount -eq 1 -and $fx) { $baseUia = $cands[0]; $baseDwm = Get-DwmRect $hwnd; $baseFx = $fx; break }
    }
    if ($candCount -ne 1 -or -not $baseFx) {
        $steps.S1 = @{ status = 'NO-GO'; candidates = $candCount; hasFixture = [bool]$baseFx }
        $verdict = 'NO-GO'
    } else {
        if (Test-DimMatch $baseUia $baseFx 'inner') { $refKind = 'inner' }
        elseif (Test-DimMatch $baseUia $baseFx 'client') { $refKind = 'client' }
        $relL = $baseUia.L - $baseDwm.L; $relT = $baseUia.T - $baseDwm.T
        $steps.S1 = @{ status = $(if ($refKind) { 'PASS' } else { 'NO-GO' }); ref = $refKind; dpr = $baseFx.dpr; uia = $baseUia; dwm = $baseDwm; rel = @{ L = $relL; T = $relT } }

        # S2 Scroll invariance
        $sy1 = $baseFx.scrollY; Start-Sleep -Milliseconds 800
        $fx2 = Get-FixtureState $port $tok; $c2 = Get-DocCandidates $hwnd $chromeProc.Id
        $s2Ok = ($c2.Count -eq 1 -and $fx2.scrollH -ge (2 * $fx2.clientH) -and $fx2.scrollY -ne $sy1 -and [Math]::Abs($c2[0].H - $baseUia.H) -le 1)
        $steps.S2 = @{ status = $(if ($s2Ok) { 'PASS' } else { 'NO-GO' }); scrollY1 = $sy1; scrollY2 = $fx2.scrollY; scrollH = $fx2.scrollH; uiaHDelta = $(if ($c2.Count -eq 1) { $c2[0].H - $baseUia.H } else { $null }) }

        # Work area for S3/S4
        $wa = New-Object RECT; [void][SrProbeWin32]::SystemParametersInfoW(0x0030, 0, [ref]$wa, 0)
        $flags = [uint32](0x0010 -bor 0x0004) # SWP_NOACTIVATE | SWP_NOZORDER
        $moveFlags = [uint32]($flags -bor 0x0001) # + SWP_NOSIZE

        # S3 Move (2 positions)
        $s3Ok = $true; $s3Recs = @()
        $moveTargets = @(
            @{ X = ($wa.Left + 80); Y = ($wa.Top + 60) },
            @{ X = ($wa.Left + 200); Y = ($wa.Top + 120) }
        )
        foreach ($pos in $moveTargets) {
            [void][SrProbeWin32]::SetWindowPos($hwnd, [IntPtr]::Zero, $pos.X, $pos.Y, 0, 0, $moveFlags)
            Start-Sleep -Milliseconds 1500
            $d = Get-DwmRect $hwnd; $c = Get-DocCandidates $hwnd $chromeProc.Id
            $ok = ($c.Count -eq 1 -and [Math]::Abs(($c[0].L - $d.L) - $relL) -le 1 -and [Math]::Abs(($c[0].T - $d.T) - $relT) -le 1 -and [Math]::Abs($c[0].W - $baseUia.W) -le 1 -and [Math]::Abs($c[0].H - $baseUia.H) -le 1)
            if (-not $ok) { $s3Ok = $false }
            $s3Recs += @{ req = $pos; dwm = $d; uia = $(if ($c.Count -eq 1) { $c[0] } else { $null }); ok = $ok }
        }
        $steps.S3 = @{ status = $(if ($s3Ok) { 'PASS' } else { 'NO-GO' }); trials = $s3Recs }

        # S4 Resize (2 sizes)
        $s4Ok = $true; $s4Recs = @()
        $sizeTargets = @(
            @{ W = 840; H = 620 },
            @{ W = 1040; H = 740 }
        )
        foreach ($sz in $sizeTargets) {
            [void][SrProbeWin32]::SetWindowPos($hwnd, [IntPtr]::Zero, ($wa.Left + 100), ($wa.Top + 80), $sz.W, $sz.H, $flags)
            Start-Sleep -Milliseconds 1800
            $d = Get-DwmRect $hwnd; $c = Get-DocCandidates $hwnd $chromeProc.Id; $fx = Get-FixtureState $port $tok
            $ok = ($c.Count -eq 1 -and $fx -and $refKind -and (Test-DimMatch $c[0] $fx $refKind))
            if (-not $ok) { $s4Ok = $false }
            $s4Recs += @{ req = $sz; dwm = $d; uia = $(if ($c.Count -eq 1) { $c[0] } else { $null }); fx = $fx; ok = $ok }
        }
        $steps.S4 = @{ status = $(if ($s4Ok) { 'PASS' } else { 'NO-GO' }); trials = $s4Recs }

        # S5 Minimize & Restore
        $preMin = (Get-DocCandidates $hwnd $chromeProc.Id)[0]
        [void][SrProbeWin32]::ShowWindow($hwnd, 7) # SW_SHOWMINNOACTIVE
        Start-Sleep -Milliseconds 1000
        $isMin = [SrProbeWin32]::IsIconic($hwnd)
        [void][SrProbeWin32]::ShowWindow($hwnd, 4) # SW_SHOWNOACTIVATE
        Start-Sleep -Milliseconds 1500
        $cRest = Get-DocCandidates $hwnd $chromeProc.Id
        $s5Ok = ($isMin -and $cRest.Count -eq 1 -and
            [Math]::Abs($cRest[0].L - $preMin.L) -le 1 -and [Math]::Abs($cRest[0].T - $preMin.T) -le 1 -and
            [Math]::Abs($cRest[0].R - $preMin.R) -le 1 -and [Math]::Abs($cRest[0].B - $preMin.B) -le 1)
        $steps.S5 = @{ status = $(if ($s5Ok) { 'PASS' } else { 'NO-GO' }); isIconic = $isMin; preMin = $preMin; restored = $(if ($cRest.Count -eq 1) { $cRest[0] } else { $null }) }

        # S6 Graceful WM_CLOSE
        [void][SrProbeWin32]::PostMessageW($hwnd, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
        $exited = $chromeProc.WaitForExit(10000)
        $steps.S6 = @{ status = $(if ($exited) { 'PASS' } else { 'BLOCKED' }); gracefulExit = $exited }

        $allPass = @($steps.Values | Where-Object { $_.status -ne 'PASS' }).Count -eq 0
        $verdict = if ($allPass) { 'GO' } elseif ($steps.S6.status -eq 'BLOCKED') { 'BLOCKED' } else { 'NO-GO' }
    }
} catch {
    $steps.error = $_.Exception.Message
    $verdict = 'BLOCKED'
} finally {
    if ($chromeProc -and -not $chromeProc.HasExited) { try { $chromeProc.Kill() } catch {} }
    if ($nodeProc -and -not $nodeProc.HasExited) { try { $nodeProc.Kill() } catch {} }
}

$outDir = Join-Path $repoRoot 'docs\evidence\008b'
New-Item -ItemType Directory -Path $outDir -Force | Out-Null
$outPath = Join-Path $outDir 'stage1-uia-probe-result.json'
@{
    timestamp = (Get-Date).ToString('o')
    chromeVersion = $chromeVer
    desktop = $desktop
    verdict = $verdict
    steps = $steps
} | ConvertTo-Json -Depth 6 | Set-Content -Path $outPath -Encoding UTF8

Write-Host "008-B Stage 1 UIA Probe Verdict: $verdict (report: $outPath)" -ForegroundColor $(if ($verdict -eq 'GO') { 'Green' } elseif ($verdict -eq 'NO-GO') { 'Red' } else { 'Yellow' })
if ($verdict -eq 'GO') { exit 0 } elseif ($verdict -eq 'NO-GO') { exit 1 } else { exit 2 }
