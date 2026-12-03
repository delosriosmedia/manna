# Memoria libre del equipo, en MB (antes de abrir la app: con menos de 1 GB no se abre).
[int]((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1024)
