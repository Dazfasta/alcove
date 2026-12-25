using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.Win32;
using System;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using static Alcove.Kit;
using static Alcove.W;
namespace Alcove;

/// <summary>Where an installed Alcove lives. Only for the person who installs it, so Windows never asks for an administrator.</summary>
static class Place
{
    static readonly string Local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData); static string Here => AppContext.BaseDirectory.TrimEnd('\\');
    public static readonly string Dir = Path.Combine(Local, "Programs", "Alcove"), Exe = Path.Combine(Dir, "Alcove.exe"), Kept = Path.Combine(Local, "Alcove");
    public static readonly string Menu = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "Alcove.lnk"), Desk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "Alcove.lnk");
    const string List = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\Alcove", Run = @"Software\Microsoft\Windows\CurrentVersion\Run";
    static bool Ours(string dir) => File.Exists(Path.Combine(dir, "alcove_engine.dll")); public static bool Have => Ours(Dir); public static string Version => typeof(Place).Assembly.GetName().Version.ToString(3);
    static void Again(Action f) { for (int i = 0; ; i++) try { f(); return; } catch (Exception x) when (i < 30 && (x is IOException || x is UnauthorizedAccessException)) { Thread.Sleep(200); } }
    static void Wipe(string dir) { if (Directory.Exists(dir)) Again(() => Directory.Delete(dir, true)); }

    /// <summary>Every other Alcove that is open, also one that was only unpacked somewhere: there can be only one at a time.</summary>
    static void Stop() { foreach (var p in Process.GetProcessesByName("Alcove")) try { if (p.Id != Environment.ProcessId && Ours(Path.GetDirectoryName(p.MainModule.FileName))) { p.Kill(); p.WaitForExit(8000); } } catch { } }

    static void Link(string where)
    {
        dynamic sh = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell")), l = sh.CreateShortcut(where); l.TargetPath = Exe; l.WorkingDirectory = Dir; l.Description = T("Peer-to-peer chat, voice and streaming"); l.Save(); Marshal.ReleaseComObject(l); Marshal.ReleaseComObject(sh);
    }

    /// <summary>Put beside the old one first, and changed for it at the end: whatever goes wrong, one of them is whole.</summary>
    public static void Install(bool desk, bool start, Action<int> percent)
    {
        string fresh = Dir + ".new", old = Dir + ".old"; if (Directory.Exists(Dir) && !Ours(Dir) && Directory.EnumerateFileSystemEntries(Dir).Any()) throw new IOException(T("There is something else in the folder already") + ": " + Dir);
        Wipe(fresh); long done = 0; var files = new DirectoryInfo(Here).GetFiles("*", SearchOption.AllDirectories); long all = Math.Max(1, files.Sum(f => f.Length)); int was = -1;
        try
        {
            foreach (var f in files) { var to = Path.Combine(fresh, Path.GetRelativePath(Here, f.FullName)); Directory.CreateDirectory(Path.GetDirectoryName(to)); f.CopyTo(to, true); done += f.Length; int now = (int)(done * 96 / all); if (now != was) percent(was = now); }
            Stop(); Wipe(old); if (Directory.Exists(Dir)) Again(() => Directory.Move(Dir, old)); try { Again(() => Directory.Move(fresh, Dir)); } catch { if (Directory.Exists(old)) Directory.Move(old, Dir); throw; }
        }
        catch { try { Wipe(fresh); } catch { } throw; }
        percent(98); try { Wipe(old); } catch { }
        Link(Menu); if (desk) Link(Desk); else File.Delete(Desk);
        using (var k = Registry.CurrentUser.CreateSubKey(List))
        {
            k.SetValue("DisplayName", "Alcove"); k.SetValue("DisplayVersion", Version); k.SetValue("Publisher", "Dazfasta"); k.SetValue("DisplayIcon", Exe); k.SetValue("InstallLocation", Dir); k.SetValue("URLInfoAbout", "https://github.com/Dazfasta/alcove");
            k.SetValue("UninstallString", $"\"{Exe}\" --uninstall"); k.SetValue("QuietUninstallString", $"\"{Exe}\" --uninstall --quiet"); k.SetValue("EstimatedSize", (int)(all / 1024), RegistryValueKind.DWord); k.SetValue("NoModify", 1, RegistryValueKind.DWord); k.SetValue("NoRepair", 1, RegistryValueKind.DWord);
        }
        using (var k = Registry.CurrentUser.CreateSubKey(Run)) if (start) k.SetValue("Alcove", $"\"{Exe}\" --hidden"); else k.DeleteValue("Alcove", false);
        percent(100);
    }

    /// <summary>The new number in Windows' list, after an update inside the app. Only for an Alcove that was installed, not one that was unpacked by hand.</summary>
    public static void Listed() { try { using var k = Registry.CurrentUser.OpenSubKey(List, true); if (k != null && Here.Equals(k.GetValue("InstallLocation") as string, StringComparison.OrdinalIgnoreCase)) k.SetValue("DisplayVersion", Version); } catch { } }

    /// <summary>A program that runs cannot delete itself: everything else goes now, and the folder when this window has closed.</summary>
    public static void Remove(bool history)
    {
        Stop(); File.Delete(Menu); File.Delete(Desk); using (var k = Registry.CurrentUser.CreateSubKey(Run)) if (k.GetValue("Alcove") is string v && v.Contains(Dir, StringComparison.OrdinalIgnoreCase)) k.DeleteValue("Alcove", false);
        Registry.CurrentUser.DeleteSubKeyTree(List, false); if (history) Wipe(Kept); if (!Have) return; Environment.CurrentDirectory = Path.GetTempPath();
        AppDomain.CurrentDomain.ProcessExit += (s, e) => Process.Start(new ProcessStartInfo("cmd.exe", $"/c for /l %i in (1,1,30) do @if exist \"{Dir}\" (ping -n 2 127.0.0.1 >nul & rmdir /s /q \"{Dir}\" 2>nul)") { CreateNoWindow = true, UseShellExecute = false, WorkingDirectory = Path.GetTempPath() });
    }
}

