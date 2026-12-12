# Start-up time / memory of one exe (dev measurement). Window handle = time until the main window exists.
# usage: powershell -NoProfile -File measure_start.ps1 <exe> <SFM_ROOT> <runs>
param([string]$Exe, [string]$Root, [int]$Runs = 3)
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force -Path $Root | Out-Null
$env:SFM_ROOT = $Root
$res = @()
for ($k = 1; $k -le $Runs; $k++) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $Exe -PassThru -WorkingDirectory (Split-Path $Exe)
    $win = -1
    while ($sw.Elapsed.TotalSeconds -lt 60) {
        $p.Refresh()
        if ($p.HasExited) { break }
        if ($p.MainWindowHandle -ne 0) { $win = $sw.Elapsed.TotalSeconds; break }
        Start-Sleep -Milliseconds 25
    }
    Start-Sleep -Seconds 6
    $p.Refresh()
    # memory: this process + all descendants (WebView2 browser / renderer / GPU processes)
    $all = Get-CimInstance Win32_Process
    $ids = @($p.Id); $kids = @()
    do {
        $new = @($all | Where-Object { $ids -contains $_.ParentProcessId -and -not ($kids.ProcessId -contains $_.ProcessId) })
        $kids += $new; $ids += $new.ProcessId
    } while ($new.Count -gt 0)
    $mem = $p.WorkingSet64
    foreach ($c in $kids) { $mem += [int64]$c.WorkingSetSize }
    $title = $p.MainWindowTitle
    $res += [pscustomobject]@{run = $k; pid = $p.Id; window_s = [math]::Round($win, 2); mem_mb = [math]::Round($mem / 1MB, 1); children = @($kids).Count; title = $title}
    foreach ($c in $kids) { Stop-Process -Id $c.ProcessId -Force -ErrorAction SilentlyContinue }
    Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 2
}
$res | ConvertTo-Json -Compress
