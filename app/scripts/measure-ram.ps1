param([string]$Name = "app")

$all = Get-CimInstance Win32_Process
$root = $all | Where-Object { $_.Name -like "$Name*.exe" -or $_.Name -like "FrameForge*.exe" } | Select-Object -First 1
if (-not $root) {
    Write-Warning "FrameForge / $Name process is not running"
    return
}

$ids = New-Object System.Collections.Generic.List[int]
$queue = New-Object System.Collections.Generic.Queue[int]
$queue.Enqueue([int]$root.ProcessId)

while ($queue.Count -gt 0) {
    $id = $queue.Dequeue()
    $ids.Add($id)
    $all | Where-Object { $_.ParentProcessId -eq $id } | ForEach-Object {
        $queue.Enqueue([int]$_.ProcessId)
    }
}

$perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $ids -contains [int]$_.IDProcess }
$mb = [math]::Round((($perf | Measure-Object WorkingSetPrivate -Sum).Sum) / 1MB, 1)
"$($root.Name) process tree: $($ids.Count) processes, private working set $mb MB"
