# Measures DeskDock's memory footprint.
#
#   Task Manager "Memory" column  == private working set  (WorkingSetPrivate)
#   Performance counter "Working Set" == private + shareable pages (DLLs, GPU driver, fonts...)
#
# Usage:
#   ./scripts/measure-memory.ps1                    # auto-detect a running deskdock.exe
#   ./scripts/measure-memory.ps1 -ProcessId 1234
#   ./scripts/measure-memory.ps1 -Samples 15 -IntervalSeconds 2
param(
    [int]$ProcessId = 0,
    [string]$ProcessName = "deskdock",
    [int]$Samples = 10,
    [int]$IntervalSeconds = 2
)

$ErrorActionPreference = "Stop"

function Resolve-Target {
    if ($ProcessId -ne 0) {
        return Get-Process -Id $ProcessId -ErrorAction Stop
    }
    $procs = Get-Process -Name $ProcessName -ErrorAction SilentlyContinue
    if (-not $procs) {
        throw "No process named '$ProcessName' is running. Start DeskDock or pass -ProcessId."
    }
    return $procs | Sort-Object WorkingSet64 -Descending | Select-Object -First 1
}

function Get-Sample([System.Diagnostics.Process]$proc) {
    $counter = $null
    try {
        $counter = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($proc.Id)" -ErrorAction Stop
    } catch {
        $counter = $null
    }
    $proc.Refresh()
    if ($counter) {
        return [pscustomobject]@{
            PrivateWS = [double]$counter.WorkingSetPrivate / 1MB
            WS        = [double]$counter.WorkingSet / 1MB
            Commit    = [double]$counter.PageFileBytes / 1MB
        }
    }
    # Fallback when performance counters are unavailable: commit size only.
    return [pscustomobject]@{
        PrivateWS = [double]$proc.PrivateMemorySize64 / 1MB
        WS        = [double]$proc.WorkingSet64 / 1MB
        Commit    = [double]$proc.PrivateMemorySize64 / 1MB
    }
}

$private = @()
$working = @()
$commit = @()
for ($i = 0; $i -lt $Samples; $i++) {
    $proc = Resolve-Target
    $s = Get-Sample $proc
    $private += $s.PrivateWS
    $working += $s.WS
    $commit += $s.Commit
    if ($Samples -gt 1 -and $i -lt $Samples - 1) { Start-Sleep -Seconds $IntervalSeconds }
}

$proc = Resolve-Target
$peak = $proc.PeakWorkingSet64 / 1MB

function Stat($values) {
    $m = $values | Measure-Object -Average -Maximum -Minimum
    return @{ Avg = $m.Average; Max = $m.Maximum; Min = $m.Minimum }
}
$pv = Stat $private
$w = Stat $working
$c = Stat $commit

[pscustomobject]@{
    Process                         = $proc.ProcessName
    PID                             = $proc.Id
    'Memory (Task Manager) avg MB'  = [math]::Round($pv.Avg, 1)
    'Memory (Task Manager) max MB'  = [math]::Round($pv.Max, 1)
    'Working Set (total) avg MB'    = [math]::Round($w.Avg, 1)
    'Working Set (total) max MB'    = [math]::Round($w.Max, 1)
    'Commit (private bytes) max MB' = [math]::Round($c.Max, 1)
    'Peak Working Set MB'           = [math]::Round($peak, 1)
    Handles                         = $proc.HandleCount
    Threads                         = $proc.Threads.Count
    Samples                         = $Samples
} | Format-List

Write-Host "Goal: Task Manager 'Memory' (private working set) < 40 MB on a release build at idle."
