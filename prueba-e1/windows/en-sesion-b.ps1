param([Parameter(Mandatory)][string]$Script, [string]$Arguments = '', [int]$Minutes = 5)
# Como en-sesion.ps1, con otro nombre de tarea: corre a la vez que la app (lanzar-e1.ps1).
$name = 'Claude - en sesion B (temporal)'
$act = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$Script`" $Arguments"
$pri = New-ScheduledTaskPrincipal -UserId "$env:COMPUTERNAME\$env:USERNAME" -LogonType Interactive -RunLevel Highest
$set = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes $Minutes)
Register-ScheduledTask -TaskName $name -Action $act -Principal $pri -Settings $set -Force | Out-Null
$t0 = Get-Date
Start-ScheduledTask -TaskName $name
do {
  Start-Sleep 2
  $state = (Get-ScheduledTask -TaskName $name).State
  $info = Get-ScheduledTaskInfo -TaskName $name
} while (($state -in 'Running', 'Queued' -or $info.LastRunTime -lt $t0.AddSeconds(-2)) -and ((Get-Date) - $t0).TotalMinutes -lt $Minutes)
"Tarea B: $state | resultado: $($info.LastTaskResult) | {0:N1} min" -f ((Get-Date) - $t0).TotalMinutes
Unregister-ScheduledTask -TaskName $name -Confirm:$false