/// <summary>The window that puts Alcove on the computer, and the one that takes it away. The downloaded file unpacks Alcove and opens this.</summary>
sealed partial class Setup : Window
{
    readonly bool put; bool busy, done; readonly TextBlock head = Text("", 26, true), words = Text("", 14, false, Quiet), said = Text("", 13, false, Quiet); readonly ProgressBar bar = new() { Width = 300, Maximum = 100 }; readonly ToggleSwitch a, b; readonly Border card; readonly StackPanel work; readonly Button go, no; readonly Grid mark = new() { Width = 104, Height = 104 };
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr h);
    /// <summary>Asked for on the command line. True: this start was for it, and not for the app.</summary>
    public static bool Asked(string[] arg)
    {
        bool put = arg.Contains("--setup"), away = arg.Contains("--uninstall"); if (!put && !away) return false;
        if (arg.Contains("--quiet")) { int r = 0; try { if (put) Place.Install(File.Exists(Place.Desk), Tray.Autostart, _ => { }); else Place.Remove(false); } catch (Exception x) { Console.Error.WriteLine(x.Message); r = 1; } Environment.Exit(r); }
        new Setup(put).Activate(); return true;
    }
    static Grid Line(string text, ToggleSwitch s) { s.OnContent = s.OffContent = ""; s.MinWidth = 0; s.Margin = new Thickness(0, 0, -10, 0); AutomationProperties.SetName(s, text); var g = Cols(Star, Auto); g.MinHeight = 46; g.Children.Add(Text(text)); g.Children.Add(s.At(1)); return g; }
    Setup(bool p)
    {
        put = p; Tint(Accent.Color); Title = "Alcove"; SystemBackdrop = new Microsoft.UI.Xaml.Media.MicaBackdrop { Kind = Microsoft.UI.Composition.SystemBackdrops.MicaKind.BaseAlt }; ExtendsContentIntoTitleBar = true; AppWindow.TitleBar.PreferredHeightOption = TitleBarHeightOption.Tall; Light(AppWindow.TitleBar); AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "alcove.ico"));
        var pr = (OverlappedPresenter)AppWindow.Presenter; pr.IsResizable = pr.IsMaximizable = pr.IsMinimizable = false; var s = GetDpiForWindow(WinRT.Interop.WindowNative.GetWindowHandle(this)) / 96.0; AppWindow.Resize(new((int)(480 * s), (int)(500 * s))); var area = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Primary).WorkArea; AppWindow.Move(new(area.X + (area.Width - AppWindow.Size.Width) / 2, area.Y + (area.Height - AppWindow.Size.Height) / 2));
        mark.Children.Add(new Image { FlowDirection = FlowDirection.LeftToRight, Source = new Microsoft.UI.Xaml.Media.Imaging.BitmapImage(new Uri(Path.Combine(AppContext.BaseDirectory, "alcove.ico"))) }); foreach (var t in new[] { head, words, said }) { t.HorizontalAlignment = HorizontalAlignment.Center; t.TextAlignment = TextAlignment.Center; t.TextWrapping = TextWrapping.Wrap; t.MaxWidth = 380; }
        a = new(); b = new(); if (put) { head.Text = "Alcove"; words.Text = T("Peer-to-peer chat, voice and streaming"); a.IsOn = File.Exists(Place.Desk) || !Place.Have; b.IsOn = Tray.Autostart; } else { head.Text = T("Uninstall Alcove?"); Keep(); a.Toggled += (o, e) => Keep(); }
        var rows = put ? Col(0, Line(T("Shortcut on the desktop"), a), new Border { Height = 1, Background = B(0x14FFFFFF) }, Line(T("Start with the computer"), b)) : Col(0, Line(T("Delete friends and history too"), a)); card = new Border { Child = rows, Width = 380, CornerRadius = new CornerRadius(8), Background = B(0x0FFFFFFF), BorderBrush = B(0x14FFFFFF), BorderThickness = new Thickness(1), Padding = new Thickness(16, 2, 16, 2) };
        work = Col(12, bar, said); work.Visibility = Visibility.Collapsed; work.HorizontalAlignment = HorizontalAlignment.Center;
        go = Word(T(!put ? "Uninstall" : Place.Have ? "Update" : "Install"), Go, true); go.MinWidth = 184; go.MinHeight = 38; no = Word(T("Cancel"), Close); no.MinWidth = 184; no.MinHeight = 38; no.Visibility = put ? Visibility.Collapsed : Visibility.Visible; var keys = Row(12, go, no); keys.HorizontalAlignment = HorizontalAlignment.Center;
        var foot = Text(put ? T("Version {}", Place.Version) : "", 12, false, Quiet); foot.HorizontalAlignment = HorizontalAlignment.Center;
        var top = Col(0, mark, head.Pad(0, 14), words.Pad(0, 6)); var mid = new Grid(); mid.Children.Add(card); mid.Children.Add(work); mid.VerticalAlignment = VerticalAlignment.Center; var all = Rows(Px(40), Auto, Star, Auto, Px(40)); all.Background = B(Microsoft.UI.Composition.SystemBackdrops.MicaController.IsSupported() ? 0x8C171A2Bu : 0xFF1A1D2Bu); var grip = new Grid { Background = B(0) }; all.Children.Add(grip); SetTitleBar(grip);
        all.Children.Add(top.At(0, 1)); all.Children.Add(mid.At(0, 2)); all.Children.Add(keys.At(0, 3)); all.Children.Add(foot.At(0, 4)); all.FlowDirection = W.Way; Content = all; AppWindow.Closing += (o, e) => e.Cancel = busy; Closed += (o, e) => Environment.Exit(done ? 0 : 2);
        all.Loaded += (o, e) => { pr.IsAlwaysOnTop = true; pr.IsAlwaysOnTop = false; go.Focus(FocusState.Programmatic); if (EventWaitHandle.TryOpenExisting("Alcove-setup-" + Environment.UserName, out var here)) here.Set(); foreach (var x in new UIElement[] { top, card, keys }) Glide(x); };
    }
    void Keep() => words.Text = T(a.IsOn ? "Your friends and everything you have written are deleted from this computer. This cannot be undone." : "Your friends and what you have written stay on this computer, in case you install it again.");
    async void Go()
    {
        if (busy) return; if (done) { if (put) Process.Start(new ProcessStartInfo(Place.Exe) { UseShellExecute = false, WorkingDirectory = Place.Dir }); Close(); return; }
        busy = true; go.IsEnabled = no.IsEnabled = false; card.Visibility = Visibility.Collapsed; bar.Value = 0; bar.IsIndeterminate = !put; work.Visibility = Visibility.Visible; said.Text = put ? T("Installing: {} %", "0") : T("Removing"); bool x1 = a.IsOn, x2 = b.IsOn; string wrong = null;
        await Task.Run(() => { try { if (put) Place.Install(x1, x2, p => DispatcherQueue.TryEnqueue(() => { bar.Value = p; said.Text = T("Installing: {} %", p.ToString()); })); else Place.Remove(x1); } catch (Exception x) { wrong = x.Message; } });
        busy = false; go.IsEnabled = no.IsEnabled = true; bar.IsIndeterminate = false; work.Visibility = Visibility.Collapsed; if (wrong != null) { words.Text = T("It did not work") + ": " + wrong; go.Content = T("Try again"); card.Visibility = Visibility.Visible; return; }
        done = true; no.Visibility = Visibility.Collapsed; head.Text = T(put ? "Alcove is installed" : "Alcove is gone"); words.Text = put ? T("You find it in the Start menu") : ""; go.Content = T(put ? "Open Alcove" : "Close"); go.Focus(FocusState.Programmatic);
        if (put) { var ok = new Grid { Width = 34, Height = 34, HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Bottom }; ok.Children.Add(new Microsoft.UI.Xaml.Shapes.Ellipse { Fill = Green, Stroke = B(0xFF1A1D2B), StrokeThickness = 3 }); ok.Children.Add(Icon("\uE73E", 14, B(0xFF0B1F12))); mark.Children.Add(ok); ok.Loaded += (o, e) => Arrive(ok, 10, 0.4f); }
    }
}
