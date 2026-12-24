using Microsoft.Win32;
using System;
using System.IO;
using System.Runtime.InteropServices;
namespace Alcove;

/// <summary>The symbol by the clock, and notifications. Written straight against Windows, so nothing else has to come along.</summary>
class Tray : IDisposable
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Nid { public int cb; public IntPtr wnd; public int id, flags, msg; public IntPtr icon; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string tip; public int state, mask; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string info; public int ver; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string title; public int infoFlags; public Guid guid; public IntPtr big; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Wc { public int cb, style; public Proc proc; public int a, b; public IntPtr inst, icon, cur, br; public string menu, name; public IntPtr small; }
    delegate IntPtr Proc(IntPtr h, int m, IntPtr w, IntPtr l); [StructLayout(LayoutKind.Sequential)] struct Pt { public int X, Y; }
    [DllImport("shell32", CharSet = CharSet.Unicode)] static extern bool Shell_NotifyIconW(int m, ref Nid d);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern ushort RegisterClassExW(ref Wc w); [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(int ex, string c, string n, int s, int x, int y, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr l);
    [DllImport("user32")] static extern IntPtr DefWindowProcW(IntPtr h, int m, IntPtr w, IntPtr l); [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr LoadImageW(IntPtr i, string n, int t, int w, int h, int f); [DllImport("user32")] static extern IntPtr CreatePopupMenu(); [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool AppendMenuW(IntPtr m, int f, IntPtr id, string s); [DllImport("user32")] static extern int TrackPopupMenu(IntPtr m, int f, int x, int y, int r, IntPtr w, IntPtr z); [DllImport("user32")] static extern bool GetCursorPos(out Pt p); [DllImport("user32")] static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32")] static extern bool DestroyMenu(IntPtr m); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int RegisterWindowMessageW(string s);
    [DllImport("user32")] static extern void keybd_event(byte k, byte s, int f, IntPtr e);
    readonly Main win; readonly IntPtr h, icon; readonly Proc proc; readonly int back;
    public Tray(Main w)
    {
        win = w; proc = Go; var c = new Wc { cb = Marshal.SizeOf<Wc>(), proc = proc, name = "AlcoveTray" }; RegisterClassExW(ref c); h = CreateWindowExW(0, "AlcoveTray", "", 0, 0, 0, 0, 0, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); icon = LoadImageW(IntPtr.Zero, Path.Combine(AppContext.BaseDirectory, "alcove.ico"), 1, 32, 32, 0x10); back = RegisterWindowMessageW("TaskbarCreated"); Put();
    }
    Nid New() => new() { cb = Marshal.SizeOf<Nid>(), wnd = h, id = 1, flags = 7, msg = 0x8001, icon = icon, tip = "Alcove", info = "", title = "" };
    void Put() { var d = New(); Shell_NotifyIconW(0, ref d); }
    public void Say(string title, string text) { var d = New(); d.flags = 7 | 0x10; d.title = title.Length > 63 ? title[..63] : title; d.info = text.Length > 255 ? text[..255] : text; d.infoFlags = 0x4 | 0x10 | 0x20; d.big = icon; Shell_NotifyIconW(1, ref d); }
    IntPtr Go(IntPtr w, int m, IntPtr a, IntPtr b)
    {
        if (m == back) Put();
        if (m == 0x8001) switch ((int)b & 0xffff)
            {
                case 0x202 or 0x405: win.Front(); break;
                case 0x205: { var p = CreatePopupMenu(); AppendMenuW(p, 0, 1, W.T("Open Alcove")); AppendMenuW(p, 0, 2, W.T("Quit")); GetCursorPos(out var at); SetForegroundWindow(h); int r = TrackPopupMenu(p, 0x100 | 0x20, at.X, at.Y, 0, h, IntPtr.Zero); DestroyMenu(p); if (r == 1) win.Front(); if (r == 2) win.QuitAll(); break; }
            }
        return DefWindowProcW(w, m, a, b);
    }
    public void Dispose() { var d = New(); Shell_NotifyIconW(2, ref d); }
    const string Run = @"Software\Microsoft\Windows\CurrentVersion\Run";
    public static bool Autostart { get { using var k = Registry.CurrentUser.OpenSubKey(Run); return k?.GetValue("Alcove") != null; } set { using var k = Registry.CurrentUser.CreateSubKey(Run); if (value) k.SetValue("Alcove", $"\"{Environment.ProcessPath}\" --hidden"); else k.DeleteValue("Alcove", false); } }
    /// <summary>Windows' own emoji panel, the one behind Win and full stop.</summary>
    public static void EmojiPanel() { keybd_event(0x5B, 0, 0, IntPtr.Zero); keybd_event(0xBE, 0, 0, IntPtr.Zero); keybd_event(0xBE, 0, 2, IntPtr.Zero); keybd_event(0x5B, 0, 2, IntPtr.Zero); }
}
