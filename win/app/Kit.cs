using Microsoft.UI;
using Microsoft.UI.Composition;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Hosting;
using Microsoft.UI.Xaml.Media;
using System;
using System.Numerics;
using Windows.UI;
namespace Alcove;

/// <summary>Small helpers for building the window, and the few movements it has.</summary>
static class Kit
{
    public static Color C(uint v) => Color.FromArgb((byte)(v >> 24), (byte)(v >> 16), (byte)(v >> 8), (byte)v);
    public static SolidColorBrush B(uint v) => new(C(v));
    public static readonly Color Me = C(0xFF8FD4FF), Friend = C(0xFFFFC58A);
    /// <summary>Everybody has a colour of their own, in the order they came.</summary>
    public static Color ColorOf(int i) => C(new[] { 0xFFFFC58Au, 0xFF9EE69Eu, 0xFFF2A8DBu, 0xFFFCE680u, 0xFFBDB5FFu, 0xFF80E6DBu, 0xFFFF9E99u }[i % 7]);
    public static Brush Res(string n) => (Brush)Application.Current.Resources[n];
    public static Style Sty(string n) => (Style)Application.Current.Resources[n];
    public static readonly SolidColorBrush Accent = B(0xFF8094FF), Quiet = B(0xFF9DA3B8), Green = B(0xFF4ADE80), Red = B(0xFFE5484D), Amber = B(0xFFF0B64A);
    public static StackPanel Row(double gap, params UIElement[] c) { var p = new StackPanel { Orientation = Orientation.Horizontal, Spacing = gap }; foreach (var x in c) p.Children.Add(x); return p; }
    public static StackPanel Col(double gap, params UIElement[] c) { var p = new StackPanel { Spacing = gap }; foreach (var x in c) p.Children.Add(x); return p; }
    public static TextBlock Text(string s, double size = 14, bool strong = false, Brush b = null) { var t = new TextBlock { Text = s, FontSize = size, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis }; if (strong) t.FontWeight = FontWeights.SemiBold; if (b != null) t.Foreground = b; return t; }
    public static FontIcon Icon(string g, double size = 16, Brush b = null) { var i = new FontIcon { Glyph = g, FontSize = size }; if (b != null) i.Foreground = b; return i; }
    /// <summary>Crossed headphones: all sound is off.</summary>
    public static Grid NoSound() { var g = new Grid { Width = 16, Height = 16, VerticalAlignment = VerticalAlignment.Center, Visibility = Visibility.Collapsed }; g.Children.Add(Icon("\uE7F6", 14, Red)); g.Children.Add(new Microsoft.UI.Xaml.Shapes.Line { X1 = 2, Y1 = 2, X2 = 14, Y2 = 14, Stroke = Red, StrokeThickness = 1.6 }); Tip(g, W.T("All sound is off")); return g; }
    public static Button Press(string glyph, string tip, Action f, double w = 40, double h = 34) { var b = new Button { Content = Icon(glyph), Width = w, Height = h, Padding = new Thickness(0) }; Tip(b, tip); b.Click += (s, e) => f(); return b; }
    public static Button Bare(string glyph, string tip, Action f, double w = 36, double h = 34) { var b = Press(glyph, tip, f, w, h); b.Style = Sty("SubtleButtonStyle"); b.Padding = new Thickness(0); return b; }
    public static Button Word(string s, Action f, bool main = false) { var b = new Button { Content = s, HorizontalAlignment = HorizontalAlignment.Stretch, MinHeight = 36 }; if (main) b.Style = Sty("AccentButtonStyle"); b.Click += (o, e) => f(); return b; }
    public static void Tip(DependencyObject o, string s) { ToolTipService.SetToolTip(o, s); if (o is Control) Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(o, s); }      // the name is what a screen reader says
    public static T At<T>(this T e, int col = 0, int row = 0) where T : FrameworkElement { Grid.SetColumn(e, col); Grid.SetRow(e, row); return e; }
    public static T Pad<T>(this T e, double l, double t = 0, double r = 0, double b = 0) where T : FrameworkElement { e.Margin = new Thickness(l, t, r, b); return e; }
    public static Grid Cols(params GridLength[] w) { var g = new Grid(); foreach (var x in w) g.ColumnDefinitions.Add(new ColumnDefinition { Width = x }); return g; }
    public static Grid Rows(params GridLength[] h) { var g = new Grid(); foreach (var x in h) g.RowDefinitions.Add(new RowDefinition { Height = x }); return g; }
    public static GridLength Star = new(1, GridUnitType.Star), Auto = GridLength.Auto; public static GridLength Px(double v) => new(v);

