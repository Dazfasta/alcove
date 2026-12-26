using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using static Alcove.Kit;
using static Alcove.W;
namespace Alcove;

/// <summary>Ringing: one button that asks the others to come to the lounge, and the card that shows when somebody asks you.</summary>
class Ring
{
    const int Long = 30; readonly Main win; readonly Call call; public readonly Button Button; public readonly Grid All = new() { Background = B(0x99000000), Visibility = Visibility.Collapsed }; readonly TextBlock name = Text("", 20, true); readonly Border seat = new(); readonly Button yes;
    readonly List<string> to = new(); string from, said; readonly DispatcherTimer t = new() { Interval = TimeSpan.FromSeconds(3) }; int n;
    public Ring(Main w, Call c)
    {
        win = w; call = c; Button = Bare("\uE717", T("Ring"), Press_); name.HorizontalAlignment = HorizontalAlignment.Center; seat.HorizontalAlignment = HorizontalAlignment.Center;
        Button Make(string s, string glyph, uint back, Action f) { var b = new Button { Content = Row(9, Icon(glyph, 15, B(0xFFFFFFFF)), Text(T(s), 14, true, B(0xFFFFFFFF))), MinWidth = 128, Height = 40, CornerRadius = new CornerRadius(20), Background = B(back) }; foreach (var k in new[] { "ButtonBackgroundPointerOver", "ButtonBackgroundPressed" }) b.Resources[k] = B(back - 0x22000000); b.Click += (s, e) => f(); return b; }
        yes = Make("Answer", "\uE717", 0xFF1E8E5A, Answer); var l = Text(T("is ringing you"), 14, false, Kit.Quiet); l.HorizontalAlignment = HorizontalAlignment.Center; var card = new Border { Child = Col(6, seat, name.Pad(0, 14), l, Row(12, Make("Decline", "\uE778", 0xFFC4394B, Decline), yes).Pad(0, 20)), Padding = new Thickness(34, 30, 34, 28), CornerRadius = new CornerRadius(12), Background = B(0xFF23263A), BorderBrush = B(0x22FFFFFF), BorderThickness = new Thickness(1), HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, MinWidth = 340 };
        All.Children.Add(card); t.Tick += (s, e) => { n += 3; if (from != null) { if (n >= Long + 8) Missed(); return; } if (to.Count == 0) { t.Stop(); return; } if (n >= Long) { Ends(true); Say("Nobody answered"); return; } Sound.Tone("calling"); };
    }
    void Clock() { n = 0; t.Stop(); t.Start(); }
    List<Mate> Can => win.Here.Where(m => m.Online && !m.Inside && m.Level >= 5).ToList();
    /// <summary>The line in the card about the call, while there is something to say about ringing.</summary>
    public string Says => to.Count > 0 ? T("Ringing {}", string.Join(", ", to.Select(win.NameOf))) : said;
    async void Say(string s, string who = null) { var x = said = who == null ? T(s) : T(s, who); call.Draw(); await System.Threading.Tasks.Task.Delay(5000); if (said == x) { said = null; call.Draw(); } }
    public void Draw()
    {
        bool on = to.Count > 0; var v = Can; var i = (FontIcon)Button.Content; i.Glyph = on ? "\uE778" : "\uE717"; i.Foreground = on ? Red : Res("TextFillColorPrimaryBrush"); Button.IsEnabled = on || v.Count > 0; Button.Opacity = Button.IsEnabled ? 1 : .4; var here = win.Here.Where(m => m.Online).ToList();
        Tip(Button, on ? T("Stop ringing") : v.Count == 1 ? T("Ring {}", v[0].Name_) : v.Count > 1 ? T("Ring everybody who is not in the lounge") : here.Count > 0 && here.All(m => m.Inside) ? T("Everybody is in the lounge already") : T("Nobody to ring right now"));
    }
    public async void Press_()
    {
        if (to.Count > 0) { Ends(true); return; } if (Can.Count == 0 || !call.Inside && !await call.JoinNow()) return; var v = Can; if (v.Count == 0) return; said = null; foreach (var m in v) { Engine.Do("ring", ("who", m.Who), ("on", true)); to.Add(m.Who); } Clock(); call.Draw(); Sound.Tone("calling");
    }
    public void Ends(bool tell) { if (to.Count == 0) return; if (tell) foreach (var w in to) Engine.Do("ring", ("who", w), ("on", false)); to.Clear(); call.Draw(); }
    /// <summary>They came, or they cannot: one less to ring.</summary>
    public bool Less(string w) { bool was = to.Remove(w); if (was) call.Draw(); return was; }
    public void Left(string w) { if (from == w) Missed(); }
    public void Gone(string w) { Left(w); Less(w); }
    public void Rung(string w, bool on)
    {
        if (!on) { if (from == w) Missed(); else if (Less(w)) Say("{} cannot talk right now", win.NameOf(w)); return; }
        var m = win.Of(w); if (call.Inside || from != null || m == null) return; from = w; name.Text = m.Name_; seat.Child = new Face(88, m.Color) { Name_ = m.Name_, Who = w }; All.Visibility = Visibility.Visible; Arrive(All, 0); yes.Focus(FocusState.Programmatic); Clock(); Play(); win.Notify(w, "is ringing you");
    }
    /// <summary>It stops ringing here, whatever the reason.</summary>
    public string Quiet() { var w = from; if (w == null) return null; from = null; t.Stop(); Sound.RingOff(); All.Visibility = Visibility.Collapsed; return w; }
    void Missed() { if (Quiet() is string w) win.Notify(w, "You missed a call"); }
    public async void Answer() { if (Quiet() != null) { win.Front(); if (!call.Inside) await call.JoinNow(); } }
    public void Decline() { if (Quiet() is string w) Engine.Do("ring", ("who", w), ("on", false)); }
    /* for tests */ public string Now => $"{(from == null ? "-" : win.NameOf(from))} {to.Count}";

