# Local-only sampler for any authorized Windows application; no injection.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][ValidateRange(1,2147483647)][int]$ProcessId,
    [ValidateRange(1,3600)][int]$Seconds = 120,
    [ValidateRange(1,60)][int]$Interval = 2,
    [string]$OutputRoot = (Join-Path $env:LOCALAPPDATA 'FoxhoundPerf'),
    [string]$EngineLog,
    [string]$Label = 'baseline',
    [switch]$SkipGpu
)
$ErrorActionPreference = 'Stop'
$startProcess = Get-Process -Id $ProcessId
$identity = $startProcess.StartTime.ToUniversalTime()
$logical = [Environment]::ProcessorCount
$folder = Join-Path $OutputRoot ((Get-Date -Format 'yyyyMMdd-HHmmss') + '-' + [Guid]::NewGuid().ToString('N').Substring(0,8))
New-Item -ItemType Directory -Path $folder -Force | Out-Null
$utf8 = New-Object System.Text.UTF8Encoding($false)
$clock = [Diagnostics.Stopwatch]::StartNew()
$startUtc = [DateTime]::UtcNow
$writer = New-Object IO.StreamWriter((Join-Path $folder 'samples.jsonl'), $false, $utf8)
$writer.AutoFlush = $true
$previousCpu = $null
$previousTime = $null
$count = 0
$stopReason = 'duration'
$errorsSeen = @{}
function Query-Local([string]$Class, [string]$Filter = '') {
    try {
        $argsMap = @{ ClassName = $Class; OperationTimeoutSec = 3; ErrorAction = 'Stop' }
        if ($Filter) { $argsMap.Filter = $Filter }
        Get-CimInstance @argsMap
    } catch {
        $errorsSeen[$Class] = $_.Exception.Message
    }
}
try {
    do {
        $sampleStart = $clock.Elapsed.TotalSeconds
        try {
            $p = Get-Process -Id $ProcessId
            if ($p.StartTime.ToUniversalTime() -ne $identity) { $stopReason = 'pid-reused'; break }
            $cpu = $p.TotalProcessorTime.TotalSeconds
            $cpuTime = $clock.Elapsed.TotalSeconds
            $cpuPct = $null
            if ($null -ne $previousCpu -and $cpuTime -gt $previousTime) {
                $cpuPct = [Math]::Round(100 * ($cpu - $previousCpu) / ($cpuTime - $previousTime) / $logical, 2)
            }
            $previousCpu = $cpu
            $previousTime = $cpuTime
            $working = $p.WorkingSet64
            $private = $p.PrivateMemorySize64
            $threads = $p.Threads.Count
        } catch {
            $stopReason = 'process-exited-or-unavailable'
            break
        }
        $cores = @(Query-Local 'Win32_PerfFormattedData_PerfOS_Processor' | ForEach-Object {
            [ordered]@{ name = $_.Name; busy_pct = $_.PercentProcessorTime }
        })
        $memory = @(Query-Local 'Win32_OperatingSystem' | ForEach-Object {
            [ordered]@{ total_kib = $_.TotalVisibleMemorySize; free_kib = $_.FreePhysicalMemory }
        })
        $engines = @()
        $gpuMemory = @()
        $adapterMemory = @()
        if (-not $SkipGpu) {
            $filter = "Name LIKE 'pid_" + $ProcessId + "_%'"
            $prefix = 'pid_' + $ProcessId + '_'
            $engines = @(Query-Local 'Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine' $filter | Where-Object { $_.Name.StartsWith($prefix) } | ForEach-Object {
                [ordered]@{ name = $_.Name; busy_pct = $_.UtilizationPercentage }
            })
            $gpuMemory = @(Query-Local 'Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory' $filter | Where-Object { $_.Name.StartsWith($prefix) } | ForEach-Object {
                [ordered]@{ name = $_.Name; dedicated_bytes = $_.DedicatedUsage; shared_bytes = $_.SharedUsage }
            })
            $adapterMemory = @(Query-Local 'Win32_PerfFormattedData_GPUPerformanceCounters_GPUAdapterMemory' | ForEach-Object {
                [ordered]@{ name = $_.Name; dedicated_bytes = $_.DedicatedUsage; shared_bytes = $_.SharedUsage }
            })
        }
        $row = [ordered]@{
            utc = [DateTime]::UtcNow.ToString('o')
            elapsed_s = [Math]::Round($sampleStart,3)
            process_cpu_pct_of_machine = $cpuPct
            process_cpu_seconds = $cpu
            process_working_bytes = $working
            process_private_bytes = $private
            process_threads = $threads
            logical_cpu = $cores
            system_memory = $memory
            process_gpu_engines = $engines
            process_gpu_memory = $gpuMemory
            adapter_gpu_memory = $adapterMemory
            collection_ms = [Math]::Round(($clock.Elapsed.TotalSeconds - $sampleStart)*1000,1)
        }
        $writer.WriteLine(($row | ConvertTo-Json -Depth 7 -Compress))
        $count++
        $remaining = $Seconds - $clock.Elapsed.TotalSeconds
        if ($remaining -le 0) { break }
        $sleep = [Math]::Min($remaining, [Math]::Max(0.1, $Interval - ($clock.Elapsed.TotalSeconds - $sampleStart)))
        Start-Sleep -Milliseconds ([int]($sleep * 1000))
    } while ($clock.Elapsed.TotalSeconds -lt $Seconds)
} finally {
    $writer.Dispose()
    $endUtc = [DateTime]::UtcNow
    $manifest = [ordered]@{
        schema = 1; label = $Label; process_id = $ProcessId
        started_utc = $startUtc.ToString('o'); ended_utc = $endUtc.ToString('o')
        logical_processors = $logical; sample_count = $count
        requested_interval_s = $Interval; stop_reason = $stopReason
        gpu_skipped = [bool]$SkipGpu; counter_errors = $errorsSeen
        switches = [ordered]@{
            VICTORY_WIDE_BATCH_COUNT = $env:VICTORY_WIDE_BATCH_COUNT
            VICTORY_WIDE_INLINE_SMALL = $env:VICTORY_WIDE_INLINE_SMALL
            VICTORY_RETIRED_REUSE = $env:VICTORY_RETIRED_REUSE
        }
        switch_note = 'Recorder environment only; may differ from monitored process. Label the actual settings.'
    }
    if ($EngineLog) {
        try {
            Copy-Item -LiteralPath $EngineLog -Destination (Join-Path $folder 'engine.log') -ErrorAction Stop
            $manifest['engine_log'] = 'engine.log; full local snapshot, may include times outside sampling interval'
        } catch { $manifest['engine_log_error'] = $_.Exception.Message }
    }
    [IO.File]::WriteAllText((Join-Path $folder 'manifest.json'), ($manifest | ConvertTo-Json -Depth 6), $utf8)
    Write-Host "Local results: $folder"
}
