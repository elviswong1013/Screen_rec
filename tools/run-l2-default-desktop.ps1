param(
    [ValidateSet("A", "B1", "B2", "B3", "V")]
    [string]$Batch = "A"
)

Set-StrictMode -Version Latest

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class SrDesktopCheck {
    [DllImport("user32.dll")] public static extern IntPtr GetThreadDesktop(uint tid);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern bool GetUserObjectInformationW(IntPtr hObj, int nIndex, StringBuilder pvInfo, int nLength, out int needed);
}
"@

$sb = New-Object System.Text.StringBuilder 256
$needed = 0
[void][SrDesktopCheck]::GetUserObjectInformationW([SrDesktopCheck]::GetThreadDesktop([SrDesktopCheck]::GetCurrentThreadId()), 2, $sb, 256, [ref]$needed)
$desktop = $sb.ToString()
if ($desktop -ne "Default") {
    Write-Error "BLOCKED: current Win32 desktop is '$desktop' (must run on interactive 'Default' desktop)."
    exit 2
}

function Invoke-Step([string]$Name, [string[]]$CargoArgs) {
    Write-Host "`n=== [$Name] cargo $($CargoArgs -join ' ') ===" -ForegroundColor Cyan
    & cargo @CargoArgs
    $ok = ($LASTEXITCODE -eq 0)
    Write-Host "=== [$Name] $(if ($ok) { 'PASS' } else { "FAIL (exit=$LASTEXITCODE)" }) ===" -ForegroundColor $(if ($ok) { 'Green' } else { 'Red' })
    return $ok
}

$failed = 0
switch ($Batch) {
    "A" {
        if (-not (Invoke-Step "A1 route nonblank" @("test","-p","sr-itests","--test","route","it_single_route_frames_nonblank","--","--ignored","--nocapture"))) { $failed++ }
        if (-not (Invoke-Step "A2 region rect 48k" @("test","-p","sr-itests","--test","region_video","it_region_video_rect_48k","--","--ignored","--nocapture"))) { $failed++ }
        if (-not (Invoke-Step "A2 region mp4" @("test","-p","sr-itests","--test","region_video","it_region_container_mp4","--","--ignored","--nocapture"))) { $failed++ }
        if (-not (Invoke-Step "A4 region concurrent" @("test","-p","sr-itests","--test","region_video","it_region_concurrent_window","--","--ignored","--nocapture"))) { $failed++ }
        if (-not (Invoke-Step "A5 aspect 009a" @("test","-p","sr-itests","--test","aspect_009a","--","--ignored","--nocapture","--test-threads=1"))) { $failed++ }
    }
    "B1" {
        $env:SR_REGION_BORDER_REAL_L2 = "1"
        try { if (-not (Invoke-Step "B1 region border real L2" @("test","-p","screen-rec","--test","region_border_windows","--","--ignored","--nocapture","--test-threads=1"))) { $failed++ } }
        finally { Remove-Item Env:SR_REGION_BORDER_REAL_L2 -ErrorAction SilentlyContinue }
    }
    "B2" { if (-not (Invoke-Step "B2 region cursor pixels" @("test","-p","sr-itests","--test","region_video","it_region_cursor_pixels_on_off","--","--ignored","--nocapture"))) { $failed++ } }
    "B3" { if (-not (Invoke-Step "B3 desktop GUI" @("run","-p","screen-rec"))) { $failed++ } }
    "V"  { if (-not (Invoke-Step "V 008-B Chrome viewport L2" @("test","-p","sr-itests","--test","viewport_008b","--","--ignored","--nocapture"))) { $failed++ } }
}

if ($failed -gt 0) { exit 1 }
exit 0
