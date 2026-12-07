' Abre abrir-windows.ps1 sin mostrar la consola (lo usa el icono "Manna rust" del PC de Leidy).
Dim carpeta
carpeta = CreateObject("Scripting.FileSystemObject").GetParentFolderName(WScript.ScriptFullName)
CreateObject("WScript.Shell").Run "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File """ & carpeta & "\abrir-windows.ps1""", 0, False
