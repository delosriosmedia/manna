# Los node.exe de la prueba (web-e1 o los del vigilante), con su padre.
Get-CimInstance Win32_Process | Where-Object { $_.Name -eq 'node.exe' -and ($_.CommandLine -like '*web-e1*' -or $_.CommandLine -like '*vigia.js*' -or $_.CommandLine -like '*server/index.js*') } | ForEach-Object { "node $($_.ProcessId) padre=$($_.ParentProcessId) :: $($_.CommandLine)" }
"apps: " + @(Get-Process manna-e1* -ErrorAction SilentlyContinue).Count
