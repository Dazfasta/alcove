using Microsoft.UI.Text;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using Windows.System;
using static Alcove.Kit;
using static Alcove.W;
namespace Alcove;

/// <summary>The window around the conversation: the friends, the channels, the call, the code, settings.</summary>
public sealed partial class Main : Window
{
    static readonly string[] Rooms = { "general", "games", "pictures" };
    static readonly (string, uint)[] Colors_ = { ("Blue", 0xFF8094FF), ("Mint", 0xFF35C79A), ("Rose", 0xFFF0709B), ("Amber", 0xFFF0A24A), ("Violet", 0xFFA77BF3) };
    string me = ""; bool keyring; bool? waiting; int at; string code = "";
    internal readonly Chat chat; readonly Grid root = Rows(Px(46), Auto, Star), body, empty;
    readonly AutoSuggestBox find = new(); readonly TextBlock friendName = Text("Alcove", 17, true), state = Text("", 12.5, false, Quiet), roomName = Text("", 16, true), lockText = Text("", 12.5, true), meName = Text("", 14, true), myName = Text("");
    readonly Microsoft.UI.Xaml.Shapes.Ellipse dot = new() { Width = 8, Height = 8, Fill = Amber }; readonly Button mate, lockB; readonly ListView chans = new() { SelectionMode = ListViewSelectionMode.Single, Padding = new Thickness(0) }; readonly Microsoft.UI.Xaml.Shapes.Ellipse[] news = new Microsoft.UI.Xaml.Shapes.Ellipse[3];
    readonly Face meFace = new(32, Kit.Me) { Who = "me" }, myFace = new(34, Kit.Me) { Who = "me" }; Button noLook; readonly Flyout people; readonly ListView dms = new() { SelectionMode = ListViewSelectionMode.Single, Padding = new Thickness(0) }; readonly FrameworkElement dmHead; readonly InfoBar bar = new() { IsClosable = true, Severity = InfoBarSeverity.Warning, Margin = new Thickness(18, 10, 18, 0) }; readonly Grid stage = new();
    readonly ProgressRing waitRing = new() { Width = 18, Height = 18, IsActive = false }; readonly StackPanel waitNote; readonly Button begin; readonly Grid side;
    internal readonly Call call;

