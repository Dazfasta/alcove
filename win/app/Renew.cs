using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text.Json;
using System.Threading;
using System.Threading.Tasks;
using static Alcove.W;
namespace Alcove;

/// <summary>A new version: said in a line on top, fetched and put in place with one press.</summary>
sealed class Renew
{
    readonly Main win; string newest; bool busy; readonly Button act = new(); readonly DispatcherTimer often = new() { Interval = TimeSpan.FromHours(12) };
    internal readonly InfoBar Bar = new() { IsClosable = true, Severity = InfoBarSeverity.Informational, Margin = new Thickness(12, 0, 12, 8), Visibility = Visibility.Collapsed };
    internal string Said = T("The version you have"); internal string Newest => newest ?? ""; string note_; internal Action<string, string, bool> Tell;          // the row in the settings, while they are open
    static string Dir => Path.Combine(App.Home, "update"); static string Here => AppContext.BaseDirectory.TrimEnd('\\'); public static string Version => JsonDocument.Parse(Engine.Ask("version")).RootElement.GetString();
    public Renew(Main w)
    {
        win = w; Bar.ActionButton = act; act.Click += (s, e) => Go(); Bar.Closed += (s, e) => Bar.Visibility = Visibility.Collapsed; often.Tick += (s, e) => Look(false);
        var f = Path.Combine(App.Home, "version"); var was = File.Exists(f) ? File.ReadAllText(f) : ""; var wrong = Path.Combine(App.Home, "update-wrong"); if (File.Exists(wrong)) { Line(T("The update did not work") + ": " + File.ReadAllText(wrong), null, InfoBarSeverity.Warning); File.Delete(wrong); } else if (was != "" && was != Version) Line(T("Alcove is updated to {}", Version), null, InfoBarSeverity.Success); if (was != Version) { File.WriteAllText(f, Version); Place.Listed(); }
        bool test = Environment.GetEnvironmentVariable("ALCOVE_UPDATE") != null; if (App.Own && !test) return; Start(test ? 1 : 12);
    }
    async void Start(int s) { await Task.Run(() => { for (int i = 0; i < 20; i++) try { if (Directory.Exists(Dir)) Directory.Delete(Dir, true); return; } catch { Thread.Sleep(500); } }); await Task.Delay(s * 1000); Look(false); often.Start(); }
    void Line(string text, string button, InfoBarSeverity how = InfoBarSeverity.Informational) { Bar.Severity = how; Bar.Message = text; act.Content = button; act.Visibility = button == null ? Visibility.Collapsed : Visibility.Visible; Bar.Visibility = Visibility.Visible; Bar.IsOpen = true; }
    void Row(string text) { Said = text; Tell?.Invoke(text, Word, !busy); } internal string Word => T(newest == null ? "Look now" : "Update"); internal bool Free => !busy;
    internal void Press() { if (newest == null) Look(true); else Go(); }
    async void Look(bool asked)
    {
        if (busy || !asked && Main.Has("do-not-look-for-new")) return; if (asked) { busy = true; Row(T("Looking")); } var r = await Task.Run(() => JsonDocument.Parse(Engine.Ask("newer", ("dir", Dir))).RootElement); if (asked) busy = false; else if (busy) return;
        if (r.TryGetProperty("version", out var v)) { newest = v.GetString(); if (newest != null) { Line(T("Alcove {} is here", newest), T("Update")); Row(T("Alcove {} is here", newest)); } else if (asked) Row(T("You have the newest one")); } else if (asked) Row(T("GitHub did not answer. Try again later"));
    }
    internal async void Go()
    {
        if (busy) return; if (win.call.Inside) { win.Wrong("You are in a call. Update when you have left it"); return; } busy = true; void Both(string s) { if (s == note_) return; note_ = s; Line(s, null); Row(s); }
        Both(T("Fetching: {} %", "0")); var t = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(150) }; t.Tick += (s, e) => { var p = Engine.Ask("percent"); Both(p == "100" ? T("Putting it in place") : T("Fetching: {} %", p)); }; t.Start();
        try
        {
            var exe = await Task.Run(() =>
            {
                var probe = Path.Combine(Here, ".alcove-probe"); File.WriteAllText(probe, ""); File.Delete(probe);          // a folder nobody may write in is better known now than halfway
                var r = JsonDocument.Parse(Engine.Ask("fetch", ("dir", Dir))).RootElement; if (r.TryGetProperty("wrong", out var w)) throw new IOException(w.GetString());
                var to = Path.Combine(Dir, "new"); if (Directory.Exists(to)) Directory.Delete(to, true); ZipFile.ExtractToDirectory(r.GetProperty("file").GetString(), to); return Path.Combine(to, "Alcove", "Alcove.exe");
            });
            var i = new ProcessStartInfo(exe) { UseShellExecute = false, WorkingDirectory = Path.GetDirectoryName(exe) }; i.ArgumentList.Add("--replace"); i.ArgumentList.Add(Environment.ProcessId.ToString()); i.ArgumentList.Add(Here); Process.Start(i); t.Stop(); win.QuitAll();
        }
        catch (Exception x) { t.Stop(); busy = false; Line(T("The update did not work") + ": " + T(x.Message), T("Try again"), InfoBarSeverity.Warning); Row(T("The update did not work")); }
    }

    /// <summary>The new one, started from where it was unpacked: waits until the old one has gone, takes its place, and opens. If anything is in the way, the old one is put back.</summary>
    internal static void Replace(int old, string to)
    {
        try { using var p = Process.GetProcessById(old); if (!p.WaitForExit(30000)) p.Kill(); } catch { }
        var away = Path.Combine(to, ".old"); var moved = new List<(string From, string To)>(); var made = new List<string>();
        static void Again(Action f) { for (int i = 0; ; i++) try { f(); return; } catch (Exception x) when (i < 40 && (x is IOException || x is UnauthorizedAccessException)) { Thread.Sleep(250); } }
        try
        {
            if (Directory.Exists(away)) Directory.Delete(away, true);
            foreach (var f in Directory.EnumerateFiles(Here, "*", SearchOption.AllDirectories).ToList())
            {
                var rel = Path.GetRelativePath(Here, f); var there = Path.Combine(to, rel); Directory.CreateDirectory(Path.GetDirectoryName(there));
                if (File.Exists(there)) { var o = Path.Combine(away, rel); Directory.CreateDirectory(Path.GetDirectoryName(o)); Again(() => File.Move(there, o)); moved.Add((there, o)); }
                made.Add(there); Again(() => File.Copy(f, there, true));
            }
        }
        catch (Exception x)
        {
            foreach (var f in made) try { Again(() => File.Delete(f)); } catch { }
            foreach (var (a, b) in moved) try { Again(() => File.Move(b, a, true)); } catch { }
            try { File.WriteAllText(Path.Combine(App.Home, "update-wrong"), x.Message); } catch { }
        }
        try { Directory.Delete(away, true); } catch { }
        Process.Start(new ProcessStartInfo(Path.Combine(to, "Alcove.exe")) { UseShellExecute = false, WorkingDirectory = to });
    }
}
