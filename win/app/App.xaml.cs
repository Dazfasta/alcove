using Microsoft.UI.Xaml;
using System;
using System.IO;
using System.Threading;
namespace Alcove;
public partial class App : Application
{
    static Mutex one; public static Main Win;
    public static string Home => Environment.GetEnvironmentVariable("ALCOVE_HOME") ?? Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Alcove");
    public static bool Own => Environment.GetEnvironmentVariable("ALCOVE_HOME") != null;
    public App() { InitializeComponent(); UnhandledException += (s, e) => { try { File.AppendAllText(Path.Combine(Home, "wrong.txt"), DateTime.Now + " " + e.Exception + "\n"); } catch { } e.Handled = true; }; }
    protected override void OnLaunched(LaunchActivatedEventArgs a)
    {
        var arg = Environment.GetCommandLineArgs(); if (Setup.Asked(arg)) return; Directory.CreateDirectory(Home); int k = Array.IndexOf(arg, "--replace");
        if (k > 0 && arg.Length > k + 2) { new Thread(() => { try { Renew.Replace(int.Parse(arg[k + 1]), arg[k + 2]); } finally { Environment.Exit(0); } }).Start(); return; }
        if (!Own)
        {
            one = new Mutex(true, "Alcove-one-" + Environment.UserName, out bool first); var wake = new EventWaitHandle(false, EventResetMode.AutoReset, "Alcove-open-" + Environment.UserName);
            if (!first) { wake.Set(); Environment.Exit(0); return; }          // already running: that window comes forward
            var ui = Microsoft.UI.Dispatching.DispatcherQueue.GetForCurrentThread(); new Thread(() => { while (true) { wake.WaitOne(); ui.TryEnqueue(() => Win?.Front()); } }) { IsBackground = true }.Start();
        }
        Win = new Main(); if (Array.IndexOf(Environment.GetCommandLineArgs(), "--hidden") < 0) Win.Activate();
    }
}
static partial class W
{
    static readonly bool Swedish = (Environment.GetEnvironmentVariable("ALCOVE_LANG") ?? System.Globalization.CultureInfo.CurrentUICulture.TwoLetterISOLanguageName) == "sv";
    public static string T(string s) => Swedish && Sv.TryGetValue(s, out var v) ? v : s;
    public static string T(string s, string x) => T(s).Replace("{}", x);
}
