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
        int g = Array.IndexOf(arg, "--again"); if (g > 0 && arg.Length > g + 1 && int.TryParse(arg[g + 1], out int gone)) try { System.Diagnostics.Process.GetProcessById(gone).WaitForExit(8000); } catch { }          // the one before us, in the language before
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
    /// <summary>The languages to choose from, by their own names. The first one is whatever Windows speaks.</summary>
    public static readonly (string Id, string Name)[] Langs = { ("", ""), ("en", "English"), ("sv", "Svenska"), ("de", "Deutsch"), ("es", "Español"), ("fr", "Français"), ("ar", "العربية") };
    static string Keep => Path.Combine(App.Home, "language"); static bool Known(string l) => l != "" && Array.Exists(Langs, x => x.Id == l);
    public static string Chosen { get { try { var l = File.ReadAllText(Keep).Trim(); return Known(l) ? l : ""; } catch { return ""; } } set { if (value == "") File.Delete(Keep); else File.WriteAllText(Keep, value); } }
    static string Now_() { var l = Environment.GetEnvironmentVariable("ALCOVE_LANG") ?? (Chosen is var c && c != "" ? c : System.Globalization.CultureInfo.CurrentUICulture.TwoLetterISOLanguageName); return Known(l) ? l : "en"; }
    static readonly string Lang = Now_(); static readonly System.Collections.Generic.Dictionary<string, string> Mine = In(Lang);
    public static readonly FlowDirection Way = Lang == "ar" ? FlowDirection.RightToLeft : FlowDirection.LeftToRight;
    public static string Date(DateTime t) => t.ToString(Lang switch { "de" => "d. MMMM yyyy", "es" => "d 'de' MMMM 'de' yyyy", _ => "d MMMM yyyy" }, System.Globalization.CultureInfo.GetCultureInfo(Lang));
    public static string T(string s) => Mine.TryGetValue(s, out var v) ? v : s;
    public static string T(string s, string x) => T(s).Replace("{}", x);
}