    public Main()
    {
        Title = "Alcove"; SystemBackdrop = new Microsoft.UI.Xaml.Media.MicaBackdrop { Kind = Microsoft.UI.Composition.SystemBackdrops.MicaKind.BaseAlt }; ExtendsContentIntoTitleBar = true; AppWindow.TitleBar.PreferredHeightOption = TitleBarHeightOption.Tall; Light(AppWindow.TitleBar); AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "alcove.ico"));
        ((OverlappedPresenter)AppWindow.Presenter).PreferredMinimumWidth = 760; ((OverlappedPresenter)AppWindow.Presenter).PreferredMinimumHeight = 520; Place();
        root.Background = B(Microsoft.UI.Composition.SystemBackdrops.MicaController.IsSupported() ? 0x8C171A2Bu : 0xFF1A1D2Bu);          // a breath of blue over the glass. Windows 10 has no such glass: a calm colour instead
        root.FlowDirection = W.Way; chat = new Chat(this); call = new Call(this);

        // ---- the bar on top, with the search in the middle as in Windows' own apps
        top = Cols(Px(200), Star, Px(200)); top.FlowDirection = FlowDirection.LeftToRight;          // Windows' own buttons stay to the right
        top.Children.Add(Row(11, new Image { FlowDirection = FlowDirection.LeftToRight, Source = new Microsoft.UI.Xaml.Media.Imaging.BitmapImage(new Uri(Path.Combine(AppContext.BaseDirectory, "alcove.ico"))) { DecodePixelWidth = 40 }, Width = 20, Height = 20 }, Text("Alcove", 12.5)).Pad(18));
        find.PlaceholderText = T("Search in everything you have written"); find.QueryIcon = Icon("\uE721", 12); find.MaxWidth = 440; find.HorizontalAlignment = HorizontalAlignment.Stretch; find.VerticalAlignment = VerticalAlignment.Center; find.TextChanged += (s, e) => { if (e.Reason == AutoSuggestionBoxTextChangeReason.UserInput) find.ItemsSource = chat.Search(find.Text).ToList(); }; find.SuggestionChosen += (s, e) => { if (e.SelectedItem is Hit h) Found(h); }; find.QuerySubmitted += (s, e) => { var h = e.ChosenSuggestion as Hit ?? chat.Search(find.Text).FirstOrDefault(); if (h != null) Found(h); };
        find.ItemTemplate = null; top.Children.Add(find.At(1)); root.Children.Add(top); SetTitleBar(top); top.SizeChanged += (s, e) => Grip(top); find.SizeChanged += (s, e) => Grip(top);

        // ---- friends, channels, the call
        mate = new Button { Width = 44, Height = 44, CornerRadius = new CornerRadius(9), Padding = new Thickness(0), Style = Sty("AccentButtonStyle"), FontSize = 17, FontWeight = FontWeights.Bold }; var plus = Press("\uE710", T("Add a friend"), AddFriend, 44, 44); plus.CornerRadius = new CornerRadius(9); ((FontIcon)plus.Content).Foreground = Green;
        var rail = Col(9, mate, plus); rail.Pad(12, 6, 10); var cog2 = Bare("\uE713", T("Settings"), Settings, 44, 40); railG = Rows(Star, Auto); railG.Children.Add(rail); railG.Children.Add(cog2.At(0, 1).Pad(12, 0, 10, 14)); railCog = cog2;
        side = Rows(Auto, Star, Auto); side.Width = 252; side.Padding = new Thickness(0, 4, 10, 10); // the name on top opens the list of everybody in the room
        var folk = Col(2, Text(T("People"), 12.5, true, Quiet).Pad(0, 0, 0, 4), Row(12, myFace, Col(0, myName, Text(T("You"), 12.5, false, Quiet))).Pad(0, 6, 0, 6), folks); folk.MinWidth = 210; people = new Flyout { Content = folk, Placement = Microsoft.UI.Xaml.Controls.Primitives.FlyoutPlacementMode.BottomEdgeAlignedLeft };
        var name = Cols(Star, Auto); name.Children.Add(Col(3, friendName, Row(8, dot, state))); name.Children.Add(Icon("\uE70D", 10).At(1).Pad(8)); var head = new Button { Content = name, Style = Sty("SubtleButtonStyle"), HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Stretch, Padding = new Thickness(12, 5, 12, 7), Flyout = people }; Tip(head, T("People")); side.Children.Add(head);
        for (int i = 0; i < 3; i++) { var g = Cols(Px(24), Star, Auto); g.Children.Add(Text("#", 15, true, Quiet)); g.Children.Add(Text(T(Rooms[i])).At(1)); news[i] = new() { Width = 8, Height = 8, Fill = Accent, Opacity = 0, OpacityTransition = new ScalarTransition(), VerticalAlignment = VerticalAlignment.Center }; g.Children.Add(news[i].At(2)); chans.Items.Add(new ListViewItem { Content = g, HorizontalContentAlignment = HorizontalAlignment.Stretch, MinHeight = 38, Margin = new Thickness(0, 0, 0, 2) }); }
        dms.SelectionChanged += (s, e) => { if (dms.SelectedIndex >= 0) Go(Rooms.Length + dms.SelectedIndex); };
        chans.SelectedIndex = 0; chans.SelectionChanged += (s, e) => { if (chans.SelectedIndex >= 0) Go(chans.SelectedIndex); };
        dmHead = Text(T("Direct messages"), 12.5, true, Quiet).Pad(12, 12, 0, 6); dmHead.Visibility = dms.Visibility = Visibility.Collapsed;
        var voiceHead = Cols(Star, Auto); voiceHead.Children.Add(Text(T("Voice"), 12.5, true, Quiet)); voiceHead.Children.Add(call.Ring.Button.At(1)); voiceHead.Pad(12, 12, 0, 2);
        var mid = Col(0, Text(T("Channels"), 12.5, true, Quiet).Pad(12, 18, 0, 6), chans, dmHead, dms, voiceHead, call.Lounge); side.Children.Add(new ScrollViewer { Content = mid, VerticalScrollBarVisibility = ScrollBarVisibility.Auto }.At(0, 1));
        var meRow = Cols(Auto, Star, Auto); meRow.Children.Add(meFace); meRow.Children.Add(meName.At(1).Pad(11)); meRow.Children.Add(Bare("\uE713", T("Settings"), Settings).At(2));
        var gift = new Button { Content = Row(8, Text("\u2665", 14, true, B(0xFFFF6B9A)), Text(T("Donate"), 13)), Style = Sty("SubtleButtonStyle"), VerticalAlignment = VerticalAlignment.Center }; Tip(gift, T("Alcove is free. A gift helps it grow."));
        gift.Click += async (s, e) => await Windows.System.Launcher.LaunchUriAsync(new System.Uri("https://ko-fi.com/dazfasta"));
        side.Children.Add(Col(0, call.GameBox, new Border { CornerRadius = new CornerRadius(8), Background = B(0x0DFFFFFF), BorderBrush = B(0x12FFFFFF), BorderThickness = new Thickness(1), Padding = new Thickness(12), Child = Col(0, call.Card, meRow) }).At(0, 2));

        // ---- the conversation
        var lr = Row(6, Icon("\uE72E", 12), lockText); lockB = new Button { Content = lr, CornerRadius = new CornerRadius(14), Padding = new Thickness(11, 4, 13, 4), Background = B(0x184ADE80), BorderBrush = B(0x224ADE80), Foreground = B(0xFF93EFB4) }; lockB.Click += (s, e) => { var m = Here.FirstOrDefault(m => !m.Compared) ?? Here.FirstOrDefault(); if (m != null) Ask(m.Who); };
        headbar = Cols(Auto, Auto, Star, Auto); headbar.Height = 54; headbar.Padding = new Thickness(24, 0, 14, 0); headbar.BorderBrush = B(0x0FFFFFFF); headbar.BorderThickness = new Thickness(0, 0, 0, 1); headbar.Children.Add(roomName); headbar.Children.Add(lockB.At(1).Pad(14)); headbar.Children.Add(gift.At(3));
        talk = Rows(Auto, Auto, Auto, Star); talk.Children.Add(headbar); talk.Children.Add(Col(0, call.Hush.All, bar).At(0, 1)); talk.Children.Add(stage.At(0, 2)); talk.Children.Add(chat.All.At(0, 3)); talk.Children.Add(note.At(0, 3));
        var inner = Cols(Star); inner.Children.Add(talk);
        // ---- before there is a friend
        begin = Word(T("Add a friend"), AddFriend, true); begin.HorizontalAlignment = HorizontalAlignment.Center; begin.MinWidth = 190; waitNote = Row(10, waitRing, Text(T("Waiting for your friend"), 14, true)); waitNote.HorizontalAlignment = HorizontalAlignment.Center; waitNote.Visibility = Visibility.Collapsed;
        var words = Text(T("No server, no account, no ads, no previews. Only you and your friends can read what you write."), 14, false, Quiet); words.TextWrapping = TextWrapping.Wrap; words.MaxWidth = 420; words.TextAlignment = TextAlignment.Center; var big = Text(T("Peer-to-peer chat, voice and streaming"), 26, true); big.HorizontalAlignment = HorizontalAlignment.Center;
        var hello = Col(12, new Image { FlowDirection = FlowDirection.LeftToRight, Source = new Microsoft.UI.Xaml.Media.Imaging.BitmapImage(new Uri(Path.Combine(AppContext.BaseDirectory, "alcove.ico"))), Width = 112, Height = 112 }, big, words, begin.Pad(0, 10), waitNote.Pad(0, 6)); hello.VerticalAlignment = VerticalAlignment.Center; hello.HorizontalAlignment = HorizontalAlignment.Center; empty = new Grid { Visibility = Visibility.Collapsed }; empty.Children.Add(hello);
        var sheet = sheetB = new Border { CornerRadius = new CornerRadius(9, 0, 0, 0), Background = B(0x0BFFFFFF), BorderBrush = B(0x14FFFFFF), BorderThickness = new Thickness(1, 1, 0, 0), Child = new Grid { Children = { inner, empty } } };
        body = Cols(Auto, Auto, Star); body.Children.Add(railG); body.Children.Add(side.At(1)); body.Children.Add(sheet.At(2)); root.Children.Add(body.At(0, 2)); renew = new Renew(this); root.Children.Add(renew.Bar.At(0, 1)); Grid.SetRowSpan(call.Ring.All, 3); root.Children.Add(call.Ring.All); talkPart = inner; Content = root;

        root.KeyDown += (s, e) => { bool ctrl = Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Control).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down); if (ctrl && e.Key == VirtualKey.F) { find.Focus(FocusState.Keyboard); e.Handled = true; } else if (ctrl && e.Key == VirtualKey.Q) { leaving = true; Close(); } else if (e.Key == VirtualKey.Escape && call.Wide) call.Full(false); else if (e.Key == VirtualKey.F11 && call.Watching) call.Full(!call.Wide); };
        Activated += (s, e) => { active = e.WindowActivationState != WindowActivationState.Deactivated; waitRing.IsActive = waiting != null && active; };
        AppWindow.Closing += (s, e) => { if (!leaving && (Here.Any() || waiting != null) && !Has("quit-with-the-window")) { e.Cancel = true; Rest(); } }; Closed += (s, e) => { Keep(); call.Quit(); Engine.Stop(); tray?.Dispose(); Environment.Exit(0); };
        stage.Children.Add(call.Show.All); Whole(); Engine.Heard += (e, d) => DispatcherQueue.TryEnqueue(() => { try { Hear(e, d); } catch (Exception x) { Wrong(x.Message); } }); Engine.Start(App.Home); tray = App.Own ? null : new Tray(this); chat.Fill();
        if (Environment.GetEnvironmentVariable("ALCOVE_FILM") is string film) Film.Run(this, film);
    }
    internal readonly Renew renew; readonly Button railCog; readonly Grid talkPart; internal bool active = true; bool leaving; readonly Tray tray;
    internal string Me_ => me == "" ? T("You") : me; readonly StackPanel folks = new() { Spacing = 2 }; internal readonly List<Mate> Mates = new();
    /// <summary>The others in the room, whether they are here right now or not.</summary>
    internal IEnumerable<Mate> Here => Mates.Where(m => !m.Gone); internal Mate Of(string who) => Mates.Find(m => m.Who == who); internal string NameOf(string who) => Of(who)?.Name_ ?? T("Friend"); internal Mate Named_(string n) => n == "" ? Here.FirstOrDefault() : Mates.Find(m => m.Name == n);
    Mate Read(JsonElement p) { var w = S(p, "who"); var m = Of(w); if (m == null) { m = new Mate(w, Mates.Count, Ask, x => call.Show.Look(x)); m.AskPeek = x => Engine.Do("peekat", ("who", x)); m.PeekSays = call.Show.PeekSays; m.Write = WriteTo; m.Row_.RightTapped += (s, e) => PersonMenu(w, m.Row_); Mates.Add(m); dms.Items.Add(m.Dm); folks.Children.Add(m.Row_); call.Add(m); } m.Read(p); return m; }
    internal int At_ => at;
    static string F(string n) => Path.Combine(App.Home, n); internal static bool Has(string n) => File.Exists(F(n)); internal static void Set(string n, bool on) { if (on) File.WriteAllText(F(n), ""); else File.Delete(F(n)); }

    void Place() { try { var v = File.ReadAllText(F("window")).Split(' ').Select(int.Parse).ToArray(); AppWindow.Resize(new(Math.Clamp(v[0], 760, 16000), Math.Clamp(v[1], 520, 16000))); if (v[2] == 1) ((OverlappedPresenter)AppWindow.Presenter).Maximize(); } catch { AppWindow.Resize(new(1320, 860)); } }
    void Keep() { try { bool max = AppWindow.Presenter is OverlappedPresenter { State: OverlappedPresenterState.Maximized }; var z = AppWindow.Size; if (!max || !Has("window")) File.WriteAllText(F("window"), $"{z.Width} {z.Height} {(max ? 1 : 0)}"); else { var o = File.ReadAllText(F("window")).Split(' '); File.WriteAllText(F("window"), $"{o[0]} {o[1]} 1"); } } catch { } }
    /// <summary>The search box in the title bar can be clicked; the rest of the bar moves the window.</summary>
    void Grip(FrameworkElement top) { try { double k = root.XamlRoot?.RasterizationScale ?? 1; var p = find.TransformToVisual(null).TransformPoint(new()); var src = Microsoft.UI.Input.InputNonClientPointerSource.GetForWindowId(AppWindow.Id); src.SetRegionRects(Microsoft.UI.Input.NonClientRegionKind.Passthrough, new[] { new Windows.Graphics.RectInt32((int)(p.X * k), (int)(p.Y * k), (int)(find.ActualWidth * k), (int)(find.ActualHeight * k)) }); } catch { } }
    internal void Front() { AppWindow.Show(); if (AppWindow.Presenter is OverlappedPresenter { State: OverlappedPresenterState.Minimized } p) p.Restore(); Activate(); }
    /// <summary>Closed, but still here: no microphone, no stream, only the lines to the friends.</summary>
    void Rest() { if (call.Inside) call.Leave(); Keep(); AppWindow.Hide(); Tidy(); if (!Has("told-about-staying")) { Set("told-about-staying", true); tray?.Say(T("Alcove is still here"), T("Messages arrive although the window is closed. Ctrl+Q quits completely, and you can change it in the settings")); } }
    /// <summary>Hidden for a while: what the window needed goes back to Windows. It comes back by itself when you open it.</summary>
    async void Tidy() { await System.Threading.Tasks.Task.Delay(2000); if (AppWindow.IsVisible) return; GC.Collect(2, GCCollectionMode.Aggressive, true, true); SetProcessWorkingSetSize(System.Diagnostics.Process.GetCurrentProcess().Handle, -1, -1); }
    [System.Runtime.InteropServices.DllImport("kernel32.dll")] static extern bool SetProcessWorkingSetSize(IntPtr p, nint min, nint max);
    /// <summary>Another language: goes away, and opens again as soon as it has gone.</summary>
    internal bool Speak(int i)
    {
        if (call.Inside) { Shut(); Wrong("You are in a call. Change it when you have left it"); return false; }
        try { W.Chosen = W.Langs[i].Id; var p = new System.Diagnostics.ProcessStartInfo(Environment.ProcessPath) { UseShellExecute = false }; p.ArgumentList.Add("--again"); p.ArgumentList.Add(Environment.ProcessId.ToString()); System.Diagnostics.Process.Start(p); } catch (Exception x) { Wrong(x.Message); return false; }
        QuitAll(); return true;
    }
    internal void QuitAll() { leaving = true; Close(); if (!AppWindow.IsVisible) { Keep(); call.Quit(); Engine.Stop(); tray?.Dispose(); Environment.Exit(0); } }
    internal void Wrong(string e) { bar.Title = T("Something is wrong"); bar.Message = T(e); bar.IsOpen = true; }
    /// <summary>Good news, that goes away by itself.</summary>
    async void Note(string s) { note.Message = s; note.IsOpen = true; await System.Threading.Tasks.Task.Delay(6000); if (note.Message == s) note.IsOpen = false; }
    readonly InfoBar note = new() { IsClosable = true, Severity = InfoBarSeverity.Success, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Bottom, Margin = new Thickness(18, 0, 18, 84) };
    internal string WrongNow => bar.IsOpen ? bar.Message : "";
    /// <summary>The notification says who, never what: it may show on a locked screen.</summary>
    internal void Notify(string who, string what) => tray?.Say(NameOf(who), T(what));
    void Found(Hit h) { find.Text = ""; find.ItemsSource = null; if (h.Room != at && h.Room != int.MaxValue) Go(h.Room); DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () => chat.To(h.Id)); }

    internal void Go(int r)
    {
        int c = r < Rooms.Length ? r : -1, d = r - Rooms.Length; if (d < 0) d = -1; if (d >= Mates.Count) return; if (d < 0) dms.SelectedIndex = -1; else chans.SelectedIndex = -1; if (chans.SelectedIndex != c) { chans.SelectedIndex = c; return; } if (dms.SelectedIndex != d) { dms.SelectedIndex = d; return; }
        if (at != r) call.Tone("channel"); at = r; Dot(r).Opacity = 0; roomName.Text = chat.Title(r); chat.Go(r);
    }
    Microsoft.UI.Xaml.Shapes.Ellipse Dot(int r) => r < Rooms.Length ? news[r] : Mates[r - Rooms.Length].DmDot;
    /// <summary>Opens what is only between me and one of them.</summary>
    internal void WriteTo(string who) { int i = Mates.FindIndex(m => m.Who == who); if (i < 0) return; Mates[i].Opened = true; people.Hide(); Privates(); Go(Rooms.Length + i); }
    void Privates() { bool any = false; foreach (var m in Mates) { bool on = !m.Gone && (m.Opened || chat.PrivateWith(m.Who)); m.Dm.Visibility = on ? Visibility.Visible : Visibility.Collapsed; m.DmName.Text = m.DmFace.Name_ = m.Name_; any |= on; } dmHead.Visibility = dms.Visibility = any ? Visibility.Visible : Visibility.Collapsed; }
    /// <summary>What a right click on somebody offers.</summary>
    internal void PersonMenu(string who, FrameworkElement at)
    {
        var m = Of(who); if (m == null || m.Gone) return; var i = new MenuFlyoutItem { Text = T(m.CanPrivate ? "Send a private message" : "They need the newest Alcove for this"), Icon = Icon("\uE715"), IsEnabled = m.CanPrivate }; i.Click += (s, e) => WriteTo(who); new MenuFlyout { Items = { i } }.ShowAt(at);
    }
    /// <summary>The small dot, and who is here.</summary>
    void Look() { var all = Here.ToList(); int on = all.Count(m => m.Online); dot.Fill = on == 0 ? Amber : Green; state.Text = on == 0 ? T(all.FirstOrDefault()?.Step ?? "Looking") : all.Count == 1 ? T("Connected") : T("{} here", (on + 1).ToString()); foreach (var m in Mates) m.Draw(); }
    /// <summary>Everything that depends on who is in the room.</summary>
    void Whole()
    {
        var all = Here.ToList(); bool has = all.Count > 0, compared = all.All(m => m.Compared); friendName.Text = has ? string.Join(", ", all.Select(m => m.Name_)) : "Alcove"; ToolTipService.SetToolTip(friendName, all.Count > 1 ? friendName.Text : null); mate.Content = all.Count > 1 ? (all.Count + 1).ToString() : has ? System.Globalization.StringInfo.GetNextTextElement(all[0].Name_).ToUpper() : "?"; mate.Visibility = side.Visibility = talkPart.Visibility = has ? Visibility.Visible : Visibility.Collapsed; empty.Visibility = has ? Visibility.Collapsed : Visibility.Visible; find.Visibility = mate.Visibility; railCog.Visibility = empty.Visibility;
        meName.Text = myName.Text = Me_; meFace.Name_ = myFace.Name_ = Me_; call.Names(); lockText.Text = T(compared ? "Encrypted" : "Compare the number"); lockB.Background = B(compared ? 0x184ADE80u : 0x22F0B64Au); lockB.Foreground = B(compared ? 0xFF93EFB4u : 0xFFF6CE84u); Tip(lockB, T(compared ? "Nobody else can read this" : "Encrypted. Compare the number once to be sure that nobody sits in between"));
        waitNote.Visibility = waiting != null ? Visibility.Visible : Visibility.Collapsed; waitRing.IsActive = waiting != null && active; begin.Content = T(waiting switch { null => "Add a friend", true => "Show the code", _ => "Show" }); if (at >= Rooms.Length && (at - Rooms.Length >= Mates.Count || Mates[at - Rooms.Length].Gone)) Go(0); roomName.Text = chat.Title(at); Privates();
        Look(); chat.Names();
    }
    void Color_(int i) { Tint(C(Colors_[Math.Clamp(i, 0, 4)].Item2)); root.RequestedTheme = ElementTheme.Light; root.RequestedTheme = ElementTheme.Dark; }

    // ---------------- what the engine has to tell
    static string S(JsonElement e, string k) => e.TryGetProperty(k, out var v) && v.ValueKind == JsonValueKind.String ? v.GetString() : null;
    void Hear(JsonElement e, byte[] data)
    {
        switch (S(e, "is"))
        {
            case "ready":
                { me = S(e, "name") ?? ""; keyring = e.GetProperty("keyring").GetBoolean(); foreach (var f in e.GetProperty("friends").EnumerateArray()) Read(f); var c = e.GetProperty("code"); if (c.ValueKind == JsonValueKind.Object) { waiting = c.GetProperty("made").GetBoolean(); code = waiting == true ? S(c, "text") : ""; } Color_(e.GetProperty("color").GetInt32()); Whole(); call.Draw(); chat.Start(e.GetProperty("msgs").EnumerateArray().Select(Msg.Read).ToList()); ready = true; break; }
            case "broken": Wrong(S(e, "text")); break;
            case "code": waiting = true; code = S(e, "text"); Whole(); if (sheet != null) MeetPage("code"); break;
            case "dot": { var s = S(e, "step"); var m = Of(S(e, "who")); if (m != null) { m.Step = s switch { "starting" => "Starting", "blind" => "Looking (is the internet on?)", "knocking" => "Connecting", "connected" => "Connected", _ => "Looking" }; Look(); } else if (step != null) step.Text = s == "knocking" ? T("Found! Connecting") : T("Waiting for your friend"); break; }
            case "away": { var m = Of(S(e, "who")); if (m == null) break; m.Online = false; m.Step = "Looking"; chat.Writing(m.Who, false); call.Away(m); Look(); break; }
            // somebody I have not heard of can only have come with my code
            case "friend": { bool fresh = Of(S(e, "who")) == null; var m = Read(e.GetProperty("person")); m.Online = true; if (fresh) waiting = null; Whole(); call.Draw(); if (fresh) Ask(m.Who); break; }
            case "came": { bool fresh = Of(S(e, "who")) == null; var m = Read(e.GetProperty("person")); Whole(); call.Draw(); if (fresh) Note(T("{} let {} in").ReplaceFirst("{}", NameOf(S(e, "by"))).ReplaceFirst("{}", m.Name_)); break; }
            case "used": waiting = null; code = ""; Whole(); break;
            case "full": waiting = null; Whole(); if (sheet != null && pages != null) MeetPage("full"); else Wrong("The room is full. There is room for eight."); break;
            case "changed": { var m = e.GetProperty("msg"); var x = m.ValueKind == JsonValueKind.Object ? Msg.Read(m) : null; int? r = chat.Changed(S(e, "what"), S(e, "id"), S(e, "emoji"), x); if (r is int i && i < Rooms.Length + Mates.Count) Dot(i).Opacity = 1; if (x?.With != null) Privates(); if (S(e, "what") == "new" && x is { Mine: false }) { chat.Writing(x.Who, false); if (!active) Notify(x.Who, "New message"); call.Tone("message"); } else if (S(e, "what") == "new" && x is { Mine: true }) call.Tone("send"); break; }
            case "delivered": chat.Delivered(e.GetProperty("n").GetInt64()); break;
            case "typing": chat.Writing(S(e, "who"), e.GetProperty("on").GetBoolean()); break;
            case "seen": seen = S(e, "text"); if (seenText != null) seenText.Text = seen ?? "–"; break;
            case "file": chat.File_(S(e, "hash"), data ?? Array.Empty<byte>()); break;
            case "peek": call.Show.Peek(e.GetProperty("w").GetInt32(), e.GetProperty("h").GetInt32(), data); break;
            case "toobig": chat.TooBig(); break;
            case "canprivate": if (Of(S(e, "who")) is Mate cm) cm.CanPrivate = true; break; case "reached": chat.Reached(S(e, "who"), e.GetProperty("nr").GetInt64()); break;
            case "look": { var x = S(e, "who"); Face.Look(x ?? "me", data); if (x == null) { looks_ = data != null; if (noLook != null) noLook.Visibility = looks_ ? Visibility.Visible : Visibility.Collapsed; } break; }
            case "playing": Of(S(e, "who"))?.Plays(S(e, "name"), data); break;
            case "wantpeek": call.Show.Send(S(e, "who")); break;
            case "peeked": Of(S(e, "who"))?.Peeked(data); break;
            default: call.Hear(S(e, "is"), e); break;
        }
    }
    internal bool ready; string seen; TextBlock seenText, step;

    // ---------------- sheets
    ContentDialog sheet; Grid pages; TextBox nameBox, paste; TextBlock wrongCode;
    async void Open(ContentDialog d) { if (sheet != null) { sheet.Hide(); await System.Threading.Tasks.Task.Delay(120); } sheet = d; d.XamlRoot = root.XamlRoot; d.RequestedTheme = ElementTheme.Dark; d.FlowDirection = W.Way; try { await d.ShowAsync(); } catch { } if (sheet == d) { sheet = null; step = null; seenText = null; call.Trial(false); } }
    internal void Shut() => sheet?.Hide();
    void AddFriend() { pages = new Grid { Width = 420 }; var d = new ContentDialog { Title = T("Add a friend"), Content = pages, CloseButtonText = T("Close") }; MeetPage(waiting != null ? "code" : Here.Count() >= 7 ? "full" : Here.Any() ? "more" : "start"); Open(d); }
    TextBlock Para(string s) { var t = Text(T(s), 14, false, Quiet); t.TextWrapping = TextWrapping.Wrap; return t; }
    bool Named() { var n = nameBox.Text.Trim(); if (n == "") { nameBox.Focus(FocusState.Keyboard); return false; } Rename(n); return true; }
    void MeetPage(string p)
    {
        if (pages == null) return; pages.Children.Clear(); StackPanel c = null;
        if (p == "start") { nameBox = new TextBox { PlaceholderText = T("Your name"), Text = me, MaxLength = 32 }; var g = Cols(Star, Px(10), Star); g.Children.Add(Word(T("Make a code"), () => { if (Named()) Engine.Do("invite"); }, true)); g.Children.Add(Word(T("I have a code"), () => { if (Named()) MeetPage("paste"); }).At(2)); c = Col(14, Para("What should the others call you?"), nameBox, Para("One of you makes a code and sends it to the other. You only need it once."), g); }
        if (p == "paste") { paste = new TextBox { PlaceholderText = "alcove-…" }; wrongCode = Text("", 13, false, B(0xFFFF9AA2)); wrongCode.TextWrapping = TextWrapping.Wrap; paste.KeyDown += (s, e) => { if (e.Key == VirtualKey.Enter) Join(); }; c = Col(14, Para("Paste the code you got"), paste, wrongCode, Word(T("Connect"), Join, true)); }
        if (p == "code")
        {
            step = Text(T("Waiting for your friend"), 14, true); var w = Cols(Auto, Star, Auto); w.Children.Add(new ProgressRing { Width = 20, Height = 20, IsActive = true }); w.Children.Add(step.At(1).Pad(12)); w.Children.Add(new Button { Content = T("Cancel the code") }.At(2)); ((Button)w.Children[2]).Click += (s, e) => { waiting = null; code = ""; Engine.Do("stop"); Whole(); MeetPage(Here.Any() ? "more" : "start"); }; c = Col(16);
            if (code != "") { var k = Text(code, 15); k.FontFamily = new FontFamily("Cascadia Mono, Consolas"); k.TextWrapping = TextWrapping.WrapWholeWords; k.IsTextSelectionEnabled = true; var g = Cols(Star, Auto); g.Children.Add(k); Button cp = null; cp = Press("\uE8C8", T("Copy"), async () => { var q = new Windows.ApplicationModel.DataTransfer.DataPackage(); q.SetText(code); Windows.ApplicationModel.DataTransfer.Clipboard.SetContent(q); ((FontIcon)cp.Content).Glyph = "\uE73E"; await System.Threading.Tasks.Task.Delay(1400); ((FontIcon)cp.Content).Glyph = "\uE8C8"; }); g.Children.Add(cp.At(1).Pad(10)); c.Children.Add(new Border { Child = g, Padding = new Thickness(14), CornerRadius = new CornerRadius(7), Background = B(0x14FFFFFF) }); c.Children.Add(Para("Send the code to your friend, and only to your friend. The code works until you have found each other, also if you close Alcove in between.")); }
            else c.Children.Add(Para("Looking for the one who made the code. Your friend has to have Alcove open too.")); c.Children.Add(w);
        }
        if (p == "more") c = Col(14, Para("Everybody in the room meets the new one, and can see their address. The new one sees only what is written from now on."), Word(T("Make a code"), () => Engine.Do("invite"), true));
        if (p == "full") c = Col(14, Para("The room is full. There is room for eight."));
        pages.Children.Add(c); c.Loaded += (s, e) => { Arrive(c, 10, 1); if (p == "paste") paste.Focus(FocusState.Programmatic); };
    }
    internal void Join() { var s = paste.Text.Trim(); if (!Engine.IsCode(s)) { wrongCode.Text = T("That is not a whole code. Copy all of it and try again."); return; } JoinWith(s); }
    internal void JoinWith(string s) { Engine.Do("join", ("text", s)); waiting = false; code = ""; Whole(); MeetPage("code"); }
    internal void Rename(string n) { n = n.Trim(); if (n == "" || n == me) return; me = n; Engine.Do("name", ("text", n)); Whole(); }
    /// <summary>The page about one of them: the number to compare, and how to part.</summary>
    void Ask(string who)
    {
        var m = Of(who); if (m == null) return; people.Hide(); asking = who; if (m.Gone) { var t = Text(T("You have removed {}. What was said is still there. If you let them in again, they do not see what they missed.", m.Name_), 14, false, Quiet); t.TextWrapping = TextWrapping.Wrap; var g = new ContentDialog { Title = m.Name_, PrimaryButtonText = T("Let in again"), CloseButtonText = T("Close"), DefaultButton = ContentDialogButton.Primary, Content = t }; g.PrimaryButtonClick += (s, e) => Back(m); Open(g); return; }
        var n = Text(m.Number, 26, true); n.HorizontalAlignment = HorizontalAlignment.Center; n.FontFamily = new FontFamily("Cascadia Mono, Consolas"); var about = Text(T("Read it out to {}, for example in a call. It has to be the same on both sides.", m.Name_), 14, false, Quiet); about.TextWrapping = TextWrapping.Wrap; var r = new Button { Content = T("Remove"), Foreground = B(0xFFFF9AA2) }; bool sure = false; r.Click += (s, e) => { if (!sure) { sure = true; r.Content = T("Really? Only you stop seeing them"); return; } Remove(m); };
        var d = new ContentDialog { Title = m.Name_, PrimaryButtonText = T("It is the same"), CloseButtonText = T("Later"), DefaultButton = ContentDialogButton.Primary, Content = Col(16, Text(T("Compare this number"), 14, true), new Border { Child = n, Padding = new Thickness(18), CornerRadius = new CornerRadius(8), Background = B(0x14FFFFFF) }, about, Para("If it is different, somebody sits in between. Remove them and start again."), r) }; d.PrimaryButtonClick += (s, e) => Same(); Open(d);
    }
    string asking; internal void Ask_(string name) { if (Named_(name) is Mate m) Ask(m.Who); }
    internal void Remove(Mate m) { Engine.Do("forget", ("who", m.Who)); m.Gone = true; m.Online = false; call.Away(m); Shut(); Whole(); }
    internal void Back(Mate m) { if (Here.Count() >= 7) { Wrong("The room is full. There is room for eight."); return; } m.Gone = false; Engine.Do("back", ("who", m.Who)); Whole(); }
    internal void Same() { var m = Of(asking); if (m != null) { m.Compared = true; Engine.Do("compared", ("who", m.Who), ("on", true)); } Whole(); Shut(); }

    internal void StreamSheet(ComboBox h, ComboBox f, ComboBox s, Action go) { var d = new ContentDialog { Title = T("Stream"), PrimaryButtonText = T("Choose what to show"), CloseButtonText = T("Close"), DefaultButton = ContentDialogButton.Primary, Content = Col(6, Para("You choose a screen or a window in the next step. Nothing is sent until somebody watches.").Pad(0, 0, 0, 8), Choice(T("Quality"), T("Higher is sharper, and needs faster internet"), h), Choice(T("Movement"), T("60 for games, 30 is enough for text"), f), Choice(T("Sound"), T("The voices of the others are never sent back"), s)) }; d.PrimaryButtonClick += (a, b) => DispatcherQueue.TryEnqueue(() => go()); Open(d); }
    /// <summary>Full screen: everything around the stream folds away.</summary>
    internal void Fold(bool on)
    {
        var v = on ? Visibility.Collapsed : Visibility.Visible; top.Visibility = railG.Visibility = side.Visibility = headbar.Visibility = chat.All.Visibility = v; root.RowDefinitions[0].Height = on ? Px(0) : Px(46); talk.RowDefinitions[2].Height = on ? Star : Auto; talk.RowDefinitions[3].Height = on ? Px(0) : Star; bar.Visibility = v; renew.Bar.Visibility = !on && renew.Bar.IsOpen ? Visibility.Visible : Visibility.Collapsed; sheetB.BorderThickness = on ? new Thickness(0) : new Thickness(1, 1, 0, 0); sheetB.CornerRadius = new CornerRadius(on ? 0 : 9, 0, 0, 0); AppWindow.SetPresenter(on ? AppWindowPresenterKind.FullScreen : AppWindowPresenterKind.Overlapped);
    }
    readonly Border sheetB; readonly Grid top, railG, headbar, talk;
    Border Choice(string title, string sub, FrameworkElement right) { var g = Cols(Star, Auto); var s = Text(sub, 12.5, false, Quiet); s.TextWrapping = TextWrapping.Wrap; g.Children.Add(sub == "" ? Text(title) : Col(2, Text(title), s)); right.VerticalAlignment = VerticalAlignment.Center; g.Children.Add(right.At(1).Pad(16)); return new Border { Child = g, Padding = new Thickness(16, 12, 14, 12), CornerRadius = new CornerRadius(7), Background = B(0x0DFFFFFF), BorderBrush = B(0x10FFFFFF), BorderThickness = new Thickness(1) }; }
    static ToggleSwitch Switch(bool on, Action<bool> f) { var t = new ToggleSwitch { IsOn = on, OnContent = "", OffContent = "", MinWidth = 0, Width = 44 }; t.Toggled += (s, e) => f(t.IsOn); return t; }
    bool looks_;
    internal string FilmAt => at + " " + roomName.Text; internal void FilmMenu(string n) { var m = Named_(n); m.FilmVolume(); }
    internal void FilmPeople() => people.ShowAt(friendName);
    async void PickLook()
    {
        var p = new Windows.Storage.Pickers.FileOpenPicker { SuggestedStartLocation = Windows.Storage.Pickers.PickerLocationId.PicturesLibrary, ViewMode = Windows.Storage.Pickers.PickerViewMode.Thumbnail }; foreach (var x in new[] { ".jpg", ".jpeg", ".png", ".webp", ".gif", ".bmp", ".heic", ".tif", ".tiff" }) p.FileTypeFilter.Add(x);
        WinRT.Interop.InitializeWithWindow.Initialize(p, WinRT.Interop.WindowNative.GetWindowHandle(this)); if (await p.PickSingleFileAsync() is Windows.Storage.StorageFile f) await WearLook(f);
    }
    /// <summary>A small square picture from the middle of the file, turned the way it was taken.</summary>
    internal async System.Threading.Tasks.Task WearLook(Windows.Storage.StorageFile f)
    {
        try
        {
            using var s = await f.OpenReadAsync(); var d = await Windows.Graphics.Imaging.BitmapDecoder.CreateAsync(s); uint least = Math.Min(d.PixelWidth, d.PixelHeight); double k = Math.Min(1, 256.0 / least); uint w = Math.Max(1, (uint)Math.Round(d.PixelWidth * k)), h = Math.Max(1, (uint)Math.Round(d.PixelHeight * k)), n = Math.Min(w, h); bool turned = d.OrientedPixelWidth != d.PixelWidth; var (ow, oh) = turned ? (h, w) : (w, h);
            var t = new Windows.Graphics.Imaging.BitmapTransform { ScaledWidth = w, ScaledHeight = h, InterpolationMode = Windows.Graphics.Imaging.BitmapInterpolationMode.Fant };
            var all = (await d.GetPixelDataAsync(Windows.Graphics.Imaging.BitmapPixelFormat.Bgra8, Windows.Graphics.Imaging.BitmapAlphaMode.Straight, t, Windows.Graphics.Imaging.ExifOrientationMode.RespectExifOrientation, Windows.Graphics.Imaging.ColorManagementMode.ColorManageToSRgb)).DetachPixelData();
            var px = new byte[n * n * 4]; uint x0 = (ow - n) / 2, y0 = (oh - n) / 2; for (uint y = 0; y < n; y++) for (uint x = 0; x < n; x++) { uint i = ((y + y0) * ow + x + x0) * 4, o = (y * n + x) * 4; int a = all[i + 3]; for (uint c = 0; c < 3; c++) px[o + c] = (byte)((all[i + c] * a + 255 * (255 - a)) / 255); px[o + 3] = 255; }
            foreach (var q in new[] { .88, .7, .5 })
            {
                using var to = new Windows.Storage.Streams.InMemoryRandomAccessStream(); var e = await Windows.Graphics.Imaging.BitmapEncoder.CreateAsync(Windows.Graphics.Imaging.BitmapEncoder.JpegEncoderId, to, new Windows.Graphics.Imaging.BitmapPropertySet { ["ImageQuality"] = new Windows.Graphics.Imaging.BitmapTypedValue((float)q, Windows.Foundation.PropertyType.Single) });
                e.SetPixelData(Windows.Graphics.Imaging.BitmapPixelFormat.Bgra8, Windows.Graphics.Imaging.BitmapAlphaMode.Ignore, n, n, 96, 96, px); await e.FlushAsync(); if (to.Size > 48 << 10) continue;
                var b = new byte[to.Size]; using var r = new Windows.Storage.Streams.DataReader(to.GetInputStreamAt(0)); await r.LoadAsync((uint)to.Size); r.ReadBytes(b); Engine.Do(b, "wear"); return;
            }
        }
        catch { }
        Wrong("That picture cannot be opened");
    }
    internal void Settings()
    {
        var c = Col(6); void Part(string s) => c.Children.Add(Text(T(s), 13, true, Quiet).Pad(4, 14, 0, 4)); void Add(string a, string b, FrameworkElement r) => c.Children.Add(Choice(T(a), b == "" ? "" : T(b), r));
        Part("You"); var n = new TextBox { Text = me, MaxLength = 32, Width = 190 }; n.LostFocus += (s, e) => Rename(n.Text); n.KeyDown += (s, e) => { if (e.Key == VirtualKey.Enter) Rename(n.Text); }; Add("Your name", "What the others see", n);
        noLook = Press("\uE74D", T("Remove"), () => Engine.Do("wear"), 36, 32); noLook.Visibility = looks_ ? Visibility.Visible : Visibility.Collapsed; Add("Your picture", "What the others see beside your name", Row(10, noLook, Word(T("Choose"), PickLook), new Face(40, Kit.Me) { Who = "me", Name_ = Me_ }));
        var cs = Row(8); for (int i = 0; i < Colors_.Length; i++) { int k = i; var b = new Button { Width = 26, Height = 26, CornerRadius = new CornerRadius(13), Padding = new Thickness(0), Background = B(Colors_[i].Item2) }; Tip(b, T(Colors_[i].Item1)); b.Click += (s, e) => { Color_(k); Engine.Do("color", ("n", k)); }; cs.Children.Add(b); } Add("Colour", "For buttons and what is chosen", cs);
        Part("Sound"); var (mics, outs) = (call.Devices(true), call.Devices(false)); ComboBox Dev(bool mic, List<(string Id, string Name)> l) { var b = new ComboBox { Width = 230 }; b.Items.Add(T("Same as the system")); foreach (var x in l) b.Items.Add(x.Name); b.SelectedIndex = l.FindIndex(x => x.Id == call.Chosen(mic)) + 1; b.SelectionChanged += (s, e) => call.Choose(mic, b.SelectedIndex <= 0 ? "" : l[b.SelectedIndex - 1].Id); return b; }
        Add("Microphone", "What the others hear you through", Dev(true, mics)); Add("Speakers", "Where you hear the others", Dev(false, outs)); var level = new ProgressBar { Width = 110, Maximum = 1, Opacity = 0, OpacityTransition = new ScalarTransition() }; call.Level = level; var tr = new Microsoft.UI.Xaml.Controls.Primitives.ToggleButton { Content = T("Try") }; tr.Click += (s, e) => { bool on = tr.IsChecked == true; if (on && call.Inside) { tr.IsChecked = false; return; } call.Trial(on); tr.Content = T(on ? "Stop" : "Try"); level.Opacity = on ? 1 : 0; }; Add("Hear yourself", "Say something, and you hear it a second later. Nobody else does", Row(10, level, tr));
        Add("Clean up the microphone", "Takes away noise and echo. Turn it off if your voice sounds strange", Switch(!Has("microphone-as-it-is"), on => { Set("microphone-as-it-is", !on); call.Renew(); })); Add("Small sounds", "When somebody comes, goes, writes or goes live", Switch(!Has("no-small-sounds"), on => Set("no-small-sounds", !on)));
        Add("How the microphone works", "With push to talk you are only heard while you hold the key", call.Keys.HowTo()); Add("Mute key", "Turns the microphone off and on, also from inside a game", call.Keys.MuteKey());
        Add("Ringtone", "When somebody rings you", call.Ring.Choice());
        Part("Alcove"); var lang = new ComboBox { Width = 190 }; foreach (var l in W.Langs) lang.Items.Add(l.Id == "" ? T("Same as the system") : l.Name); int was = Array.FindIndex(W.Langs, l => l.Id == W.Chosen); lang.SelectedIndex = was; lang.SelectionChanged += (s, e) => { if (lang.SelectedIndex >= 0 && lang.SelectedIndex != was && !Speak(lang.SelectedIndex)) lang.SelectedIndex = was; }; Add("Language", "Alcove opens again in the new language", lang);
        Add("Stay when the window is closed", "So that messages arrive. A call always ends when you close the window", Switch(!Has("quit-with-the-window"), on => Set("quit-with-the-window", !on))); Add("Start with the computer", "Without opening the window", Switch(Tray.Autostart, on => Tray.Autostart = on)); var q = new Button { Content = T("Quit") }; q.Click += (s, e) => QuitAll(); Add("Quit Alcove", "Completely. You can also press Ctrl+Q", q);
        Add("Tell me about new versions", "Asks GitHub twice a day. GitHub sees your address, but nothing else about you", Switch(!Has("do-not-look-for-new"), on => Set("do-not-look-for-new", !on))); var said = Text(renew.Said, 12.5, false, Quiet); var look = new Button { Content = renew.Word, IsEnabled = renew.Free }; look.Click += (s, e) => renew.Press(); renew.Tell = (a, b, on) => { said.Text = a; look.Content = b; look.IsEnabled = on; }; c.Children.Add(Choice("Alcove " + Renew.Version, "", Row(12, said, look)));
        Part("Privacy"); seenText = Text(seen ?? "–"); seenText.IsTextSelectionEnabled = true; Add("Your address", "This is what everybody in the room can see. Turn on a VPN first if you want to hide it", seenText); FontIcon Yes() => Icon("\uE73E", 14, Green); Add("Your history", keyring ? "Encrypted. The key is in your system's keyring" : "Encrypted, but the key lies in a file, as there is no keyring here", Yes()); Add("Links", "Always only text. No previews, and nothing is contacted until you click", Yes());
        if (Mates.Count > 0) { var r = new Button { Content = T("Remove"), Foreground = B(0xFFFF9AA2) }; bool sure = false; r.Click += (s, e) => { if (!sure) { sure = true; r.Content = T("Really? The whole conversation is deleted"); return; } Forget(); }; Add("Empty the room", "Removes everybody and the whole conversation on this computer", r); }
        Open(new ContentDialog { Title = T("Settings"), CloseButtonText = T("Close"), Content = new ScrollViewer { Content = c.Pad(0, 0, 14), Width = 496, MaxHeight = 560 } });
    }
    internal void Forget() { if (call.Inside) call.Leave(); Engine.Do("forget"); Go(0); dms.Items.Clear(); Mates.Clear(); folks.Children.Clear(); call.Clear(); waiting = null; chat.Start(new()); Shut(); Whole(); }
    internal string Get(string what, string arg = "") => what switch { "code" => code, "number" => (Named_(arg) ?? Here.FirstOrDefault())?.Number ?? "", "online" => (arg == "" ? Here.Any(m => m.Online) : Named_(arg)?.Online == true) ? "true" : "false", "friend" => string.Join(",", Here.Select(m => m.Name)), "state" => state.Text + " | " + (seen ?? "-") + " | " + WrongNow, _ => "" };
}
