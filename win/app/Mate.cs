using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using System;
using System.Text.Json;
using Windows.UI;
using static Alcove.Kit;
using static Alcove.W;
namespace Alcove;

/// <summary>Somebody else in the room, and everywhere they are seen: among the voices and among the people.</summary>
class Mate
{
    public readonly string Who; public Image PlayIcon = new() { Width = 14, Height = 14 }; readonly TextBlock playName = Text("", 12, false, Quiet); StackPanel playRow; public Action<string> AskPeek; public Func<string, (string Title, bool CanWatch)> PeekSays; Flyout peekFly; TextBlock peekTitle; Image peekImage; Button peekWatch; bool overLive; public string Name = "", Number = "", Step = "Looking", Playing; public bool Compared, Gone, Online, Inside, Muted, Shows; public int Level, Ping, ShowFps, ShowHeight; public readonly Color Color;
    public readonly Grid Talker; public readonly Button Row_; readonly Face face, rowFace; readonly TextBlock name = Text(""), rowName = Text(""), rowState = Text("", 12.5, false, Quiet); readonly FontIcon mute = Icon("\uF781", 14, Red); readonly Button live; readonly Grid noSound = NoSound(); public bool Deaf;
    /// <summary>Private messages with them: their row in the list, whether I opened it, and whether their Alcove knows such.</summary>
    public readonly ListViewItem Dm; public readonly Microsoft.UI.Xaml.Shapes.Ellipse DmDot = new() { Width = 8, Height = 8, Fill = Accent, Opacity = 0, OpacityTransition = new ScalarTransition(), VerticalAlignment = VerticalAlignment.Center }; public readonly TextBlock DmName = Text(""); public readonly Face DmFace; public bool Opened; public Action<string> Write; readonly Button write;
    public bool CanPrivate { get => write.IsEnabled; set => write.IsEnabled = value; }
    public Mate(string who, int nr, Action<string> ask, Action<string> watch)
    {
        Who = who; Color = ColorOf(nr); face = new Face(26, Color) { Who = who }; rowFace = new Face(34, Color) { Who = who };
        var vol = new Slider { Minimum = 0, Maximum = 200, Value = 100, Width = 170 }; var quiet = new CheckBox { Content = T("Mute for me") }; var vb = Bare("\uE767", T("Volume"), () => { }, 30, 28); ((FontIcon)vb.Content).FontSize = 13; void Set() { bool off = quiet.IsChecked == true; Engine.Do("volume", ("who", who), ("v", off ? 0.0 : vol.Value / 100)); ((FontIcon)vb.Content).Glyph = off ? "\uE74F" : "\uE767"; } vol.ValueChanged += (s, e) => { if (quiet.IsChecked == true) quiet.IsChecked = false; else Set(); }; quiet.Checked += (s, e) => Set(); quiet.Unchecked += (s, e) => Set(); write = new Button { Content = Row(10, Icon("\uE715", 14), Text(T("Send a private message"))), Style = Sty("SubtleButtonStyle"), HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Left, IsEnabled = false }; vb.Flyout = new Flyout { Content = Col(6, write, new Border { Height = 1, Background = B(0x18FFFFFF) }, quiet, vol) }; write.Click += (s, e) => { vb.Flyout.Hide(); Write?.Invoke(who); };
        DmFace = new Face(22, Color) { Who = who }; var dg = Cols(Px(32), Star, Auto); DmFace.HorizontalAlignment = HorizontalAlignment.Left; dg.Children.Add(DmFace); DmName.TextTrimming = TextTrimming.CharacterEllipsis; dg.Children.Add(DmName.At(1)); dg.Children.Add(DmDot.At(2)); Dm = new ListViewItem { Content = dg, HorizontalContentAlignment = HorizontalAlignment.Stretch, MinHeight = 38, Margin = new Thickness(0, 0, 0, 2), Visibility = Visibility.Collapsed }; Quiet_ = on => quiet.IsChecked = on; FilmVolume = () => vb.Flyout.ShowAt(vb);
        live = new Button { Content = Text(T("LIVE"), 10.5, true, B(0xFFFFFFFF)), Background = Red, CornerRadius = new CornerRadius(4), Padding = new Thickness(6, 1, 6, 2), MinHeight = 0, MinWidth = 0, VerticalAlignment = VerticalAlignment.Center }; live.Click += (s, e) => watch(who);
        Talker = Cols(Auto, Star, Auto); Talker.Background = B(0x00000000); Talker.RightTapped += (s, e) => vb.Flyout.ShowAt(vb); Talker.Padding = new Thickness(20, 6, 8, 6); Talker.Children.Add(face); playRow = Row(5, PlayIcon, playName); playRow.Visibility = Visibility.Collapsed; var names = Col(0, name, playRow); names.VerticalAlignment = VerticalAlignment.Center; playName.TextTrimming = TextTrimming.CharacterEllipsis; Talker.Children.Add(names.At(1).Pad(13));
        // the little window at LIVE: what is streamed, a small picture of it, and Watch
        peekTitle = Text("", 14, true); peekTitle.MaxWidth = 280; peekImage = new Image { Width = 280, Height = 158, Stretch = Stretch.Uniform, FlowDirection = FlowDirection.LeftToRight, Visibility = Visibility.Collapsed }; peekWatch = Word(T("Watch"), () => { peekFly.Hide(); watch(who); }, true); peekFly = new Flyout { Content = Col(8, peekTitle, peekImage, peekWatch) };
        live.PointerEntered += async (s, e) => { overLive = true; await System.Threading.Tasks.Task.Delay(250); if (overLive) Card(); }; live.PointerExited += (s, e) => overLive = false;
        Talker.DoubleTapped += (s, e) => { if (Shows) watch(who); }; Talker.Children.Add(Row(6, live, mute, noSound, vb).At(2)); Talker.Visibility = Visibility.Collapsed;
        Row_ = new Button { Style = Sty("SubtleButtonStyle"), Content = Row(12, rowFace, Col(0, rowName, rowState)), HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Left, Padding = new Thickness(6), Margin = new Thickness(-6, 0, 0, 0), OpacityTransition = new ScalarTransition() }; Tip(Row_, T("Who is here, and the number to compare")); Row_.Click += (s, e) => ask(who);
    }
    public readonly Action<bool> Quiet_; public Action FilmVolume;
    public void Card()
    {
        if (!Shows || PeekSays == null) return; var (title, can) = PeekSays(Who); peekTitle.Text = title; peekWatch.Visibility = can ? Visibility.Visible : Visibility.Collapsed;
        if (!peekFly.IsOpen) { peekImage.Visibility = Visibility.Collapsed; peekImage.Source = null; peekFly.ShowAt(live, new FlyoutShowOptions { ShowMode = FlyoutShowMode.TransientWithDismissOnPointerMoveAway, Placement = FlyoutPlacementMode.Right }); }
        if (Level >= 6) AskPeek?.Invoke(Who);
    }
    public async void Peeked(byte[] b) { if (!peekFly.IsOpen || await Picture(b, 280) is not BitmapImage p) return; peekImage.Source = p; peekImage.Visibility = Visibility.Visible; }
    public async void Plays(string game, byte[] icon)
    {
        playRow.Visibility = game == null ? Visibility.Collapsed : Visibility.Visible; if (game == null) return; playName.Text = game; Tip(playRow, T("Playing {}", game)); PlayIcon.Source = await Picture(icon, 28);
    }
    internal static async System.Threading.Tasks.Task<BitmapImage> Picture(byte[] b, int wide)
    {
        if (b == null || b.Length == 0 || b.Length > 48 << 10) return null;
        try { using var s = new Windows.Storage.Streams.InMemoryRandomAccessStream(); using (var w = new Windows.Storage.Streams.DataWriter(s)) { w.WriteBytes(b); await w.StoreAsync(); w.DetachStream(); } s.Seek(0); var p = new BitmapImage { DecodePixelWidth = wide }; await p.SetSourceAsync(s); return p; } catch { return null; }
    }
    public string PlaysNow => playRow.Visibility == Visibility.Visible ? $"{playName.Text} {PlayIcon.Source != null}" : "nothing"; public string CardNow => $"{peekFly.IsOpen} {(peekImage.Source as BitmapImage)?.PixelWidth ?? 0}";
    public void Read(JsonElement p) { Name = p.GetProperty("name").GetString(); Number = p.GetProperty("number").GetString(); Compared = p.GetProperty("compared").GetBoolean(); Gone = p.GetProperty("gone").GetBoolean(); }
    public string Name_ => string.IsNullOrEmpty(Name) ? T("Friend") : Name;
    public void Voice(double v) => face.Voice(Inside ? v : 0);
    public void Draw() { var on = Inside && !Gone ? Visibility.Visible : Visibility.Collapsed; if (Talker.Visibility != on) { Talker.Visibility = on; if (Inside) Arrive(Talker, 10); else face.Voice(0); } name.Text = rowName.Text = Name_; face.Name_ = rowFace.Name_ = Name_; mute.Visibility = Muted ? Visibility.Visible : Visibility.Collapsed; noSound.Visibility = Deaf ? Visibility.Visible : Visibility.Collapsed; live.Visibility = Shows ? Visibility.Visible : Visibility.Collapsed; if (!Shows) peekFly.Hide(); rowState.Text = T(Gone ? "Removed" : Online ? "Here" : "Not here"); Row_.Opacity = Online && !Gone ? 1 : .55; }
}
static class More { public static string ReplaceFirst(this string s, string a, string b) { int i = s.IndexOf(a, StringComparison.Ordinal); return i < 0 ? s : s[..i] + b + s[(i + a.Length)..]; } }
