// The file people download on Windows. It carries Alcove, unpacks it to the side and opens the window that installs it (win/app/Setup.cs).
// That window is WinUI, which comes along with Alcove: this one is only what you see for the few seconds until it is there. --quiet installs without a window.
using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;
[assembly: AssemblyTitle("Alcove")]
[assembly: AssemblyProduct("Alcove")]
[assembly: AssemblyCompany("Dazfasta")]
class Splash : Form
{
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, int a, ref int v, int size);
    static string Say(string en, string sv, string de, string es, string fr, string ar) { switch (CultureInfo.CurrentUICulture.TwoLetterISOLanguageName) { case "sv": return sv; case "de": return de; case "es": return es; case "fr": return fr; case "ar": return ar; default: return en; } }
    readonly float s; readonly Image pic; public int Part;
    public Splash()
    {
        using (var g = Graphics.FromHwnd(IntPtr.Zero)) s = g.DpiX / 96f; using (var f = Assembly.GetExecutingAssembly().GetManifestResourceStream("alcove.ico")) using (var i = new Icon(f, 256, 256)) pic = i.ToBitmap();
        Text = "Alcove"; Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); FormBorderStyle = FormBorderStyle.None; AutoScaleMode = AutoScaleMode.None; StartPosition = FormStartPosition.CenterScreen; ClientSize = new Size((int)(480 * s), (int)(500 * s)); BackColor = Color.FromArgb(26, 29, 43); DoubleBuffered = true;
        HandleCreated += delegate { int round = 2; try { DwmSetWindowAttribute(Handle, 33, ref round, 4); } catch { } }; Shown += delegate { TopMost = true; Activate(); TopMost = false; };
    }
    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics; g.SmoothingMode = SmoothingMode.AntiAlias; g.InterpolationMode = InterpolationMode.HighQualityBicubic; g.DrawImage(pic, 188 * s, 40 * s, 104 * s, 104 * s); var mid = TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter;
        using (var f = new Font("Segoe UI Semibold", 19.5f)) TextRenderer.DrawText(g, "Alcove", f, new Rectangle(0, (int)(156 * s), Width, (int)(40 * s)), Color.White, mid); using (var f = new Font("Segoe UI", 10f)) TextRenderer.DrawText(g, Say("Unpacking", "Packar upp", "Wird entpackt", "Descomprimiendo", "Décompression", "جارٍ فك الضغط") + ": " + Part + " %", f, new Rectangle(0, (int)(330 * s), Width, (int)(26 * s)), Color.FromArgb(157, 163, 184), mid);
        Bar(g, 300, Color.FromArgb(52, 56, 74)); Bar(g, 3f * Part, Color.FromArgb(128, 148, 255));
    }
    void Bar(Graphics g, float w, Color c) { if (w < 4) return; using (var p = new Pen(c, 4 * s) { StartCap = LineCap.Round, EndCap = LineCap.Round }) g.DrawLine(p, 92 * s, 316 * s, (92 + w - 4) * s, 316 * s); }

    [STAThread] static int Main(string[] a)
    {
        bool first, quiet = a.Contains("--quiet") || a.Contains("/quiet") || a.Contains("/S"); int code = 1; string wrong = null; var dir = Path.Combine(Path.GetTempPath(), "Alcove-setup-" + Process.GetCurrentProcess().Id);
        using (var here = new EventWaitHandle(false, EventResetMode.AutoReset, "Alcove-setup-" + Environment.UserName, out first))
        {
            if (!first) return 1; Application.EnableVisualStyles(); Application.SetCompatibleTextRenderingDefault(false); var win = quiet ? null : new Splash();
            Action<int> say = delegate(int p) { if (win != null) try { win.BeginInvoke((Action)delegate { win.Part = p; win.Invalidate(); }); } catch { } };
            ThreadStart work = delegate
            {
                try
                {
                    Unpack(dir, say); var i = new ProcessStartInfo(Path.Combine(dir, "Alcove", "Alcove.exe"), "--setup" + (quiet ? " --quiet" : "")) { UseShellExecute = false, WorkingDirectory = Path.GetTempPath() };
                    using (var p = Process.Start(i)) { bool up = false; while (!p.WaitForExit(50)) if (!up && here.WaitOne(0)) { up = true; if (win != null) win.BeginInvoke((Action)win.Hide); } code = p.ExitCode; if (!up && !quiet) wrong = "Alcove.exe: " + code; }
                }
                catch (Exception x) { wrong = x.Message; }
                for (int i = 0; i < 20 && Directory.Exists(dir); i++) try { Directory.Delete(dir, true); } catch { Thread.Sleep(250); }
                if (win != null) win.BeginInvoke((Action)Application.ExitThread);
            };
            if (win == null) work(); else { win.Shown += delegate { new Thread(work) { IsBackground = true }.Start(); }; win.FormClosing += delegate(object o, FormClosingEventArgs e) { if (e.CloseReason == CloseReason.UserClosing) e.Cancel = true; }; Application.Run(win); }
        }
        if (wrong != null) { if (quiet) Console.Error.WriteLine(wrong); else MessageBox.Show(Say("It did not work", "Det gick inte", "Es hat nicht geklappt", "No funcionó", "Cela n’a pas fonctionné", "لم ينجح الأمر") + ": " + wrong, "Alcove", MessageBoxButtons.OK, MessageBoxIcon.Error); return 1; }
        return code;
    }
    static void Unpack(string dir, Action<int> say)
    {
        using (var f = Assembly.GetExecutingAssembly().GetManifestResourceStream("app.zip")) using (var z = new ZipArchive(f))
        {
            long all = Math.Max(1, z.Entries.Sum(delegate(ZipArchiveEntry e) { return e.Length; })), n = 0; int was = -1;
            foreach (var e in z.Entries) { if (e.Name == "") continue; var to = Path.Combine(dir, e.FullName.Replace('/', '\\')); Directory.CreateDirectory(Path.GetDirectoryName(to)); e.ExtractToFile(to, true); n += e.Length; int p = (int)(n * 100 / all); if (p != was) say(was = p); }
        }
    }
}
