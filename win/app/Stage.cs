using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text.Json;
using Windows.Graphics.Capture;
using WinRT;
using static Alcove.Kit;
using static Alcove.W;
namespace Alcove;

/// <summary>The friend's stream above the chat, and streaming yourself. The pictures are made and drawn by the engine.</summary>
class Stage
{
    [DllImport("alcove_engine")] static extern int alcove_show(IntPtr item, int height, int fps, int sound);
    [DllImport("alcove_engine")] static extern IntPtr alcove_sheet();
    [DllImport("alcove_engine")] static extern int alcove_game(IntPtr window, uint pid, int height, int fps, int sound);
    [ComImport, Guid("63AAD0B8-7C24-40FF-85A8-640D944CC325"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ISwapChainPanelNative { [PreserveSig] int SetSwapChain(IntPtr chain); }
    static readonly int[] Heights = { 9999, 1440, 1080, 720 }; static readonly int[] Rates = { 30, 60, 100 }; static readonly int[] KeptRate = { 1, 0, 2 }; /* 0 has meant 60 since the first version */
    readonly Main win; readonly Call call; public readonly Grid All = new(); readonly Border bar, frame; readonly SwapChainPanel panel = new() { FlowDirection = FlowDirection.LeftToRight }; readonly TextBlock barText = Text(""), tag = Text("", 12.5, true); readonly Button watch, full; readonly Border glassTop, glassRight, glass; readonly TextBlock qualityTag = Text("", 13, true); readonly Slider volume; readonly ComboBox quality; readonly DispatcherTimer tick = new() { Interval = TimeSpan.FromSeconds(1) }, rest = new() { Interval = TimeSpan.FromSeconds(2.6) };
    public readonly Border PeekBox; readonly Image peek = new() { FlowDirection = FlowDirection.LeftToRight, Stretch = Stretch.Uniform }; Microsoft.UI.Xaml.Media.Imaging.WriteableBitmap sheet; public string PeekSize => sheet == null ? "none" : $"{sheet.PixelWidth}x{sheet.PixelHeight}";
    public readonly StackPanel MineRow, MineBox; readonly TextBlock mineText = Text("", 13);
    /// <summary>Whose stream is on.</summary>
    public string Watching { get; private set; } public bool Mine { get; private set; } public bool Wide { get; private set; } List<string> viewers = new(); int seconds; Mate Offer => win.Here.FirstOrDefault(m => m.Shows); public string Way = ""; public int Fps, Tall;

    public Stage(Main w, Call c)
    {
        win = w; call = c; watch = Word(T("Watch"), () => Look(Offer?.Who), true); watch.MinHeight = 32; watch.Padding = new Thickness(18, 0, 18, 0); var live = Live(); var bg = Cols(Auto, Star, Auto); bg.Children.Add(live); bg.Children.Add(barText.At(1).Pad(12)); bg.Children.Add(watch.At(2)); bar = new Border { Child = bg, Margin = new Thickness(18, 12, 18, 0), Padding = new Thickness(14, 8, 8, 8), CornerRadius = new CornerRadius(8), Background = B(0x14FFFFFF), BorderBrush = B(0x18FFFFFF), BorderThickness = new Thickness(1), Visibility = Visibility.Collapsed };
        SolidColorBrush Smoke() => B(0xCC1B1F30); glassRight = new Border { Child = Row(8, qualityTag, Live()), HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(12), Padding = new Thickness(13, 6, 8, 6), CornerRadius = new CornerRadius(7), Background = B(0xCC1B1F30), OpacityTransition = new ScalarTransition() }; glassTop = new Border { Child = tag, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(12), Padding = new Thickness(8, 6, 13, 6), CornerRadius = new CornerRadius(7), Background = Smoke(), OpacityTransition = new ScalarTransition() };
        volume = new Slider { Minimum = 0, Maximum = 150, Value = 100, Width = 110, VerticalAlignment = VerticalAlignment.Center }; volume.ValueChanged += (s, e) => { if (hush.IsChecked == true) hush.IsChecked = false; else Loud(); volume2.Value = volume.Value; }; volume2.ValueChanged += (s, e) => volume.Value = volume2.Value; hush.Checked += (s, e) => Loud(); hush.Unchecked += (s, e) => Loud(); pop = Bare("\uE8A7", T("Watch in its own window"), () => Pop(own == null)); away = Word(T("Watch in its own window"), () => { menu.Hide(); Pop(own == null); }); menu = new Flyout { Content = Col(8, hush, volume2, away) }; Tip(volume, T("Volume of the stream")); quality = new ComboBox { ItemsSource = new[] { T("Best"), "1440p", "1080p", "720p" }, SelectedIndex = 0, MinWidth = 92 }; Tip(quality, T("Quality. Choose a lower one if it stutters")); quality.SelectionChanged += (s, e) => { if (Watching != null) Engine.Do("watch", ("who", Watching), ("height", Heights[quality.SelectedIndex])); };
        full = Bare("\uE740", T("Full screen"), () => Full(!Wide)); var shut = Press("\uE711", T("Stop watching"), () => Look(null), 36, 34); shut.Background = Red; glass = new Border { Child = Row(10, Icon("\uE767", 15), volume, quality, pop, full, shut), HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Bottom, Margin = new Thickness(12), Padding = new Thickness(14, 6, 6, 6), CornerRadius = new CornerRadius(8), Background = Smoke(), BorderBrush = B(0x22FFFFFF), BorderThickness = new Thickness(1), OpacityTransition = new ScalarTransition() };
        frame = new Border { Child = new Grid { Children = { panel, glassTop, glassRight, glass } }, Margin = new Thickness(18, 12, 18, 0), CornerRadius = new CornerRadius(8), Background = B(0xFF000000), Visibility = Visibility.Collapsed, Height = 380 }; panel.SizeChanged += (s, e) => Size(); All.SizeChanged += (s, e) => { if (e.PreviousSize.Width != e.NewSize.Width) Fit(); }; panel.CompositionScaleChanged += (s, e) => Size(); frame.PointerMoved += (s, e) => Wake(); frame.RightTapped += (s, e) => menu.ShowAt(frame, new Microsoft.UI.Xaml.Controls.Primitives.FlyoutShowOptions { Position = e.GetPosition(frame) }); frame.DoubleTapped += (s, e) => { if (e.OriginalSource is SwapChainPanel or Border) Full(!Wide); }; All.Children.Add(bar); All.Children.Add(frame);
        rest.Tick += (s, e) => { rest.Stop(); if (!quality.IsDropDownOpen) glass.Opacity = glassTop.Opacity = glassRight.Opacity = 0; }; tick.Tick += (s, e) => { var a = JsonDocument.Parse(Engine.Ask("shown")).RootElement; Fps = a[0].GetInt32(); Tall = a[1].GetInt32(); if (a[3].GetBoolean()) Lighter(); var shape = Tall > 0 ? a[2].GetInt32() / (double)Tall : 0; if (Math.Abs(shape - ratio) > .005) { ratio = shape; Fit(); } seconds++; tag.Text = Tall > 0 ? win.NameOf(Watching) : T(seconds > 12 ? "Nothing has arrived yet" : "Starting"); var set = win.Of(Watching)?.ShowFps ?? 0; qualityTag.Text = Tall > 0 ? $"{Tall}p {(set > 0 ? set : Fps)} FPS" : ""; };
        PeekBox = new Border { Child = peek, CornerRadius = new CornerRadius(7), Background = B(0xFF000000), HorizontalAlignment = HorizontalAlignment.Center, MaxHeight = 132, Visibility = Visibility.Collapsed }; Tip(PeekBox, T("What the others see"));
        MineRow = Row(8, Live(), mineText); var other = Word(T("Change"), Change); Tip(other, T("Show another screen or window")); var stop = Word(T("Stop"), StopMine); Tip(stop, T("Stop streaming")); stop.Background = Red; var two = Cols(Star, Star); two.ColumnSpacing = 6; other.HorizontalAlignment = stop.HorizontalAlignment = HorizontalAlignment.Stretch; two.Children.Add(other.At(0)); two.Children.Add(stop.At(1)); MineBox = Col(8, PeekBox, MineRow, two); MineBox.Visibility = Visibility.Collapsed;
    }
    // ---------------- the stream in a window of its own
    Window own; Grid home; readonly Button pop, away; readonly Flyout menu; readonly CheckBox hush = new() { Content = T("Mute") }; readonly Slider volume2 = new() { Minimum = 0, Maximum = 150, Value = 100, Width = 190 };
    void Loud() => Engine.Do("volume", ("which", "show"), ("v", hush.IsChecked == true ? 0.0 : volume.Value / 100));
    public bool Popped => own != null && frame.XamlRoot == home.XamlRoot;
    public void Shh(bool on) => hush.IsChecked = on;
    public void Pop(bool on)
    {
        if (on == (own != null) || on && Watching == null) return; if (Wide) Full(false);
        if (on)
        {
            All.Children.Remove(frame); home = new Grid { RequestedTheme = ElementTheme.Dark, Background = B(0xFF000000), Children = { frame } }; frame.Margin = new Thickness(0); frame.CornerRadius = new CornerRadius(0); frame.Height = double.NaN;
            var x = own = new Window { Title = win.NameOf(Watching), Content = home }; x.AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "alcove.ico")); x.AppWindow.TitleBar.PreferredTheme = Microsoft.UI.Windowing.TitleBarTheme.Dark; x.AppWindow.Resize(new Windows.Graphics.SizeInt32(1100, 660)); x.Closed += (s, e) => { if (own == x) { e.Handled = true; Pop(false); } }; x.Activate(); Say("Back into Alcove");
        }
        else
        {
            var x = own; own = null; home.Children.Remove(frame); All.Children.Add(frame); frame.Margin = new Thickness(18, 12, 18, 0); frame.CornerRadius = new CornerRadius(8); Fit(); Say("Watch in its own window"); x.DispatcherQueue.TryEnqueue(() => x.Close());
        }
        frame.DispatcherQueue.TryEnqueue(() => { if (Watching != null) { Sheet_(); Size(); } }); Wake();
    }
    void Say(string s) { away.Content = T(s); Tip(pop, T(s)); }
    internal static Border Live() => new() { Child = Text(T("LIVE"), 10.5, true, B(0xFFFFFFFF)), Background = Red, CornerRadius = new CornerRadius(4), Padding = new Thickness(6, 1, 6, 2), VerticalAlignment = VerticalAlignment.Center };
    void Wake() { glass.Opacity = glassTop.Opacity = glassRight.Opacity = 1; rest.Stop(); rest.Start(); }
    void Size() { if (Watching == null) return; double k = panel.CompositionScaleX; Engine.Do("size", ("w", panel.ActualWidth * k), ("h", panel.ActualHeight * k), ("scale", k)); }
    void Sheet_() { var p = alcove_sheet(); if (p == IntPtr.Zero) return; try { panel.As<ISwapChainPanelNative>().SetSwapChain(p); } finally { Marshal.Release(p); } }
    double ratio;
    /// <summary>As high as the picture wants, but the chat keeps its half.</summary>
    void Fit() { if (Wide || own != null) return; double most = Math.Clamp((win.Content as FrameworkElement).ActualHeight * .5, 210, 760), w = All.ActualWidth - 36; frame.Height = ratio > 0 && w > 50 ? Math.Min(most, w / ratio) : most * .9; }

