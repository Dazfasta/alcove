using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices.WindowsRuntime;
using System.Threading.Tasks;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage;
using Windows.System;
using static Alcove.Kit;
using static Alcove.W;
namespace Alcove;

/// <summary>What search found.</summary>
class Hit { public string Id, Who, What; public int Room; public override string ToString() => Who + "\n" + What; }

/// <summary>The conversation: messages, answers, reactions, the box you write in.</summary>
class Chat
{
    class Shown { public Msg M; public Border Card; public TextBlock Body; public StackPanel Likes; public bool Head; public TextBlock When; }
    static readonly string[] Rooms = { "general", "games", "pictures" };
    /// <summary>So many messages are put in the window at a time, a few screens full. More come by themselves when you scroll to where they begin.</summary>
    const int Many = 100;
    readonly Main win; public readonly Grid All = Rows(Star, Auto, Auto, Auto); readonly StackPanel list = new() { VerticalAlignment = VerticalAlignment.Bottom, Padding = new Thickness(0, 0, 0, 8) }; readonly ScrollViewer scroll; readonly TextBox text; readonly TextBlock writes = Text("", 12.5, false, Quiet), barText = Text("", 13, false, Quiet); readonly StackPanel writing; readonly Border bar; readonly Button jump, send;
    List<Msg> talk = new(); readonly List<Shown> shown = new(); readonly Dictionary<string, (BitmapImage S, double W, double H)> pics = new(); readonly List<(string H, Action<byte[]> F)> wants = new(); int at, typing, rush, put = -1; DateTime rushed; bool cut, whole = true; /* not all of the channel is in the window: `cut` when the newest are missing, `whole` when it goes back to the very first */ long delivered; string day = ""; string last; bool stick = true; string answering, editing; DateTime? typed; string known = null; readonly List<(string Who, DateTime At)> writers = new(); readonly StackPanel tools; Shown pointed;

