using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using System;
using System.Text.Json;
using Windows.UI;
using static Alcove.Kit;
using static Alcove.W;
namespace Alcove;

/// <summary>Somebody else in the room, and everywhere they are seen: among the voices and among the people.</summary>
class Mate
{
    public readonly string Who; public string Name = "", Number = "", Step = "Looking", Playing; public bool Compared, Gone, Online, Inside, Muted, Shows; public int Level, Ping, ShowFps; public readonly Color Color;
    public readonly Grid Talker; public readonly Button Row_; readonly Face face, rowFace; readonly TextBlock name = Text(""), rowName = Text(""), rowState = Text("", 12.5, false, Quiet); readonly FontIcon mute = Icon("\uF781", 14, Red); readonly Button live;
    public Mate(string who, int nr, Action<string> ask, Action<string> watch)
    {
        Who = who; Color = ColorOf(nr); face = new Face(26, Color); rowFace = new Face(34, Color);
        var vol = new Slider { Minimum = 0, Maximum = 200, Value = 100, Width = 170 }; var quiet = new CheckBox { Content = T("Mute") }; var vb = Bare("\uE767", T("Volume"), () => { }, 30, 28); ((FontIcon)vb.Content).FontSize = 13; void Set() { bool off = quiet.IsChecked == true; Engine.Do("volume", ("who", who), ("v", off ? 0.0 : vol.Value / 100)); ((FontIcon)vb.Content).Glyph = off ? "\uE74F" : "\uE767"; } vol.ValueChanged += (s, e) => { if (quiet.IsChecked == true) quiet.IsChecked = false; else Set(); }; quiet.Checked += (s, e) => Set(); quiet.Unchecked += (s, e) => Set(); vb.Flyout = new Flyout { Content = Col(6, quiet, vol) }; Quiet_ = on => quiet.IsChecked = on;
        live = new Button { Content = Text(T("LIVE"), 10.5, true, B(0xFFFFFFFF)), Background = Red, CornerRadius = new CornerRadius(4), Padding = new Thickness(6, 1, 6, 2), MinHeight = 0, MinWidth = 0, VerticalAlignment = VerticalAlignment.Center }; Tip(live, T("Watch this stream")); live.Click += (s, e) => watch(who);
        Talker = Cols(Auto, Star, Auto); Talker.Background = B(0x00000000); Talker.RightTapped += (s, e) => vb.Flyout.ShowAt(vb); Talker.Padding = new Thickness(20, 6, 8, 6); Talker.Children.Add(face); Talker.Children.Add(name.At(1).Pad(13)); Talker.Children.Add(Row(6, live, mute, vb).At(2)); Talker.Visibility = Visibility.Collapsed;
        Row_ = new Button { Style = Sty("SubtleButtonStyle"), Content = Row(12, rowFace, Col(0, rowName, rowState)), HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Left, Padding = new Thickness(6), Margin = new Thickness(-6, 0, 0, 0), OpacityTransition = new ScalarTransition() }; Tip(Row_, T("Who is here, and the number to compare")); Row_.Click += (s, e) => ask(who);
    }
    public readonly Action<bool> Quiet_;
    public void Read(JsonElement p) { Name = p.GetProperty("name").GetString(); Number = p.GetProperty("number").GetString(); Compared = p.GetProperty("compared").GetBoolean(); Gone = p.GetProperty("gone").GetBoolean(); }
    public string Name_ => string.IsNullOrEmpty(Name) ? T("Friend") : Name;
    public void Voice(double v) => face.Voice(Inside ? v : 0);
    public void Draw() { var on = Inside && !Gone ? Visibility.Visible : Visibility.Collapsed; if (Talker.Visibility != on) { Talker.Visibility = on; if (Inside) Arrive(Talker, 10); else face.Voice(0); } name.Text = rowName.Text = Name_; face.Name_ = rowFace.Name_ = Name_; mute.Visibility = Muted ? Visibility.Visible : Visibility.Collapsed; live.Visibility = Shows ? Visibility.Visible : Visibility.Collapsed; rowState.Text = T(Gone ? "Removed" : Online ? "Here" : "Not here"); Row_.Opacity = Online && !Gone ? 1 : .55; }
}
static class More { public static string ReplaceFirst(this string s, string a, string b) { int i = s.IndexOf(a, StringComparison.Ordinal); return i < 0 ? s : s[..i] + b + s[(i + a.Length)..]; } }
