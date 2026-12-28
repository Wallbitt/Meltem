$ErrorActionPreference = "Continue"
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices;
public static class Rm {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode, Pack = 4)] public struct Info {
    public int Id; public long Started;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string Name;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string Service;
    public int Kind; public uint Status; public uint Session; [MarshalAs(UnmanagedType.Bool)] public bool Restartable; }
  [DllImport("rstrtmgr.dll", CharSet = CharSet.Unicode)] public static extern int RmStartSession(out uint s, int f, System.Text.StringBuilder k);
  [DllImport("rstrtmgr.dll", CharSet = CharSet.Unicode)] public static extern int RmRegisterResources(uint s, uint n, string[] files, uint a, IntPtr b, uint c, string[] d);
  [DllImport("rstrtmgr.dll")] public static extern int RmGetList(uint s, out uint needed, ref uint n, [In, Out] Info[] all, ref uint why);
  [DllImport("rstrtmgr.dll")] public static extern int RmShutdown(uint s, uint flags, IntPtr p);
  [DllImport("rstrtmgr.dll")] public static extern int RmEndSession(uint s);
}'
function Open-Session($file) {
  $s = [uint32]0; [void][Rm]::RmStartSession([ref]$s, 0, [Text.StringBuilder]::new(64))
  [void][Rm]::RmRegisterResources($s, 1, @($file), 0, [IntPtr]::Zero, 0, $null); $s
}
function Get-Users($s) {
  $all = [Rm+Info[]]::new(20); $n = [uint32]20; $needed = [uint32]0; $why = [uint32]0
  $code = [Rm]::RmGetList($s, [ref]$needed, [ref]$n, $all, [ref]$why)
  $who = $all | Select-Object -First $n | ForEach-Object { "$($_.Id) '$($_.Name)' service='$($_.Service)' kind=$($_.Kind) status=$($_.Status)" }
  "code $code reasons $why : $($who -join ' | ')"
}
$old = (Get-Item installers/Spare*_0.1.0*).FullName; $new = (Get-Item installers/Meltem_*).FullName
$exe = "$env:LOCALAPPDATA\Spare Room\spare-room.exe"
Start-Process $old "/S" -Wait
Get-CimInstance Win32_Service -Filter "Name='XtaCache'" | Format-List Name, State, StartMode, ProcessId, StartName
function Test-Closing($title, $flags, $seconds) {
  "== $title"
  $app = Start-Process $exe -PassThru
  $t = [Diagnostics.Stopwatch]::StartNew(); $last = ""
  while ($t.Elapsed.TotalSeconds -lt $seconds) {
    $s = Open-Session $exe; $now = Get-Users $s; [void][Rm]::RmEndSession($s)
    if ($now -ne $last) { "{0,6:n2} s  {1}" -f $t.Elapsed.TotalSeconds, $now; $last = $now }
    Start-Sleep -Milliseconds 200
  }
  $s = Open-Session $exe
  "before: $(Get-Users $s)"
  $t.Restart(); $code = [Rm]::RmShutdown($s, $flags, [IntPtr]::Zero)
  "RmShutdown gave $code after $($t.ElapsedMilliseconds) ms, app gone: $($app.HasExited)"
  "same session: $(Get-Users $s)"
  $t.Restart(); while (-not $app.HasExited -and $t.ElapsedMilliseconds -lt 10000) { Start-Sleep -Milliseconds 5 }
  "app gone $($app.HasExited) after another $($t.ElapsedMilliseconds) ms"
  [void][Rm]::RmEndSession($s)
  $s = Open-Session $exe; "new session: $(Get-Users $s)"; [void][Rm]::RmEndSession($s)
  if (-not $app.HasExited) { $app.Kill() }
  Start-Sleep 2
}
Test-Closing "first start, forced after 6 s" 1 6
Test-Closing "second start, forced after 6 s" 1 6
Test-Closing "third start, forced after 1 s" 1 1
Test-Closing "forced after 40 s" 1 40
Test-Closing "asked nicely after 6 s" 0 6
Copy-Item $exe "$env:LOCALAPPDATA\Spare Room\copy.exe"; $keep = $exe; $exe = "$env:LOCALAPPDATA\Spare Room\copy.exe"
Test-Closing "a program Windows never saw, forced after 1 s" 1 1
exit 0