    public Chat(Main w)
    {
        win = w; scroll = new ScrollViewer { Content = list, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, HorizontalScrollMode = ScrollMode.Disabled }; list.SetBinding(FrameworkElement.MinHeightProperty, new Microsoft.UI.Xaml.Data.Binding { Source = scroll, Path = new PropertyPath("ViewportHeight") });
        list.ChildrenTransitions = null; All.Children.Add(scroll);
        jump = new Button { Content = Row(7, Text(T("To the latest"), 13, true), Icon("\uE70D", 11)), Style = Sty("AccentButtonStyle"), CornerRadius = new CornerRadius(16), HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Bottom, Margin = new Thickness(0, 0, 0, 10), Opacity = 0, IsHitTestVisible = false, OpacityTransition = new ScalarTransition() }; jump.Click += (s, e) => { if (cut) { Fill(); Arrive(scroll, 14, 1); } else { stick = true; Down(); } }; All.Children.Add(jump);
        scroll.ViewChanged += (s, e) => { double far = scroll.ScrollableHeight - scroll.VerticalOffset; bool away = cut || far > 260; jump.Opacity = away ? 1 : 0; jump.IsHitTestVisible = away; if (!e.IsIntermediate) { stick = !cut && far < 120; Edge(); } }; list.SizeChanged += (s, e) => { if (stick) Down(e.PreviousSize.Height == 0); }; scroll.SizeChanged += (s, e) => { if (stick) Down(true); };
        ring = new ProgressRing { Width = 13, Height = 13, IsActive = false }; writing = Row(8, ring, writes); writing.Margin = new Thickness(26, 2, 0, 2); writing.Visibility = Visibility.Collapsed; All.Children.Add(writing.At(0, 1));
        var bg = Cols(Star, Auto); bg.Children.Add(barText); bg.Children.Add(Bare("\uE711", T("Cancel"), () => Stop(true), 30, 28).At(1)); bar = new Border { Child = bg, Margin = new Thickness(26, 4, 26, 0), Padding = new Thickness(14, 4, 6, 4), CornerRadius = new CornerRadius(7, 7, 0, 0), Background = B(0x14FFFFFF), Visibility = Visibility.Collapsed }; All.Children.Add(bar.At(0, 2));
        // ---- the box you write in
        text = new TextBox { AcceptsReturn = true, TextWrapping = TextWrapping.Wrap, MaxHeight = 160, BorderThickness = new Thickness(0), Background = B(0), FontSize = 15, Padding = new Thickness(4, 7, 4, 7), VerticalAlignment = VerticalAlignment.Center, MaxLength = 8000 }; foreach (var k in new[] { "TextControlBackgroundFocused", "TextControlBackgroundPointerOver", "TextControlBorderBrushFocused", "TextControlBorderBrushPointerOver" }) text.Resources[k] = B(0); text.Resources["TextControlBorderThemeThicknessFocused"] = new Thickness(0);
        send = Press("\uE724", T("Send"), Say, 34, 34); send.Style = Sty("AccentButtonStyle"); send.Padding = new Thickness(0); send.Opacity = 0; send.OpacityTransition = new ScalarTransition();
        var smile = Bare("\uE76E", T("Emoji"), () => { text.Focus(FocusState.Programmatic); Tray.EmojiPanel(); }); var plus = Bare("\uE710", T("Add a file"), Pick); var wg = Cols(Auto, Star, Auto, Auto); wg.ColumnSpacing = 4; wg.Children.Add(plus); wg.Children.Add(text.At(1)); wg.Children.Add(smile.At(2)); wg.Children.Add(send.At(3)); foreach (var x in new[] { plus, smile, send }) x.VerticalAlignment = VerticalAlignment.Bottom;
        var line = new Border { Child = wg, Margin = new Thickness(18, 4, 18, 18), Padding = new Thickness(6), CornerRadius = new CornerRadius(6), Background = B(0x12FFFFFF), BorderBrush = B(0x18FFFFFF), BorderThickness = new Thickness(1, 1, 1, 2) }; text.GotFocus += (s, e) => line.BorderBrush = new LinearGradientBrush { StartPoint = new(0, 0), EndPoint = new(0, 1), GradientStops = { new GradientStop { Color = C(0x18FFFFFF), Offset = .96 }, new GradientStop { Color = Accent.Color, Offset = .97 } } }; text.LostFocus += (s, e) => line.BorderBrush = B(0x18FFFFFF); All.Children.Add(line.At(0, 3));
        text.TextChanged += (s, e) => { bool any = text.Text.Length > 0; send.Opacity = any ? 1 : 0; send.IsHitTestVisible = any; if (any && (typed == null || DateTime.UtcNow - typed > TimeSpan.FromSeconds(3))) { typed = DateTime.UtcNow; SendTo(at, null, "typing", ("on", true)); } if (!any && typed != null) { typed = null; SendTo(at, null, "typing", ("on", false)); } };
        text.PreviewKeyDown += (s, e) => { bool shift = Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Shift).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down); if (e.Key == VirtualKey.Enter && !shift) { e.Handled = true; Say(); } else if (e.Key == VirtualKey.Escape && (answering ?? editing) != null) { e.Handled = true; Stop(true); } else if (e.Key == VirtualKey.Up && text.Text == "") { var m = talk.LastOrDefault(m => m.Mine && Spot(m) == at && m.File == null); if (m != null) { e.Handled = true; Edit(m); } } };
        text.Paste += async (s, e) => { var c = Clipboard.GetContent(); if (c.Contains(StandardDataFormats.Bitmap) && !c.Contains(StandardDataFormats.Text)) { e.Handled = true; await PastePicture(c); } else if (c.Contains(StandardDataFormats.StorageItems)) { e.Handled = true; int to = at; foreach (var f in (await c.GetStorageItemsAsync()).OfType<StorageFile>()) SendFile(f.Path, to); } };
        All.AllowDrop = true; All.Background = B(0); All.DragOver += (s, e) => { if (e.DataView.Contains(StandardDataFormats.StorageItems)) e.AcceptedOperation = DataPackageOperation.Copy; }; All.Drop += async (s, e) => { if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return; int to = at; foreach (var f in await e.DataView.GetStorageItemsAsync()) if (f is StorageFile x) SendFile(x.Path, to); else TellMe("That could not be read. A folder has to be packed into one file first."); };
        // ---- one little toolbar, moved to the message under the pointer
        tools = Row(1); foreach (var e in new[] { "👍", "😂", "❤️" }) { var b = new Button { Content = e, Style = Sty("SubtleButtonStyle"), Width = 32, Height = 30, Padding = new Thickness(0) }; b.Click += (s, _) => { if (pointed != null) Like(pointed.M.Id, e); }; tools.Children.Add(b); }
        void Tool(string g, string tip, Action<Msg> f) { var b = Bare(g, T(tip), () => { if (pointed != null) f(pointed.M); }, 32, 30); b.Tag = tip; ((FontIcon)b.Content).FontSize = 13; tools.Children.Add(b); }
        Tool("\uE97A", "Answer", m => { Doing(T("Answering") + "  " + (m.Mine ? T("yourself") : Name(m)) + "  " + m.Says.Replace('\n', ' ')); answering = m.Id; }); Tool("\uE8C8", "Copy", m => { var p = new DataPackage(); p.SetText(m.Text); Clipboard.SetContent(p); }); Tool("\uE70F", "Edit", Edit); Tool("\uE74D", "Delete", m => Engine.Do("delete", ("id", m.Id)));
    }
    static readonly Brush Back = B(0xFF2A2E3E);

    /// <summary>Where a message belongs: a channel, or, after the channels, one of the others. They stand in the order they came.</summary>
    int Spot(Msg m) { if (m.With == null) return m.Room; int i = win.Mates.FindIndex(x => x.Who == m.With); return i < 0 ? int.MaxValue : Rooms.Length + i; }
    string Peer(int a) => a >= Rooms.Length && a - Rooms.Length < win.Mates.Count ? win.Mates[a - Rooms.Length].Who : null;
    /// <summary>Sends to a channel or to one person. When it is not clear to whom, it goes nowhere.</summary>
    void SendTo(int a, byte[] d, string what, params (string, object)[] more) { if (a < Rooms.Length) Engine.Do(d, what, more); else if (Peer(a) is string w) Engine.Do(d, what, more.Append(("to", (object)w)).ToArray()); }
    public string Title(int a) => a < Rooms.Length ? "# " + T(Rooms[a]) : win.NameOf(Peer(a));
    public bool PrivateWith(string who) => talk.Any(m => m.With == who);
    readonly Dictionary<string, long> reached = new(); long before; readonly Dictionary<int, string> drafts = new();
    /// <summary>They have got everything up to here.</summary>
    public void Reached(string who, long n) { reached[who] = n; foreach (var s in shown) if (s.M.Mine && s.M.With == who && s.M.Nr <= n) s.Card.Opacity = 1; }
    bool Waits(Msg m) => m.Mine && m.Nr > (m.With == null ? delivered : reached.TryGetValue(m.With, out var n) ? n : before);
    // ---------------- what the engine says
    public void Start(List<Msg> m) { talk = m; before = m.Where(x => x.Mine).Select(x => x.Nr).DefaultIfEmpty(0).Max(); reached.Clear(); drafts.Clear(); Fill(); }
    public void Names() { var a = win.Me_ + "\n" + string.Join("\n", win.Mates.Select(m => m.Who + m.Name)); if (a == known) return; known = a; Again(); }
    /// <summary>Somebody writes, or stops.</summary>
    public void Writing(string who, bool on) { writers.RemoveAll(w => w.Who == who || DateTime.UtcNow - w.At > TimeSpan.FromSeconds(7)); if (on) writers.Add((who, DateTime.UtcNow)); if (writers.Count > 0) writes.Text = T("{} is writing", string.Join(", ", writers.Select(w => win.NameOf(w.Who)))); Types(writers.Count > 0); }
    string Name(Msg m) => m.Mine ? win.Me_ : win.NameOf(m.Who); Windows.UI.Color Colour(Msg m) => m.Mine ? Me : win.Of(m.Who)?.Color ?? Friend;
    public void Delivered(long n) { delivered = n; foreach (var s in shown) if (s.M.Mine && s.M.With == null && s.M.Nr <= n) s.Card.Opacity = 1; }
    public int? Changed(string what, string id, string emoji, Msg m)
    {
        if (what == "new" && m != null) { int spot = Spot(m); bool here = spot == at; int i = talk.FindIndex(x => x.At > m.At || x.At == m.At && string.CompareOrdinal(x.Id.PadLeft(32, '0'), m.Id.PadLeft(32, '0')) > 0); if (i < 0) talk.Add(m); else talk.Insert(i, m); bool last = i < 0 || !talk.Skip(i + 1).Any(x => Spot(x) == spot);
            if (here && !Rushes()) { if (!last) Again(); else if (cut) { if (m.Mine) Fill(); } else if (stick && shown.Count >= 3 * Many) Fill(); /* a long evening: the oldest leave the window */ else Add(m, true); } return !m.Mine && !here ? spot : null; }
        if (what == "gone") { talk.RemoveAll(x => x.Id == id); Vanish(id); return null; }
        int k = talk.FindIndex(x => x.Id == id); if (k < 0 || m == null) return null; talk[k] = m; var s = shown.Find(x => x.M.Id == id); if (s == null) return null; s.M = m;
        if (what == "edited") { Body(s.Body, m); Tip(s.Body, T("Edited")); Glow(s); } if (what == "liked") Likes(s, emoji); return null;
    }
    public void File_(string h, byte[] b) { foreach (var w in wants.Where(w => w.H == h).ToList()) w.F(b); wants.RemoveAll(w => w.H == h); }
    void Want(string h, Action<byte[]> f) { wants.Add((h, f)); Engine.Do("want", ("hash", h)); }
    public async void Types(bool on) { int n = ++typing; ring.IsActive = on; writing.Visibility = on ? Visibility.Visible : Visibility.Collapsed; if (on) { await Task.Delay(7000); if (n == typing) { writers.Clear(); Types(false); } } }
    public void TooBig() => TellMe("That file is too big. 100 MB is the most.");
    void TellMe(string s) { barText.Text = T(s); bar.Visibility = Visibility.Visible; }

    // ---------------- drawing
    public void Go(int r)
    {
        // what I had begun to write stays where I began it
        Stop(true); if (r != at) { if (typed != null) { typed = null; SendTo(at, null, "typing", ("on", false)); } drafts[at] = text.Text; at = r; text.Text = drafts.Remove(r, out var d) ? d : ""; text.SelectionStart = text.Text.Length; }
        Fill(); Arrive(scroll, 14, 1); text.Focus(FocusState.Programmatic); }
    List<Msg> Here() => talk.Where(m => Spot(m) == at).ToList();
    /// <summary>The channel, at its newest message.</summary>
    public void Fill() { var h = Here(); Draw(h, Math.Max(0, h.Count - Many), h.Count); stick = true; Down(true); }
    /// <summary>The same part drawn once more, without what you are reading moving away.</summary>
    void Again()
    {
        if (stick || shown.Count == 0) { Fill(); return; } var h = Here(); int a = h.FindIndex(m => m.Id == shown[0].M.Id), b = h.FindLastIndex(m => m.Id == shown[^1].M.Id); if (a < 0 || b < 0) { Fill(); return; }
        Hold(() => Draw(h, whole ? 0 : a, cut ? b + 1 : Math.Min(h.Count, b + 1 + Many)));
    }
    /// <summary>Does this, and what you are reading keeps its place, whatever comes or goes above it.</summary>
    void Hold(Action f)
    {
        stick = false; double y(Shown s) => s.Card.TransformToVisual(list).TransformPoint(new()).Y; double v = scroll.VerticalOffset; scroll.UpdateLayout(); int l = 0, r = shown.Count; while (l < r) { int k = (l + r) / 2; if (y(shown[k]) + shown[k].Card.ActualHeight > v + 1) r = k; else l = k + 1; } var (id, down) = l < shown.Count ? (shown[l].M.Id, y(shown[l]) - v) : (null, 0);
        f(); scroll.UpdateLayout(); if (shown.Find(s => s.M.Id == id) is Shown x) scroll.ChangeView(null, Math.Max(0, y(x) - down), null, true);
    }
    /// <summary>This part of the channel, and nothing else.</summary>
    void Draw(List<Msg> h, int from, int to)
    {
        text.PlaceholderText = at < Rooms.Length ? T("Message #{}", T(Rooms[at])) : T("Message {}", Title(at)); Point(null); list.Children.Clear(); shown.Clear(); day = ""; last = null; wants.Clear(); cut = to < h.Count; list.Children.Add(Top(from == 0)); foreach (var m in h.GetRange(from, to - from)) Add(m, false);
    }
    /// <summary>What stands at the very top: how the channel began, or a way to what was said before.</summary>
    FrameworkElement Top(bool all)
    {
        whole = all; if (!all) { var b = new Button { Content = T("Show earlier messages"), HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(0, 14, 0, 0) }; b.Click += (s, e) => Earlier(); return b; }
        if (at >= Rooms.Length) return Col(4, new Face(58, win.Of(Peer(at))?.Color ?? Friend) { Name_ = Title(at), Who = Peer(at), HorizontalAlignment = HorizontalAlignment.Left }, Text(Title(at), 22, true), Text(T("Only the two of you see this. Nobody else in the room gets it."), 12.5, false, Quiet)).Pad(24, 20, 24, 8);
        var g = new Grid { Width = 58, Height = 58, HorizontalAlignment = HorizontalAlignment.Left, CornerRadius = new CornerRadius(29), Background = B(0x14FFFFFF) }; var h = Text("#", 28, true); h.HorizontalAlignment = HorizontalAlignment.Center; g.Children.Add(h); return Col(4, g, Text(T("This is the start of #{}", T(Rooms[at])), 22, true), Text(T("Links are only text. Nothing is contacted until you click."), 12.5, false, Quiet)).Pad(24, 20, 24, 8);
    }
    /// <summary>The next row: at the end, or below the last one that was put in further up.</summary>
    void Lay(UIElement x) { if (put < 0) list.Children.Add(x); else list.Children.Insert(put++, x); }
    /// <summary>More of what was said before, above what is there.</summary>
    public void Earlier()
    {
        if (whole || shown.Count == 0) return; var h = Here(); int to = h.FindIndex(m => m.Id == shown[0].M.Id); if (to <= 0) return; int from = Math.Max(0, to - Many);
        // the first one so far is drawn once more: what stands above it decides whether it needs a name and a day
        Hold(() =>
        {
            var old = shown[0]; if (pointed == old) Point(null); var rest = shown.Skip(1).ToList(); var (d, l) = (day, last); for (int i = list.Children.IndexOf(old.Card); i >= 0; i--) list.Children.RemoveAt(i);
            shown.Clear(); day = ""; last = null; list.Children.Insert(0, Top(from == 0)); put = 1; foreach (var m in h.GetRange(from, to - from + 1)) Add(m, false); put = -1; if (rest.Count > 0) { (day, last) = (d, l); shown.AddRange(rest); }
        });
    }
    /// <summary>And what came after, below it, when the window does not go all the way to the newest.</summary>
    void Later() { var h = Here(); int n = shown.Count == 0 ? -1 : h.FindLastIndex(m => m.Id == shown[^1].M.Id); if (n < 0) { Fill(); return; } int to = Math.Min(h.Count, n + 1 + Many); foreach (var m in h.GetRange(n + 1, to - n - 1)) Add(m, false); cut = to < h.Count; }
    /// <summary>The scrolling has come to rest near the end of what is drawn: more is put in there.</summary>
    void Edge() { bool up = !whole && scroll.VerticalOffset < scroll.ViewportHeight, down = cut && scroll.ScrollableHeight - scroll.VerticalOffset < scroll.ViewportHeight; if (up || down) list.DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () => { if (up) Earlier(); else Later(); }); }
    /// <summary>Many at once, after a night away: they are drawn together, when the last of them has come.</summary>
    bool Rushes()
    {
        if (DateTime.UtcNow - rushed > TimeSpan.FromMilliseconds(100)) { rushed = DateTime.UtcNow; rush = 1; return false; } if (++rush < 30) return false;
        if (rush == 30) { var t = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(100) }; t.Tick += (s, e) => { t.Stop(); rushed = default; Again(); }; t.Start(); } return true;
    }
    void Add(Msg m, bool alive)
    {
        var t = DateTimeOffset.FromUnixTimeMilliseconds(m.At).LocalDateTime; var d = t.ToString("yyyy-MM-dd");
        if (d != day) { day = d; last = null; string s = t.Date == DateTime.Today ? T("Today") : t.Date == DateTime.Today.AddDays(-1) ? T("Yesterday") : W.Date(t); var g = Cols(Star, Auto, Star); foreach (int i in new[] { 0, 2 }) g.Children.Add(new Border { Height = 1, Background = B(0x14FFFFFF), VerticalAlignment = VerticalAlignment.Center }.At(i)); g.Children.Add(Text(s, 12, true, Quiet).At(1).Pad(14, 0, 14)); Lay(g.Pad(24, 14, 24, 4)); }
        bool head = last != (m.Who ?? "me") || m.Answers != null; last = m.Who ?? "me"; var col = new StackPanel { Spacing = 2 }; var x = new Shown { M = m, Head = head };
        if (m.Answers != null && talk.Find(q => q.Id == m.Answers) is Msg q) { var f = new Face(16, Colour(q)) { Name_ = Name(q), Who = q.Who ?? "me" }; var r = Row(7, new Border { Width = 22, Height = 8, BorderBrush = B(0xFF4A5068), BorderThickness = new Thickness(2, 2, 0, 0), CornerRadius = new CornerRadius(6, 0, 0, 0), VerticalAlignment = VerticalAlignment.Bottom }, f, Text(Name(q), 13, true), Text(q.Says.Replace('\n', ' '), 13, false, Quiet)); r.Pad(19, 0, 0, 2); r.Background = B(0); ((TextBlock)r.Children[3]).MaxWidth = 460; r.Tapped += (s, e) => To(q.Id); col.Children.Add(r); }
        var row = Cols(Px(38), Star); row.ColumnSpacing = 14; var v = Col(2);
        if (head) { var face = new Face(38, Colour(m)) { Name_ = Name(m), Who = m.Who ?? "me", VerticalAlignment = VerticalAlignment.Top }; var name = Text(Name(m), 14.5, true); if (m.Who != null) foreach (var o in new FrameworkElement[] { face, name }) o.RightTapped += (s, e) => { e.Handled = true; win.PersonMenu(m.Who, o); }; row.Children.Add(face); v.Children.Add(Row(9, name, Text(t.ToString("HH:mm"), 12, false, Quiet))); } else { x.When = Text(t.ToString("HH:mm"), 10.5, false, Quiet); x.When.HorizontalAlignment = HorizontalAlignment.Center; x.When.Opacity = 0; row.Children.Add(x.When); }
        x.Body = new TextBlock { TextWrapping = TextWrapping.Wrap, FontSize = 15, IsTextSelectionEnabled = true }; if (m.File == null) { Body(x.Body, m); v.Children.Add(x.Body); } else v.Children.Add(Shows(m.File)); if (m.Edited) Tip(x.Body, T("Edited")); x.Likes = Row(5); v.Children.Add(x.Likes); row.Children.Add(v.At(1)); col.Children.Add(row);
        x.Card = new Border { Child = new Grid { Children = { col } }, Padding = new Thickness(24, head ? 9 : 2, 24, 2), Background = B(0), Opacity = Waits(m) ? .55 : 1, OpacityTransition = new ScalarTransition(), BackgroundTransition = new BrushTransition { Duration = TimeSpan.FromMilliseconds(260) } }; x.Card.PointerEntered += (s, e) => Point(x); x.Card.PointerExited += (s, e) => { if (pointed == x) Point(null); };
        shown.Add(x); Likes(x, null); Lay(x.Card); if (alive) { if (m.Mine) stick = true; x.Card.Loaded += (s, e) => Arrive(((Border)s).Child, 18); }
    }
    static void Body(TextBlock b, Msg m)
    {
        b.Inlines.Clear(); int n = m.Text.EnumerateRunes().Count(r => r.Value is not (0xfe0f or 0x200d or ' ')); bool big = n is > 0 and <= 3 && m.Text.EnumerateRunes().All(r => r.Value > 0x2190); b.FontSize = big ? 38 : 15;
        // links can be clicked, and that is all: nothing is looked up, and there is no preview
        foreach (var part in System.Text.RegularExpressions.Regex.Split(m.Text, @"(?<=\s)|(?=\s)")) if ((part.StartsWith("https://") || part.StartsWith("http://")) && Uri.TryCreate(part, UriKind.Absolute, out var u)) { var h = new Hyperlink { Foreground = Accent, UnderlineStyle = UnderlineStyle.None }; h.Inlines.Add(new Run { Text = part }); h.Click += (s, e) => _ = Launcher.LaunchUriAsync(u); ToolTipService.SetToolTip(h, part); b.Inlines.Add(h); } else if (part != "") b.Inlines.Add(new Run { Text = part });
    }
    void Likes(Shown x, string fresh)
    {
        x.Likes.Children.Clear(); x.Likes.Visibility = x.M.Likes.Count > 0 ? Visibility.Visible : Visibility.Collapsed; x.Likes.Margin = new Thickness(0, x.M.Likes.Count > 0 ? 4 : 0, 0, 0);
        foreach (var l in x.M.Likes) { var b = new Button { Content = $"{l.E}  {(l.Mine ? 1 : 0) + l.Theirs.Count}", FontSize = 13, Padding = new Thickness(9, 2, 9, 3), MinHeight = 0, CornerRadius = new CornerRadius(12), Background = l.Mine ? new SolidColorBrush(Accent.Color) { Opacity = .2 } : B(0x10FFFFFF), BorderBrush = l.Mine ? new SolidColorBrush(Accent.Color) { Opacity = .6 } : B(0x12FFFFFF) }; Tip(b, string.Join(", ", l.Theirs.Select(win.NameOf).Concat(l.Mine ? new[] { T("You") } : Array.Empty<string>()))); b.Click += (s, e) => Like(x.M.Id, l.E); x.Likes.Children.Add(b); if (l.E == fresh) b.Loaded += (s, e) => Arrive(b, 0, .3f); }
    }
    void Like(string id, string e) => Engine.Do("like", ("id", id), ("emoji", e));
    void Point(Shown x)
    {
        if (pointed != null) { ((Grid)pointed.Card.Child).Children.Remove(tools.Parent as Border ?? holder); pointed.Card.Background = B(0); if (pointed.When != null) pointed.When.Opacity = 0; } pointed = x; if (x == null) return;
        holder ??= new Border { Child = tools, HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Top, Background = Back, BorderBrush = B(0x1CFFFFFF), BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(7), Padding = new Thickness(3), Margin = new Thickness(0, -12, 0, -40) }; foreach (var b in tools.Children.OfType<Button>()) b.Visibility = (b.Tag as string) switch { "Edit" => x.M.Mine && x.M.File == null, "Delete" => x.M.Mine, "Copy" => x.M.File == null, _ => true } ? Visibility.Visible : Visibility.Collapsed;
        ((Grid)x.Card.Child).Children.Add(holder); x.Card.Background = B(0x08FFFFFF); if (x.When != null) x.When.Opacity = 1;
    }
    Border holder; readonly ProgressRing ring;
    async void Glow(Shown x) { x.Card.Background = new SolidColorBrush(Accent.Color) { Opacity = .18 }; await Task.Delay(1300); x.Card.Background = B(0); }
    void Vanish(string id) { int i = shown.FindIndex(s => s.M.Id == id); if (i < 0) return; var x = shown[i]; if (pointed == x) Point(null); shown.RemoveAt(i); list.Children.Remove(x.Card); last = null; if (x.Head) Again(); }
    void Down(bool now = false) { scroll.UpdateLayout(); scroll.ChangeView(null, scroll.ScrollableHeight, null, now); }
    public void To(string id, bool glow = true) { if (shown.All(s => s.M.Id != id)) { var h = Here(); int n = h.FindIndex(m => m.Id == id); if (n < 0) return; Draw(h, Math.Max(0, n - Many / 2), Math.Min(h.Count, n + Many / 2)); } stick = false; scroll.UpdateLayout(); var x = shown.Find(s => s.M.Id == id); if (x == null) return; var y = x.Card.TransformToVisual(list).TransformPoint(new()).Y; scroll.ChangeView(null, Math.Max(0, y - (glow ? scroll.ViewportHeight / 2.5 : 40)), null, !glow); if (glow) Glow(x); }
    /// <summary>The newest first, from every channel. Only looks in what is on this computer.</summary>
    public IEnumerable<Hit> Search(string s) { s = s.Trim(); if (s == "") return Array.Empty<Hit>(); return Enumerable.Reverse(talk).Where(m => m.Text.Contains(s, StringComparison.CurrentCultureIgnoreCase) || m.File?.Name.Contains(s, StringComparison.CurrentCultureIgnoreCase) == true).Take(60).Select(m => new Hit { Id = m.Id, Room = Spot(m), Who = $"{Name(m)} · {Title(Spot(m))} · {DateTimeOffset.FromUnixTimeMilliseconds(m.At).LocalDateTime:d MMM yyyy HH:mm}", What = m.Says.Replace('\n', ' ') }).ToList(); }

    // ---------------- writing and files
    void Doing(string s) { Stop(false); barText.Text = s; bar.Visibility = Visibility.Visible; text.Focus(FocusState.Programmatic); }
    void Stop(bool clear) { if (clear && editing != null) text.Text = ""; answering = editing = null; bar.Visibility = Visibility.Collapsed; }
    void Edit(Msg m) { Doing(T("Editing") + "  " + T("Esc to cancel")); editing = m.Id; text.Text = m.Text; text.SelectionStart = text.Text.Length; }
    public void Say() { var s = text.Text.Replace("\r\n", "\n").Replace('\r', '\n').Trim(); if (s == "") return; var (a, e) = (answering, editing); text.Text = ""; Stop(false); stick = true; if (e != null) Engine.Do("edit", ("id", e), ("text", s)); else SendTo(at, null, "say", ("room", at < Rooms.Length ? at : 0), ("text", s), ("answers", a)); }
    async void Pick() { int to = at; var p = new Windows.Storage.Pickers.FileOpenPicker(); p.FileTypeFilter.Add("*"); WinRT.Interop.InitializeWithWindow.Initialize(p, WinRT.Interop.WindowNative.GetWindowHandle(win)); if (await p.PickSingleFileAsync() is StorageFile f) SendFile(f.Path, to); }
    /// <summary>`to` is where I was when I chose it, however long it takes to read.</summary>
    public async void SendFile(string path, int to = -1) { if (to < 0) to = at; try { if (new FileInfo(path).Length > 100 << 20) { TooBig(); return; } SendBytes(Path.GetFileName(path), await File.ReadAllBytesAsync(path), to); } catch { TellMe("That could not be read. A folder has to be packed into one file first."); } }
    void SendBytes(string name, byte[] b, int to) { stick = true; SendTo(to, b, "send", ("room", to < Rooms.Length ? to : 0), ("name", name), ("picture", IsPicture(b))); }
    async Task PastePicture(DataPackageView c) { int to = at; try { using var s = await (await c.GetBitmapAsync()).OpenReadAsync(); var d = await Windows.Graphics.Imaging.BitmapDecoder.CreateAsync(s); var p = await d.GetSoftwareBitmapAsync(); using var o = new Windows.Storage.Streams.InMemoryRandomAccessStream(); var e = await Windows.Graphics.Imaging.BitmapEncoder.CreateAsync(Windows.Graphics.Imaging.BitmapEncoder.PngEncoderId, o); e.SetSoftwareBitmap(p); await e.FlushAsync(); o.Seek(0); var b = new Windows.Storage.Streams.Buffer((uint)o.Size); await o.ReadAsync(b, b.Capacity, Windows.Storage.Streams.InputStreamOptions.None); SendBytes("picture.png", b.ToArray(), to); } catch { } }
    /// <summary>Only these four are shown as pictures, and only when the bytes say so themselves.</summary>
    static bool IsPicture(byte[] b) => b.Length > 12 && (b[0] == 0x89 && b[1] == 'P' && b[2] == 'N' && b[3] == 'G' || b[0] == 0xff && b[1] == 0xd8 && b[2] == 0xff || b[0] == 'G' && b[1] == 'I' && b[2] == 'F' && b[3] == '8' || b[0] == 'R' && b[1] == 'I' && b[2] == 'F' && b[3] == 'F' && b[8] == 'W' && b[9] == 'E' && b[10] == 'B' && b[11] == 'P');
    async void Save(string name, byte[] b) { var p = new Windows.Storage.Pickers.FileSavePicker { SuggestedFileName = Path.GetFileNameWithoutExtension(name) }; var x = Path.GetExtension(name); p.FileTypeChoices.Add(x == "" ? "*" : x, new List<string> { x == "" ? "." : x }); WinRT.Interop.InitializeWithWindow.Initialize(p, WinRT.Interop.WindowNative.GetWindowHandle(win)); try { if (await p.PickSaveFileAsync() is StorageFile f) await FileIO.WriteBytesAsync(f, b); } catch { TellMe("It could not be saved there."); } }
    /// <summary>A picture in the chat, or a file to save. The bytes come from the friend, never from the internet.</summary>
    FrameworkElement Shows(FileInfo_ f)
    {
        var name = f.Name.Split('/', '\\').Last();
        if (f.Picture)
        {
            var im = new Image { FlowDirection = FlowDirection.LeftToRight, Stretch = Stretch.Uniform, MaxWidth = 420, MaxHeight = 320 }; var b = new Button { Content = im, Padding = new Thickness(0), Width = 220, Height = 124, HorizontalAlignment = HorizontalAlignment.Left, CornerRadius = new CornerRadius(8), Background = B(0x0DFFFFFF) }; Tip(b, $"{name} · {Kit.Size(f.Size)}");
            void Put((BitmapImage S, double W, double H) p) { b.Width = p.W; b.Height = p.H; im.Source = p.S; }
            // how big it is stands in its first bytes. Only then is it unpacked, and no bigger than a sharp screen can show it here
            if (pics.TryGetValue(f.Hash, out var had)) Put(had); else Want(f.Hash, async d => { if (!IsPicture(d)) return; try { using var ms = new MemoryStream(d); using var r = ms.AsRandomAccessStream(); var z = await Windows.Graphics.Imaging.BitmapDecoder.CreateAsync(r); double w = z.OrientedPixelWidth, h = z.OrientedPixelHeight; if (w < 1 || h < 1 || w > 16384 || h > 16384 || w * h > 120e6) return; double k = Math.Min(1, Math.Min(420 / w, 320 / h)); b.Width = w * k; b.Height = h * k; var s = new BitmapImage(); if (k < .4 && d[0] != 'G') s.DecodePixelWidth = Math.Max(1, (int)(z.PixelWidth * k * 2)); r.Seek(0); await s.SetSourceAsync(r); if (pics.Count > 60) pics.Clear(); pics[f.Hash] = (s, w * k, h * k); Put(pics[f.Hash]); } catch { } }); b.Click += (s, e) => Want(f.Hash, d => Save(name, d)); return b;
        }
        var btn = Bare("\uE896", T("Save"), null_); btn.Click += (s, e) => { btn.IsEnabled = false; Want(f.Hash, d => { btn.IsEnabled = true; Save(name, d); }); }; var n = Text(name, 14, true); n.MaxWidth = 320; return new Border { HorizontalAlignment = HorizontalAlignment.Left, Padding = new Thickness(14, 10, 8, 10), CornerRadius = new CornerRadius(8), Background = B(0x0DFFFFFF), BorderBrush = B(0x12FFFFFF), BorderThickness = new Thickness(1), Child = Row(13, Icon("\uE8A5", 24), Col(1, n, Text(Kit.Size(f.Size), 12.5, false, Quiet)), btn) };
    }
    static void null_() { }

    // ---------------- for tests, the same words as on Linux
    public string FilmText() => string.Join("|", talk.Select(m => (m.Mine ? "+" : "-") + m.Text + (m.File != null ? $"[{m.File.Name}]" : "") + string.Concat(m.Likes.Select(l => l.E))));
    /// <summary>The first message that can be seen, and how far down it begins.</summary>
    public string Place() { foreach (var s in shown) { var y = s.Card.TransformToVisual(scroll).TransformPoint(new()).Y; if (y + s.Card.ActualHeight > 1) return $"{y:0} {s.M.Text}"; } return "-"; }
    public string ScrollTo(string v) { if (double.TryParse(v, out var y)) { stick = false; scroll.ChangeView(null, y, null, true); } return $"{scroll.VerticalOffset:0} {scroll.ScrollableHeight:0}"; }
    public string PressJump() { if (jump.IsHitTestVisible != true) return "false"; if (cut) { Fill(); Arrive(scroll, 14, 1); } else { stick = true; Down(); } return "true"; }
    public void FilmType(string s) => text.Text = s; public void FilmLike(string e) => Like(talk[^1].Id, e); public void FilmEdit(string s) { Edit(talk.Last(m => m.Mine)); text.Text = s; Say(); } public bool Writes => writing.Visibility == Visibility.Visible; public string Heads => string.Concat(shown.Select(s => s.Head ? "H" : ".")); public int Count => shown.Count;
}
