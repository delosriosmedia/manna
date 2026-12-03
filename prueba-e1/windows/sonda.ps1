param([string]$Enlace = '')
# Sonda de la app E1, dentro de la sesion con pantalla: pantallas, consolas y avisos visibles, la ventana principal
# y sus vistas hijas (Win32), que vista hija recibe un clic en cada zona (la de encima de las visibles, como el
# raton) y, con -Enlace, pulsa por UI Automation ese enlace de la vista visible. Deja todo en sonda.log.
$log = "$env:TEMP\claude\e1\sonda.log"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text; using System.Collections.Generic;
public static class W {
  public delegate bool Cb(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr p, Cb cb, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr GetParent(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern IntPtr ChildWindowFromPointEx(IntPtr p, POINT pt, uint f);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  public delegate bool CbT(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(CbT cb, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  // Ventanas visibles de nivel superior de esos procesos (solo los de la app): su clase, sin leer titulos.
  public static List<string> Visibles(HashSet<uint> pids) { var l = new List<string>(); EnumWindows((h, x) => { uint p; GetWindowThreadProcessId(h, out p); if (pids.Contains(p) && IsWindowVisible(h)) l.Add(p + ":" + Clase(h)); return true; }, IntPtr.Zero); return l; }
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  public static List<IntPtr> Hijas(IntPtr p) { var l = new List<IntPtr>(); EnumChildWindows(p, (h, x) => { if (GetParent(h) == p) l.Add(h); return true; }, IntPtr.Zero); return l; }
  public static string Clase(IntPtr h) { var s = new StringBuilder(256); GetClassName(h, s, 256); return s.ToString(); }
}
'@
[W]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null  # por monitor v2: coordenadas fisicas
$o = New-Object Collections.Generic.List[string]
foreach ($s in [Windows.Forms.Screen]::AllScreens) { $o.Add("pantalla $($s.DeviceName) $($s.Bounds) principal=$($s.Primary)") }
$raiz = [Windows.Automation.AutomationElement]::RootElement
$p = Get-Process manna-e1* -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { $o.Add('sin app'); $o | Out-File $log -Encoding utf8; exit }
$principal = $p.MainWindowHandle
# Los procesos de la app (ella, Node y las consolas que tengan) y sus ventanas visibles: una consola seria ConsoleWindowClass.
$procs = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name
$mios = New-Object 'Collections.Generic.HashSet[uint32]'; [void]$mios.Add([uint32]$p.Id)
do { $antes = $mios.Count; foreach ($x in $procs) { if ($mios.Contains([uint32]$x.ParentProcessId) -and $x.Name -in 'node.exe', 'conhost.exe') { [void]$mios.Add([uint32]$x.ProcessId) } } } while ($mios.Count -gt $antes)
$o.Add("procesos de la app (con Node y consolas): $($mios.Count); ventanas visibles suyas: $(([W]::Visibles($mios)) -join ', ')")
$cond = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ProcessIdProperty, $p.Id)
foreach ($v in @($raiz.FindAll([Windows.Automation.TreeScope]::Children, $cond))) { $o.Add("ventana '$($v.Current.Name)' hwnd=$($v.Current.NativeWindowHandle)"); if ($v.Current.Name -eq 'Manna E1') { $principal = [IntPtr]$v.Current.NativeWindowHandle } }
$r = New-Object W+RECT; [W]::GetClientRect($principal, [ref]$r) | Out-Null
$pt = New-Object W+POINT; [W]::ClientToScreen($principal, [ref]$pt) | Out-Null
$o.Add("principal: area $($r.R)x$($r.B) en ($($pt.X),$($pt.Y)) dpi=$([W]::GetDpiForWindow($principal))")
$hijas = [W]::Hijas($principal)
foreach ($h in $hijas) { $w = New-Object W+RECT; [W]::GetWindowRect($h, [ref]$w) | Out-Null; $o.Add("  vista hija $h $([W]::Clase($h)) visible=$([W]::IsWindowVisible($h)) dpi=$([W]::GetDpiForWindow($h)) rect=($($w.L - $pt.X),$($w.T - $pt.Y))-($($w.R - $pt.X),$($w.B - $pt.Y))") }
$tipoDoc = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Document)
function Quien($x, $y) {
  $q = New-Object W+POINT; $q.X = $x; $q.Y = $y
  $h = [W]::ChildWindowFromPointEx($principal, $q, 3)  # CWP_SKIPINVISIBLE | CWP_SKIPDISABLED
  $d = $null
  if ($h -ne [IntPtr]::Zero -and $h -ne $principal) { $d = [Windows.Automation.AutomationElement]::FromHandle($h).FindFirst([Windows.Automation.TreeScope]::Descendants, $tipoDoc) }
  "  punto ($x,$y): recibe el clic la vista hija $h, con el documento '$($d.Current.Name)'"
}
$o.Add((Quien ([int]($r.R / 2)) 20))
$o.Add((Quien ([int]($r.R / 2)) ([int]($r.B / 2))))
$o.Add((Quien ([int]($r.R - 10)) ([int]($r.B - 10))))
if ($Enlace) {
  $tipoEnlace = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Hyperlink)
  foreach ($h in $hijas) {
    if (-not [W]::IsWindowVisible($h)) { continue }
    foreach ($l in @([Windows.Automation.AutomationElement]::FromHandle($h).FindAll([Windows.Automation.TreeScope]::Descendants, $tipoEnlace) | Where-Object { $_.Current.Name -like "*$Enlace*" })) {
      $b = $l.Current.BoundingRectangle
      $q = New-Object W+POINT; $q.X = [int]($b.X + $b.Width / 2) - $pt.X; $q.Y = [int]($b.Y + $b.Height / 2) - $pt.Y
      $o.Add("enlace '$($l.Current.Name)' de la vista $h, en ($($q.X),$($q.Y)); ahi recibe el clic la vista $([W]::ChildWindowFromPointEx($principal, $q, 3))")
      $l.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); $o.Add('  pulsado (InvokePattern)')
    }
  }
}
$o | Out-File $log -Encoding utf8