    bool turning;
    /// <summary>This computer cannot keep up: the next lower quality, by itself.</summary>
    void Lighter() { var i = Array.FindIndex(Heights, h => h < Tall); if (i > quality.SelectedIndex) quality.SelectedIndex = i; }
    public async void Look(string who)
    {
        if (who == Watching || turning) return; bool was = Watching != null; if (was) { var old = Watching; Watching = null; tick.Stop(); Engine.Do("look", ("on", false)); Engine.Do("watch", ("who", old), ("height", 0)); try { panel.As<ISwapChainPanelNative>().SetSwapChain(IntPtr.Zero); } catch { } if (who == null) { if (Wide) Full(false); Pop(false); frame.Visibility = Visibility.Collapsed; Draw(); return; } }
        turning = true; try { if (!call.Inside && !await call.JoinNow()) return; } finally { turning = false; } if (win.Of(who)?.Shows != true) { frame.Visibility = Visibility.Collapsed; Draw(); return; } Watching = who; seconds = 0; ratio = 0; tag.Text = T("Starting"); qualityTag.Text = ""; Fit(); frame.Visibility = Visibility.Visible; frame.UpdateLayout(); Size(); Engine.Do("look", ("on", true), ("who", who)); Engine.Do("watch", ("who", who), ("height", Heights[quality.SelectedIndex])); tick.Start(); Wake(); if (!was) Arrive(frame, 14); Draw();
    }
    public void Full(bool on) { if (on == Wide || on && Watching == null) return; Wide = on; if (own != null) own.AppWindow.SetPresenter(on ? Microsoft.UI.Windowing.AppWindowPresenterKind.FullScreen : Microsoft.UI.Windowing.AppWindowPresenterKind.Default); else win.Fold(on); full.Content = Icon(on ? "\uE73F" : "\uE740"); frame.Margin = on || own != null ? new Thickness(0) : new Thickness(18, 12, 18, 0); frame.CornerRadius = new CornerRadius(on || own != null ? 0 : 8); if (on || own != null) frame.Height = double.NaN; else Fit(); Wake(); }