    // ---------------- the ringtone: Alcove's, your own, or none
    static string Keep => Path.Combine(App.Home, "ringtone"); public static string File_ { get { try { return File.ReadAllText(Keep); } catch { return ""; } } set { if (value == "") File.Delete(Keep); else File.WriteAllText(Keep, value); } }
    void Play() { var f = File_; if (f != "none") Sound.Ring(f, () => win.DispatcherQueue.TryEnqueue(() => { if (from != null) Sound.Ring("", null); else { Sound.RingOff(); win.Shut(); win.Wrong("That file cannot be played"); } })); }
    public FrameworkElement Choice()
    {
        var b = new ComboBox { Width = 190 }; bool busy = false; void Show() { busy = true; var f = File_; b.Items.Clear(); b.Items.Add(T("Alcove's own")); b.Items.Add(f is "" or "none" ? T("A sound of your own") : Path.GetFileNameWithoutExtension(f)); b.Items.Add(T("None")); b.SelectedIndex = f switch { "" => 0, "none" => 2, _ => 1 }; busy = false; } Show();
        b.SelectionChanged += async (s, e) => { if (busy || b.SelectedIndex < 0) return; int i = b.SelectedIndex; if (i == 1) { var p = new Windows.Storage.Pickers.FileOpenPicker { SuggestedStartLocation = Windows.Storage.Pickers.PickerLocationId.MusicLibrary }; foreach (var x in new[] { ".mp3", ".wav", ".m4a", ".flac", ".ogg", ".wma" }) p.FileTypeFilter.Add(x); WinRT.Interop.InitializeWithWindow.Initialize(p, WinRT.Interop.WindowNative.GetWindowHandle(win)); var f = await p.PickSingleFileAsync(); if (f != null) File_ = f.Path; } else File_ = i == 0 ? "" : "none"; win.DispatcherQueue.TryEnqueue(Show); };
        int turn = 0; var hear = Bare("\uE768", T("Listen"), async () => { int me = ++turn; Play(); await System.Threading.Tasks.Task.Delay(5000); if (me == turn && from == null) Sound.RingOff(); }); return Row(6, hear, b);
    }
}