    /// <summary>It comes in with a small bounce, as everything in Alcove does.</summary>
    public static void Arrive(UIElement e, float y = 16, float scale = 0.97f)
    {
        ElementCompositionPreview.SetIsTranslationEnabled(e, true); var v = ElementCompositionPreview.GetElementVisual(e); var c = v.Compositor;
        var m = c.CreateSpringVector3Animation(); m.InitialValue = new Vector3(0, y, 0); m.FinalValue = Vector3.Zero; m.DampingRatio = 0.72f; m.Period = TimeSpan.FromMilliseconds(46); v.StartAnimation("Translation", m);
        var o = c.CreateScalarKeyFrameAnimation(); o.InsertKeyFrame(0, 0); o.InsertKeyFrame(1, 1); o.Duration = TimeSpan.FromMilliseconds(170); v.StartAnimation("Opacity", o);
        if (scale != 1) { var s = c.CreateSpringVector3Animation(); s.InitialValue = new Vector3(scale, scale, 1); s.FinalValue = Vector3.One; s.DampingRatio = 0.7f; s.Period = TimeSpan.FromMilliseconds(46); if (e is FrameworkElement f) v.CenterPoint = new Vector3((float)f.ActualWidth / 2, (float)f.ActualHeight / 2, 0); v.StartAnimation("Scale", s); }
    }
    /// <summary>Things that make room for each other glide instead of jumping.</summary>
    public static void Glide(UIElement e)
    {
        var v = ElementCompositionPreview.GetElementVisual(e); var c = v.Compositor; var a = c.CreateVector3KeyFrameAnimation(); a.InsertExpressionKeyFrame(1, "this.FinalValue", c.CreateCubicBezierEasingFunction(new Vector2(.2f, .9f), new Vector2(.3f, 1))); a.Duration = TimeSpan.FromMilliseconds(260); a.Target = "Offset"; var i = c.CreateImplicitAnimationCollection(); i["Offset"] = a; v.ImplicitAnimations = i;
    }
    /// <summary>Alcove is always dark, but Windows draws the three buttons in the corner after its own light or dark: black on dark, that nobody sees.</summary>
    public static void Light(Microsoft.UI.Windowing.AppWindowTitleBar t) { t.ButtonForegroundColor = t.ButtonHoverForegroundColor = t.ButtonPressedForegroundColor = Colors.White; t.ButtonInactiveForegroundColor = C(0xFF8A90A6); t.ButtonBackgroundColor = t.ButtonInactiveBackgroundColor = Colors.Transparent; t.ButtonHoverBackgroundColor = C(0x20FFFFFF); t.ButtonPressedBackgroundColor = C(0x14FFFFFF); }
    /// <summary>Alcove's own colour instead of Windows', on every button and switch.</summary>
    public static void Tint(Color c) { Accent.Color = c; var r = Application.Current.Resources; foreach (var k in new[] { "SystemAccentColor", "SystemAccentColorLight1", "SystemAccentColorLight2", "SystemAccentColorLight3", "SystemAccentColorDark1", "SystemAccentColorDark2", "SystemAccentColorDark3" }) r[k] = c; foreach (var k in new[] { "AccentFillColorDefaultBrush", "AccentFillColorSecondaryBrush", "AccentFillColorTertiaryBrush", "AccentTextFillColorPrimaryBrush" }) if (r.TryGetValue(k, out var b) && b is SolidColorBrush s) s.Color = c; }
    public static string Size(long n) => n >= 1 << 20 ? $"{n / 1048576.0:0.0} MB" : n >= 1024 ? $"{n / 1024.0:0} kB" : $"{n} B";
}

/// <summary>A round face with a letter, and a ring that follows the voice.</summary>
class Face : Grid
{
    readonly TextBlock letter; readonly Microsoft.UI.Xaml.Shapes.Ellipse ring, photo; double level; string who;
    /// <summary>The pictures people chose for themselves; mine is under "me". Only faces that can be seen are told when one changes.</summary>
    static readonly System.Collections.Generic.Dictionary<string, ImageSource> looks = new(); static readonly System.Collections.Generic.HashSet<Face> seen = new();
    public static bool Has(string who) => looks.ContainsKey(who);
    public static async void Look(string who, byte[] b) { var p = await Mate.Picture(b, 176); if (p == null) looks.Remove(who); else looks[who] = p; foreach (var f in new System.Collections.Generic.List<Face>(seen)) if (f.who == who) f.Wear(); }
    void Wear() { bool has = who != null && looks.TryGetValue(who, out _); photo.Fill = has ? new ImageBrush { ImageSource = looks[who], Stretch = Stretch.UniformToFill } : null; photo.Visibility = has ? Visibility.Visible : Visibility.Collapsed; }
    /// <summary>Whose face it is.</summary>
    public string Who { set { who = value; Wear(); } }
    public Face(double size, Color c)
    {
        Width = Height = size; VerticalAlignment = VerticalAlignment.Center; ring = new() { Width = size + 7, Height = size + 7, Margin = new Thickness(-3.5), Stroke = Kit.Green, StrokeThickness = 2, Opacity = 0 }; Children.Add(ring);
        Children.Add(new Microsoft.UI.Xaml.Shapes.Ellipse { Fill = new SolidColorBrush(c) }); letter = new TextBlock { FontSize = size * .42, FontWeight = FontWeights.Bold, Foreground = Kit.B(0xFF1B1D28), HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center }; Children.Add(letter); photo = new() { Visibility = Visibility.Collapsed, FlowDirection = FlowDirection.LeftToRight }; Children.Add(photo); Loaded += (s, e) => { seen.Add(this); Wear(); }; Unloaded += (s, e) => seen.Remove(this);
    }
    public string Name_ { set { letter.Text = string.IsNullOrEmpty(value) ? "?" : System.Globalization.StringInfo.GetNextTextElement(value).ToUpper(); } }
    public void Voice(double v) { v = Math.Clamp(v * 1.6, 0, 1); level = v > level ? v : level * .7 + v * .3; if (level < .04) level = 0; ring.Opacity = level; }
}