    // ---------------- my own
    static string Kept => Path.Combine(App.Home, "stream");
    public void Choose() { if (Mine) { StopMine(); return; } int[] k; try { k = File.ReadAllText(Kept).Split(' ').Select(int.Parse).ToArray(); } catch { k = new[] { 0, 0, 0 }; } ComboBox Of(int i, params string[] v) => new() { ItemsSource = v, SelectedIndex = Math.Clamp(k.ElementAtOrDefault(i), 0, v.Length - 1), MinWidth = 170 }; k = k.Length > 1 ? k : new[] { 0, 0, 0 }; k[1] = KeptRate[Math.Clamp(k[1], 0, 2)]; var (h, f, s) = (Of(0, T("As it is"), "1440p", "1080p", "720p"), Of(1, "30 fps", "60 fps", "100 fps"), Of(2, T("Everything I hear"), T("No sound"))); win.StreamSheet(h, f, s, () => { File.WriteAllText(Kept, $"{h.SelectedIndex} {Array.IndexOf(KeptRate, f.SelectedIndex)} {s.SelectedIndex}"); Pick(Heights[h.SelectedIndex], Rates[f.SelectedIndex], s.SelectedIndex == 0); }); }
    /// <summary>Another screen or window, in the same stream.</summary>
    void Change() { int[] k; try { k = File.ReadAllText(Kept).Split(' ').Select(int.Parse).ToArray(); } catch { k = new[] { 0, 0, 0 }; } Pick(Heights[Math.Clamp(k.ElementAtOrDefault(0), 0, 3)], Rates[KeptRate[Math.Clamp(k.ElementAtOrDefault(1), 0, 2)]], k.ElementAtOrDefault(2) == 0, true); }
    async void Pick(int h, int fps, bool sound, bool change = false) { try { if (!GraphicsCaptureSession.IsSupported()) { win.Wrong("Your desktop cannot share the screen"); return; } var p = new GraphicsCapturePicker(); WinRT.Interop.InitializeWithWindow.Initialize(p, WinRT.Interop.WindowNative.GetWindowHandle(win)); var i = await p.PickSingleItemAsync(); if (i != null) { var item = ((IWinRTObject)i).NativeObject.ThisPtr; if (!change) Begin(item, h, fps, sound); else if (Mine && alcove_show(item, h, fps, sound ? 1 : 0) != 0) win.Wrong("Your desktop cannot share the screen"); } GC.KeepAlive(i); } catch (Exception e) { win.Wrong(e.Message); } }
    public async void Begin(IntPtr item, int h, int fps, bool sound) { if (alcove_show(item, h, fps, sound ? 1 : 0) != 0) { win.Wrong("Your desktop cannot share the screen"); return; } if (!call.Inside && !await call.JoinNow()) { Engine.Do("hide"); return; } Mine = true; viewers.Clear(); Engine.Do("show", ("height", h), ("fps", fps), ("sound", sound)); Draw(); call.Tone("live"); }
    public (string, bool) PeekSays(string who)
    {
        var m = win.Of(who); var title = m.ShowHeight is > 0 and <= 2160 ? $"{m.Name_} · {m.ShowHeight}p {m.ShowFps} FPS" : m.ShowFps > 0 ? $"{m.Name_} · {m.ShowFps} FPS" : T("{} is streaming", m.Name_); return (title, Watching != who);
    }
    /// <summary>One press: the game's window, only the game's sound, and the quality from last time.</summary>
    public async void Game(Games.Game g)
    {
        if (g == null || Mine) return; int[] k; try { k = File.ReadAllText(Kept).Split(' ').Select(int.Parse).ToArray(); } catch { k = new[] { 0, 0, 0 }; }
        int h = Heights[Math.Clamp(k.ElementAtOrDefault(0), 0, 3)], fps = Rates[KeptRate[Math.Clamp(k.ElementAtOrDefault(1), 0, 2)]]; bool sound = k.ElementAtOrDefault(2) == 0;
        if (alcove_game(g.Window, g.Pid, h, fps, sound ? 1 : 0) != 0) { win.Wrong("Your desktop cannot share the screen"); return; } if (!call.Inside && !await call.JoinNow()) { Engine.Do("hide"); return; } Mine = true; viewers.Clear(); Engine.Do("show", ("height", h), ("fps", fps), ("sound", sound)); Draw(); call.ShowGame(); call.Tone("live");
    }
    /// <summary>The newest picture of my stream, for a friend who rests the mouse on LIVE.</summary>
    public async void Send(string who)
    {
        if (!Mine || last == null) return; try { var b = await Games.Pack(Windows.Graphics.Imaging.BitmapEncoder.JpegEncoderId, last, lastW, lastH); if (b.Length > 0) Engine.Do(b, "peeked", ("who", who)); } catch { } /* then there is simply no picture */
    }
    byte[] last; int lastW, lastH;
    /// <summary>I see what the others see, small, from the first moment.</summary>
    public void Peek(int w, int h, byte[] b)
    {
        if (!Mine || b == null || b.Length < w * h * 4) return; if (sheet == null || sheet.PixelWidth != w || sheet.PixelHeight != h) { sheet = new(w, h); peek.Source = sheet; }
        using (var s = System.Runtime.InteropServices.WindowsRuntime.WindowsRuntimeBufferExtensions.AsStream(sheet.PixelBuffer)) s.Write(b, 0, w * h * 4); sheet.Invalidate(); last = b; lastW = w; lastH = h; if (PeekBox.Visibility != Visibility.Visible) { PeekBox.Visibility = Visibility.Visible; Arrive(PeekBox, 60); }
    }
    public void FilmChange() { if (Mine) alcove_show(IntPtr.Zero, 9999, 60, 0); }
    public void StopMine() { if (!Mine) return; MineBox.Visibility = PeekBox.Visibility = Visibility.Collapsed; peek.Source = null; sheet = null; last = null; Mine = false; viewers.Clear(); Engine.Do("hide"); Engine.Do("show", ("height", null)); Draw(); if (call.Inside) call.Tone("unlive"); }
    public void Draw()
    {
        // the bar offers the first stream; the others can be chosen beside their names
        var o = Offer; var v = o != null && Watching == null ? Visibility.Visible : Visibility.Collapsed; if (bar.Visibility != v) { bar.Visibility = v; if (v == Visibility.Visible) Arrive(bar, -10); } if (o != null) barText.Text = T("{} is streaming", o.Name_); watch.Content = T(call.Inside ? "Watch" : "Join and watch"); MineRow.Visibility = Visibility.Visible; if ((MineBox.Visibility == Visibility.Visible) != Mine) { MineBox.Visibility = Mine ? Visibility.Visible : Visibility.Collapsed; if (Mine) Arrive(MineBox, 48); } mineText.Text = viewers.Count == 0 ? T("No viewers yet") : T("Watching: {}", string.Join(", ", viewers.Select(win.NameOf))); foreach (var m in win.Mates) m.Draw();
        var on = win.Here.Where(m => m.Online).ToList(); call.CastLooks(Mine, Mine || on.Count == 0 || on.Any(m => m.Level is 0 or >= 3));
    }
    public void Away(Mate m) { m.Shows = false; if (Watching == m.Who) Look(null); Draw(); }
    public bool Hear(string what, JsonElement e)
    {
        switch (what)
        {
            case "speaks": { var m = win.Of(e.GetProperty("who").GetString()); if (m != null) m.Level = e.GetProperty("level").GetInt32(); Draw(); return true; }
            case "show": { var m = win.Of(e.GetProperty("who").GetString()); if (m == null) return true; bool was = m.Shows; m.Shows = e.GetProperty("show").ValueKind == JsonValueKind.Object; if (m.Shows) { m.ShowFps = e.GetProperty("show").GetProperty("fps").GetInt32(); m.ShowHeight = e.GetProperty("show").GetProperty("height").GetInt32(); } if (!m.Shows && Watching == m.Who) Look(null); if (call.Inside && m.Shows != was) call.Tone(m.Shows ? "live" : "unlive"); if (m.Shows && !was && !win.active) win.Notify(m.Who, "Is streaming"); Draw(); return true; }
            case "watch": var old = viewers; viewers = e.GetProperty("all").EnumerateArray().Select(x => x.GetString()).ToList(); if (Mine) { if (viewers.Except(old).Any()) call.Tone("seen"); else if (old.Except(viewers).Any()) call.Tone("unseen"); } Draw(); return true;
            case "surface": if (Watching != null) Sheet_(); return true;
            case "showway": Way = e.GetProperty("name").GetString() + " " + e.GetProperty("height").GetInt32() + "p" + e.GetProperty("fps").GetInt32(); return true;
            case "showclosed": StopMine(); return true;
            case "showwrong": if (Mine) { StopMine(); win.Wrong(e.GetProperty("text").GetString()); } return true;
            case "lookwrong": if (Watching != null) { Look(null); win.Wrong(e.GetProperty("text").GetString()); } return true;
        }
        return false;
    }
}
