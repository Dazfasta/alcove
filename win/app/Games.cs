using Microsoft.Win32;
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using Windows.Graphics.Imaging;
using Windows.Storage;
using Windows.Storage.FileProperties;
using Windows.Storage.Streams;
namespace Alcove;

/// <summary>Is a game running? Where it came from does not matter: a Steam library, the list Windows itself has of games
/// (the one the Game Bar uses), the files games are made of lying beside the program, or a program that fills the screen and
/// draws with the graphics card. Only programs with a window are looked at, and nothing of it leaves
/// this computer.</summary>
static class Games
{
    public record Game(string Name, string Exe, IntPtr Window, uint Pid);
    delegate bool Each(IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr w);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr w, uint what);
    [DllImport("user32.dll")] static extern int GetWindowTextLength(IntPtr w);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint pid);
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool QueryFullProcessImageNameW(IntPtr h, uint flags, StringBuilder name, ref uint size);
    static readonly Dictionary<uint, string> paths = new(); static HashSet<string> known = new(StringComparer.OrdinalIgnoreCase); static DateTime read;
    static string Path_(uint pid)
    {
        if (paths.TryGetValue(pid, out var p)) return p; var h = OpenProcess(0x1000, false, pid); if (h == IntPtr.Zero) return paths[pid] = "";
        var b = new StringBuilder(1024); uint n = 1024; var ok = QueryFullProcessImageNameW(h, 0, b, ref n); CloseHandle(h); return paths[pid] = ok ? b.ToString() : "";
    }
    static void Known()
    {
        if (DateTime.UtcNow - read < TimeSpan.FromMinutes(1)) return; read = DateTime.UtcNow; paths.Clear(); var all = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        try { using var k = Registry.CurrentUser.OpenSubKey(@"System\GameConfigStore\Children"); foreach (var n in k?.GetSubKeyNames() ?? Array.Empty<string>()) { using var c = k.OpenSubKey(n); if (c?.GetValue("MatchedExeFullPath") is string s) all.Add(s); } } catch { }
        known = all;
    }
    static string Name(string exe)
    {
        var m = Regex.Match(exe, @"^(.*\\steamapps)\\common\\([^\\]+)\\", RegexOptions.IgnoreCase);
        if (m.Success) try
        {
            foreach (var f in Directory.GetFiles(m.Groups[1].Value, "appmanifest_*.acf"))
            {
                var t = File.ReadAllText(f); if (!string.Equals(Regex.Match(t, "\"installdir\"\\s+\"([^\"]*)\"").Groups[1].Value, m.Groups[2].Value, StringComparison.OrdinalIgnoreCase)) continue;
                var n = Regex.Match(t, "\"name\"\\s+\"([^\"]*)\"").Groups[1].Value; return n.StartsWith("Steamworks") ? null : n;
            }
            return null;
        }
        catch { return null; }
        if (!known.Contains(exe)) return null;
        try { var v = FileVersionInfo.GetVersionInfo(exe); foreach (var s in new[] { v.ProductName, v.FileDescription }) if (!string.IsNullOrWhiteSpace(s)) return s.Trim(); } catch { }
        return Path.GetFileNameWithoutExtension(exe);
    }
    public static Game Running()
    {
        if (Environment.GetEnvironmentVariable("ALCOVE_GAME") is string test && test.Length > 0) { var p = test.Split('|'); return File.Exists(p[0]) ? new Game(p[1], p.Length > 2 ? p[2] : p[0], IntPtr.Zero, 0) : null; }
        Known(); Game found = null;
        Windows_((w, pid, exe) =>
        {
            string name = null;
            if (!IsBeside(exe)) { name = Name(exe); if (name == null && (seen.Contains((pid, exe)) || Made(exe) || FillsAndDraws(w, pid))) { seen.Add((pid, exe)); name = FolderName(exe); } }
            if (name == null) return true; found = new Game(name, exe, w, pid); return false;
        });
        return found;
    }
    /// <summary>Programs that start games or live beside them, and ones that fill the screen without being games.</summary>
    static readonly string[] Beside = { "launcher", "helper", "crashre", "crashpad", "crashhand", "crashdump", "crashsend", "unitycrash", "setup", "unins", "install", "redist", "updat", "report", "service", "anticheat", "overlay", "battle.net", "epicgames", "eadesktop", "ea app", "ubisoft", "galaxyclient", "gog galaxy", "rockstar", "socialclub", "webview", "discord", "spotify", "applicationframehost", "textinputhost", "searchhost", "shellexperiencehost" };
    /// <summary>The same, but only as the whole name: "Crash Bandicoot" and "SteamWorld Dig" are games.</summary>
    static readonly string[] Itself = { "steam", "agent", "upc", "explorer", "crash", "galaxy", "chrome", "chromium", "msedge", "firefox", "librewolf", "brave", "opera", "vivaldi", "vlc", "mpv", "mpc-hc64", "mpc-be64", "obs64", "powerpnt" };
    static bool IsBeside(string exe) { var n = Path.GetFileNameWithoutExtension(exe).ToLowerInvariant(); return Array.Exists(Beside, b => n.Contains(b)) || Array.IndexOf(Itself, n) >= 0 || exe.StartsWith(Environment.GetFolderPath(Environment.SpecialFolder.Windows) + "\\", StringComparison.OrdinalIgnoreCase); }
    /// <summary>".../Some Game/bin/x64/game.exe" is "Some Game".</summary>
    static string FolderName(string exe)
    {
        var up = new List<string>((Path.GetDirectoryName(exe) ?? "").Split('\\', StringSplitOptions.RemoveEmptyEntries));
        while (up.Count > 0)
        {
            var d = up[^1]; up.RemoveAt(up.Count - 1); var l = d.ToLowerInvariant();
            if (l == "binaries") { if (up.Count > 0) up.RemoveAt(up.Count - 1); continue; }
            if (Array.IndexOf(new[] { "bin", "bin64", "bin32", "win64", "win32", "x64", "x86", "retail", "_retail_", "game", "shipping", "release", "dx11", "dx12", "wingdk", "content" }, l) >= 0) continue;
            if (l.EndsWith(":") || Array.IndexOf(new[] { "games", "game files", "program files", "program files (x86)", "epic games", "gog games", "xboxgames", "common", "steamapps", "downloads", "desktop", "documents" }, l) >= 0) break;
            var clean = d.Split('[', '(')[0].Replace('_', ' ').Replace('.', ' ').Trim(); if (clean.Length > 0) return clean;
        }
        return Path.GetFileNameWithoutExtension(exe);
    }
    /// <summary>The files games are made of: an engine or a store's own library beside the program.</summary>
    static bool Made(string exe)
    {
        var d = Path.GetDirectoryName(exe); if (d == null) return false;
        foreach (var f in new[] { "UnityPlayer.dll", "steam_api64.dll", "steam_api.dll", "EOSSDK-Win64-Shipping.dll", "bink2w64.dll" }) if (File.Exists(Path.Combine(d, f))) return true;
        return Regex.IsMatch(d, @"\\Binaries\\(Win64|WinGDK)$", RegexOptions.IgnoreCase) && Directory.Exists(Path.Combine(d, @"..\..\..\Engine"));
    }
    [StructLayout(LayoutKind.Sequential)] struct Box { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] struct Monitor_ { public int Size; public Box All, Work; public int Flags; }
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr w, out Box b);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr w, uint flags);
    [DllImport("user32.dll")] static extern bool GetMonitorInfoW(IntPtr m, ref Monitor_ info);
    static bool FillsAndDraws(IntPtr w, uint pid)
    {
        var i = new Monitor_ { Size = Marshal.SizeOf<Monitor_>() }; if (!GetWindowRect(w, out var r) || !GetMonitorInfoW(MonitorFromWindow(w, 2), ref i) || r.L > i.All.L || r.T > i.All.T || r.R < i.All.R || r.B < i.All.B) return false;
        try { foreach (ProcessModule m in Process.GetProcessById((int)pid).Modules) if (Regex.IsMatch(m.ModuleName, @"^(d3d9|d3d11|d3d12|opengl32|vulkan-1)\.dll$", RegexOptions.IgnoreCase)) return true; } catch { }
        return false;
    }
    static void Windows_(Func<IntPtr, uint, string, bool> one)
    {
        var me = (uint)Environment.ProcessId;
        EnumWindows((w, _) =>
        {
            if (!IsWindowVisible(w) || GetWindow(w, 4) != IntPtr.Zero || GetWindowTextLength(w) == 0) return true; GetWindowThreadProcessId(w, out var pid); if (pid == me) return true;
            var exe = Path_(pid); return exe.Length == 0 || one(w, pid, exe);
        }, IntPtr.Zero);
    }
    /// <summary>Found by filling the screen once: still a game when it is minimised to press the button. Windows gives the number of
    /// a program that has ended to the next one, so the file has to be the same too.</summary>
    static readonly HashSet<(uint, string)> seen = new();
    /// <summary>The game's own icon, small enough to send. Empty when Windows will not say.</summary>
    public static async Task<byte[]> Picture(string exe)
    {
        try
        {
            var f = await StorageFile.GetFileFromPathAsync(exe); using var t = await f.GetThumbnailAsync(ThumbnailMode.SingleItem, 64); var d = await BitmapDecoder.CreateAsync(t);
            var px = await d.GetPixelDataAsync(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied, new BitmapTransform { ScaledWidth = 64, ScaledHeight = 64, InterpolationMode = BitmapInterpolationMode.Fant }, ExifOrientationMode.IgnoreExifOrientation, ColorManagementMode.DoNotColorManage);
            return await Pack(BitmapEncoder.PngEncoderId, px.DetachPixelData(), 64, 64);
        }
        catch { return Array.Empty<byte>(); }
    }
    /// <summary>Pixels to a picture file in memory.</summary>
    public static async Task<byte[]> Pack(Guid kind, byte[] bgra, int w, int h, int most = 320)
    {
        using var s = new InMemoryRandomAccessStream(); var e = await BitmapEncoder.CreateAsync(kind, s);
        e.SetPixelData(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied, (uint)w, (uint)h, 96, 96, bgra);
        var k = Math.Min(1.0, (double)most / w); if (k < 1) { e.BitmapTransform.ScaledWidth = (uint)(w * k); e.BitmapTransform.ScaledHeight = (uint)(h * k); e.BitmapTransform.InterpolationMode = BitmapInterpolationMode.Fant; }
        await e.FlushAsync(); if (s.Size > 48 << 10) return Array.Empty<byte>(); var b = new byte[s.Size]; s.Seek(0); using var r = new DataReader(s.GetInputStreamAt(0)); await r.LoadAsync((uint)s.Size); r.ReadBytes(b); return b;
    }
}
