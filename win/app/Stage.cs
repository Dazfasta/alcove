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
    [ComImport, Guid("63AAD0B8-7C24-40FF-85A8-640D944CC325"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ISwapChainPanelNative { [PreserveSig] int SetSwapChain(IntPtr chain); }
    static readonly int[] Heights = { 9999, 1440, 1080, 720 }; static readonly int[] Rates = { 60, 30 };
    readonly Main win; readonly Call call; public readonly Grid All = new(); readonly Border bar, frame; readonly SwapChainPanel panel = new(); readonly TextBlock barText = Text(""), tag = Text("", 12.5, true); readonly Button watch, full; readonly Border glassTop, glass; readonly Slider volume; readonly ComboBox quality; readonly DispatcherTimer tick = new() { Interval = TimeSpan.FromSeconds(1) }, rest = new() { Interval = TimeSpan.FromSeconds(2.6) };
    public readonly StackPanel MineRow; readonly TextBlock mineText = Text("", 13);
    public bool Watching { get; private set; } public bool Mine { get; private set; } public bool Theirs { get; private set; } public bool Can { get; private set; } public bool Wide { get; private set; } bool watched; int seconds; public string Way = ""; public int Fps, Tall;

    public Stage(Main w, Call c)
    {
        win = w; call = c; watch = Word(T("Watch"), () => Look(true), true); watch.MinHeight = 32; watch.Padding = new Thickness(18, 0, 18, 0); var live = Live(); var bg = Cols(Auto, Star, Auto); bg.Children.Add(live); bg.Children.Add(barText.At(1).Pad(12)); bg.Children.Add(watch.At(2)); bar = new Border { Child = bg, Margin = new Thickness(18, 12, 18, 0), Padding = new Thickness(14, 8, 8, 8), CornerRadius = new CornerRadius(8), Background = B(0x14FFFFFF), BorderBrush = B(0x18FFFFFF), BorderThickness = new Thickness(1), Visibility = Visibility.Collapsed };
        SolidColorBrush Smoke() => B(0xCC1B1F30); glassTop = new Border { Child = Row(8, Live(), tag), HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(12), Padding = new Thickness(8, 6, 13, 6), CornerRadius = new CornerRadius(7), Background = Smoke(), OpacityTransition = new ScalarTransition() };
        volume = new Slider { Minimum = 0, Maximum = 150, Value = 100, Width = 110, VerticalAlignment = VerticalAlignment.Center }; volume.ValueChanged += (s, e) => Engine.Do("volume", ("which", "show"), ("v", e.NewValue / 100)); Tip(volume, T("Volume of the stream")); quality = new ComboBox { ItemsSource = new[] { T("Best"), "1440p", "1080p", "720p" }, SelectedIndex = 0, MinWidth = 92 }; Tip(quality, T("Quality. Choose a lower one if it stutters")); quality.SelectionChanged += (s, e) => { if (Watching) Engine.Do("watch", ("height", Heights[quality.SelectedIndex])); };
        full = Bare("\uE740", T("Full screen"), () => Full(!Wide)); var shut = Press("\uE711", T("Stop watching"), () => Look(false), 36, 34); shut.Background = Red; glass = new Border { Child = Row(10, Icon("\uE767", 15), volume, quality, full, shut), HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Bottom, Margin = new Thickness(12), Padding = new Thickness(14, 6, 6, 6), CornerRadius = new CornerRadius(8), Background = Smoke(), BorderBrush = B(0x22FFFFFF), BorderThickness = new Thickness(1), OpacityTransition = new ScalarTransition() };
        frame = new Border { Child = new Grid { Children = { panel, glassTop, glass } }, Margin = new Thickness(18, 12, 18, 0), CornerRadius = new CornerRadius(8), Background = B(0xFF000000), Visibility = Visibility.Collapsed, Height = 380 }; panel.SizeChanged += (s, e) => Size(); All.SizeChanged += (s, e) => { if (e.PreviousSize.Width != e.NewSize.Width) Fit(); }; panel.CompositionScaleChanged += (s, e) => Size(); frame.PointerMoved += (s, e) => Wake(); frame.DoubleTapped += (s, e) => { if (e.OriginalSource is SwapChainPanel or Border) Full(!Wide); }; All.Children.Add(bar); All.Children.Add(frame);
        rest.Tick += (s, e) => { rest.Stop(); if (!quality.IsDropDownOpen) glass.Opacity = glassTop.Opacity = 0; }; tick.Tick += (s, e) => { var a = JsonDocument.Parse(Engine.Ask("shown")).RootElement; Fps = a[0].GetInt32(); Tall = a[1].GetInt32(); var shape = Tall > 0 ? a[2].GetInt32() / (double)Tall : 0; if (Math.Abs(shape - ratio) > .005) { ratio = shape; Fit(); } seconds++; tag.Text = Tall > 0 ? $"{win.Friend_} · {Tall}p · {Fps} fps" : T(seconds > 12 ? "Nothing has arrived yet" : "Starting"); };
        MineRow = Row(8, Live(), mineText); var stop = Bare("\uE71A", T("Stop streaming"), StopMine, 30, 28); MineRow.Children.Add(stop); MineRow.Visibility = Visibility.Collapsed;
    }
    static Border Live() => new() { Child = Text(T("LIVE"), 10.5, true, B(0xFFFFFFFF)), Background = Red, CornerRadius = new CornerRadius(4), Padding = new Thickness(6, 1, 6, 2), VerticalAlignment = VerticalAlignment.Center };
    void Wake() { glass.Opacity = glassTop.Opacity = 1; rest.Stop(); rest.Start(); }
    void Size() { if (!Watching) return; double k = panel.CompositionScaleX; Engine.Do("size", ("w", panel.ActualWidth * k), ("h", panel.ActualHeight * k), ("scale", k)); }
    void Sheet_() { var p = alcove_sheet(); if (p == IntPtr.Zero) return; try { panel.As<ISwapChainPanelNative>().SetSwapChain(p); } finally { Marshal.Release(p); } }
    double ratio;
    /// <summary>As high as the picture wants, but the chat keeps its half.</summary>
    void Fit() { if (Wide) return; double most = Math.Clamp((win.Content as FrameworkElement).ActualHeight * .5, 210, 760), w = All.ActualWidth - 36; frame.Height = ratio > 0 && w > 50 ? Math.Min(most, w / ratio) : most * .9; }

    public async void Look(bool on)
    {
        if (on == Watching) return; if (!on) { Watching = false; if (Wide) Full(false); tick.Stop(); Engine.Do("look", ("on", false)); Engine.Do("watch", ("height", null)); frame.Visibility = Visibility.Collapsed; try { panel.As<ISwapChainPanelNative>().SetSwapChain(IntPtr.Zero); } catch { } Draw(); return; }
        if (!call.Inside && !await call.JoinNow()) return; if (!Theirs) return; Watching = true; seconds = 0; ratio = 0; tag.Text = T("Starting"); Fit(); frame.Visibility = Visibility.Visible; frame.UpdateLayout(); Size(); Engine.Do("look", ("on", true)); Engine.Do("watch", ("height", Heights[quality.SelectedIndex])); tick.Start(); Wake(); Arrive(frame, 14); Draw();
    }
    public void Full(bool on) { if (on == Wide || on && !Watching) return; Wide = on; win.Fold(on); full.Content = Icon(on ? "\uE73F" : "\uE740"); frame.Margin = on ? new Thickness(0) : new Thickness(18, 12, 18, 0); frame.CornerRadius = new CornerRadius(on ? 0 : 8); if (on) frame.Height = double.NaN; else Fit(); Wake(); }

    // ---------------- my own
    static string Kept => Path.Combine(App.Home, "stream");
    public void Choose() { if (Mine) { StopMine(); return; } int[] k; try { k = File.ReadAllText(Kept).Split(' ').Select(int.Parse).ToArray(); } catch { k = new[] { 0, 0, 0 }; } ComboBox Of(int i, params string[] v) => new() { ItemsSource = v, SelectedIndex = Math.Clamp(k.ElementAtOrDefault(i), 0, v.Length - 1), MinWidth = 170 }; var (h, f, s) = (Of(0, T("As it is"), "1440p", "1080p", "720p"), Of(1, "60 fps", "30 fps"), Of(2, T("Everything I hear"), T("No sound"))); win.StreamSheet(h, f, s, () => { File.WriteAllText(Kept, $"{h.SelectedIndex} {f.SelectedIndex} {s.SelectedIndex}"); Pick(Heights[h.SelectedIndex], Rates[f.SelectedIndex], s.SelectedIndex == 0); }); }
    async void Pick(int h, int fps, bool sound) { try { if (!GraphicsCaptureSession.IsSupported()) { win.Wrong("Your desktop cannot share the screen"); return; } var p = new GraphicsCapturePicker(); WinRT.Interop.InitializeWithWindow.Initialize(p, WinRT.Interop.WindowNative.GetWindowHandle(win)); var i = await p.PickSingleItemAsync(); if (i != null) Begin(((IWinRTObject)i).NativeObject.ThisPtr, h, fps, sound); GC.KeepAlive(i); } catch (Exception e) { win.Wrong(e.Message); } }
    public async void Begin(IntPtr item, int h, int fps, bool sound) { if (alcove_show(item, h, fps, sound ? 1 : 0) != 0) { win.Wrong("Your desktop cannot share the screen"); return; } if (!call.Inside && !await call.JoinNow()) { Engine.Do("hide"); return; } Mine = true; watched = false; Engine.Do("show", ("height", h), ("fps", fps), ("sound", sound)); Draw(); }
    public void StopMine() { if (!Mine) return; Mine = watched = false; Engine.Do("hide"); Engine.Do("show", ("height", null)); Draw(); }
    public void Draw()
    {
        var v = Theirs && !Watching ? Visibility.Visible : Visibility.Collapsed; if (bar.Visibility != v) { bar.Visibility = v; if (v == Visibility.Visible) Arrive(bar, -10); } barText.Text = T("{} is streaming", win.Friend_); watch.Content = T(call.Inside ? "Watch" : "Join and watch"); MineRow.Visibility = Mine ? Visibility.Visible : Visibility.Collapsed; mineText.Text = T(watched ? "{} is watching" : "Waiting for {}", win.Friend_); call.CastLooks(Mine, Mine || !win.Online || Can);
    }
    public void Away() { Can = false; if (Watching) Look(false); Theirs = false; watched = false; Draw(); }
    public bool Hear(string what, JsonElement e)
    {
        switch (what)
        {
            case "canstream": Can = e.GetProperty("on").GetBoolean(); Draw(); return true;
            case "show": { bool was = Theirs; Theirs = e.GetProperty("show").ValueKind == JsonValueKind.Object; if (!Theirs && Watching) Look(false); if (Theirs && !was && !win.active) win.Notify("Is streaming"); Draw(); return true; }
            case "watch": watched = e.GetProperty("height").ValueKind == JsonValueKind.Number; Draw(); return true;
            case "surface": if (Watching) Sheet_(); return true;
            case "showway": Way = e.GetProperty("name").GetString() + " " + e.GetProperty("height").GetInt32() + "p" + e.GetProperty("fps").GetInt32(); return true;
            case "showclosed": StopMine(); return true;
            case "showwrong": if (Mine) { StopMine(); win.Wrong(e.GetProperty("text").GetString()); } return true;
            case "lookwrong": if (Watching) { Look(false); win.Wrong(e.GetProperty("text").GetString()); } return true;
        }
        return false;
    }
}
