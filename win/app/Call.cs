using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using static Alcove.Kit;
using static Alcove.W;
namespace Alcove;

/// <summary>The lounge: voice, the soundboard, listening together. The sound itself is made by the engine.</summary>
class Call
{
    readonly Main win; public readonly StackPanel Lounge = new(), Card = new() { Visibility = Visibility.Collapsed }; public readonly Border GameBox; readonly Image gameIcon = new() { Width = 32, Height = 32 }; readonly FontIcon gameGlyph = Icon("\uE7FC", 22); readonly TextBlock gameName = Text("", 14, true); readonly Button gameGo; readonly DispatcherTimer looking = new() { Interval = TimeSpan.FromSeconds(5) }; Games.Game game; string said; byte[] gamePicture = Array.Empty<byte>(); public readonly Stage Show; public readonly Hush Hush; public readonly Ring Ring; public readonly Keys Keys;
    readonly Grid mySound = NoSound(); readonly Button join; readonly Grid mine; readonly StackPanel voices = new(); readonly Face myFace = new(26, Kit.Me) { Who = "me" }; readonly TextBlock myName = Text(""), under = Text("", 12.5, false, Quiet), songText = Text("", 13, true); readonly Border myLive = Stage.Live(); readonly FontIcon myMute = Icon("\uF781", 14, Red); readonly Button mic, ears, board, music, cast, songStop; readonly Slider songVolume; readonly StackPanel song;
    bool muted, deaf, program; string playing, pad; readonly List<(string File, Button Button)> pads = new(); /* the sound of the board that plays, and the board's buttons */ DateTime broke; public bool Inside { get; private set; } public bool Wide => Show.Wide; public bool Watching => Show.Watching != null; public ProgressBar Level; bool trial;
    public Call(Main w)
    {
        win = w; gameGo = Press("\uE7F4", T("Stream this game"), () => Show.Game(game), 40, 36); gameGo.Style = Sty("AccentButtonStyle"); gameName.TextTrimming = TextTrimming.CharacterEllipsis; var pic = new Grid { Width = 32, Height = 32 }; pic.Children.Add(gameGlyph); pic.Children.Add(gameIcon); var gg = Cols(Auto, Star, Auto); gg.Children.Add(pic); gg.Children.Add(Col(0, gameName, Text(T("Playing now"), 12.5, false, Quiet)).At(1).Pad(11)); gg.Children.Add(gameGo.At(2)); GameBox = new Border { Child = gg, Padding = new Thickness(11, 9, 9, 9), Margin = new Thickness(0, 0, 0, 11), CornerRadius = new CornerRadius(8), Background = B(0x14FFFFFF), BorderBrush = B(0x18FFFFFF), BorderThickness = new Thickness(1), Visibility = Visibility.Collapsed }; looking.Tick += (s, e) => { if (win.AppWindow.IsVisible || Inside) Look(); }; looking.Start(); Hush = new Hush(this, () => { if (muted) Press_(mic); else win.Settings(); }); Ring = new Ring(w, this); Keys = new Keys(this); Show = new Stage(w, this); join = new Button { Style = Sty("SubtleButtonStyle"), Content = Row(12, Icon("\uE767", 16), Text(T("Lounge"))), HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Left, MinHeight = 38, Padding = new Thickness(13, 0, 13, 0) }; Tip(join, T("Join")); join.Click += (s, e) => { if (!Inside) Join(); };
        mine = Cols(Auto, Star, Auto); Tip(myLive, T("You are streaming")); mine.Children.Add(Row(6, myLive, myMute, mySound).At(2)); mySound.Margin = new Thickness(0, 0, 9, 0); mine.Padding = new Thickness(20, 6, 8, 6); mine.Children.Add(myFace); mine.Children.Add(myName.At(1).Pad(13)); mine.Visibility = Visibility.Collapsed; Lounge.Children.Add(join); Lounge.Children.Add(mine); Lounge.Children.Add(voices);
        var hang = Press("\uE778", T("Leave"), Leave, 40, 32); hang.Background = Red; var top = Cols(Star, Auto); top.Children.Add(Col(0, Text(T("In voice"), 14, true, B(0xFF7EEAA4)), under)); top.Children.Add(hang.At(1));
        mic = Press("\uE720", T("Mute"), () => { muted = !muted; Gate(); if (muted) myFace.Voice(0); Hush.Anew(); SayCall(); }); ears = Press("\uE7F6", T("Turn off all sound"), () => { deaf = !deaf; Engine.Do("deafen", ("on", deaf)); SayCall(); }); cast = Press("\uE7F4", T("Stream"), () => Show.Choose()); board = Press("\uF0E2", T("Soundboard"), () => { }); music = Press("\uE8D6", T("Listen together"), () => { }); board.Click += (s, e) => Board().ShowAt(board); music.Click += (s, e) => Music().ShowAt(music);
        var ctl = Cols(Star, Star, Star, Star, Star); ctl.ColumnSpacing = 5; int i = 0; foreach (var b in new[] { mic, ears, cast, board, music }) { b.Width = double.NaN; b.HorizontalAlignment = HorizontalAlignment.Stretch; ctl.Children.Add(b.At(i++)); }
        songStop = Bare("\uE71A", T("Stop"), () => { StopPlaying(); SayCall(); }, 30, 28); var sg = Cols(Auto, Star, Auto); sg.Children.Add(Icon("\uE8D6", 13, Quiet)); sg.Children.Add(songText.At(1).Pad(9)); sg.Children.Add(songStop.At(2)); songVolume = new Slider { Minimum = 0, Maximum = 150, Value = 70 }; songVolume.ValueChanged += (s, e) => Engine.Do("volume", ("which", "music"), ("v", e.NewValue / 100)); song = Col(0, sg, songVolume); song.Visibility = Visibility.Collapsed;
        Card.Children.Add(Col(12, Show.MineBox, top, ctl, song, new Border { Height = 1, Background = B(0x12FFFFFF) }).Pad(0, 0, 0, 11));
        Sound.Ended += () => win.DispatcherQueue.TryEnqueue(() => { playing = null; SayCall(); }); Sound.Broken += () => win.DispatcherQueue.TryEnqueue(() =>
        {
            // a headset was pulled out: the call goes on with what the computer has left
            if (Inside && DateTime.UtcNow - broke > TimeSpan.FromSeconds(5)) { broke = DateTime.UtcNow; Renew(); return; } bool was = trial; trial = false; if (Inside) Leave(); else if (was) { _ = Sound.TrialOff(); win.Shut(); } else return; win.Wrong("The microphone or the speakers cannot be opened");
        });
    }
    /// <summary>A game that runs: its picture, its name and one button. Looked for every five seconds.</summary>
    public async void Look()
    {
        var g = Games.Running(); if (g == game) return; game = g; if (g != null) { gamePicture = await Games.Picture(g.Exe); if (game != g) return; gameName.Text = g.Name; Tip(gameGo, T("Stream {}", g.Name)); gameIcon.Source = null; if (gamePicture.Length > 0) try { var s = new Windows.Storage.Streams.InMemoryRandomAccessStream(); using (var w = new Windows.Storage.Streams.DataWriter(s)) { w.WriteBytes(gamePicture); await w.StoreAsync(); w.DetachStream(); } s.Seek(0); var p = new Microsoft.UI.Xaml.Media.Imaging.BitmapImage(); await p.SetSourceAsync(s); gameIcon.Source = p; } catch { } gameGlyph.Visibility = gameIcon.Source == null ? Visibility.Visible : Visibility.Collapsed; }
        ShowGame(); SayPlaying();
    }
    public void ShowGame() { var on = game != null && !Show.Mine ? Visibility.Visible : Visibility.Collapsed; if (GameBox.Visibility == on) return; GameBox.Visibility = on; if (on == Visibility.Visible) Arrive(GameBox, 48); }
    /// <summary>The others in the lounge see what I play. Only while I am in it.</summary>
    void SayPlaying() { var name = Inside ? game?.Name : null; if (name == said) return; said = name; Engine.Do(name == null ? null : gamePicture, "playing", ("name", name)); }
    public string GameNow => (game?.Name ?? "none") + (GameBox.Visibility == Visibility.Visible ? " in" : " out"); public void FilmGame() => Show.Game(game);
    public void Names() { myName.Text = win.Me_; myFace.Name_ = win.Me_; }
    public void Add(Mate m) => voices.Children.Add(m.Talker); public void Clear() => voices.Children.Clear();
    /// <summary>How it goes on the line below "In voice".</summary>
    string Under() { if (Ring.Says is string r) return r; var all = win.Here.ToList(); var inside = all.Where(m => m.Inside).ToList(); if (all.Count == 1 && all[0].Online && all[0].Level == 1) return T("{} needs the newest Alcove for voice", all[0].Name_); if (inside.Count == 0) return all.Count == 1 ? T("Waiting for {}", all[0].Name_) : T("Waiting for the others"); return $"{T("Lounge")} · {inside.Max(m => m.Ping)} ms"; }
    static void See(UIElement e, bool on) { var v = on ? Visibility.Visible : Visibility.Collapsed; if (e.Visibility == v) return; e.Visibility = v; if (on) Arrive(e, 10); }
    public void Draw()
    {
        See(Card, Inside); See(mine, Inside); foreach (var m in win.Mates) m.Draw(); join.Background = Inside ? B(0x10FFFFFF) : B(0); under.Text = Under(); myLive.Visibility = Show.Mine ? Visibility.Visible : Visibility.Collapsed; myMute.Visibility = muted ? Visibility.Visible : Visibility.Collapsed; mySound.Visibility = deaf ? Visibility.Visible : Visibility.Collapsed; Hush.Look(Inside, muted); Ring.Draw(); ShowGame();
        void Off(Button b, bool off, string on_, string off_, string tip) { ((FontIcon)b.Content).Glyph = off ? off_ : on_; ((FontIcon)b.Content).Foreground = off ? Red : Res("TextFillColorPrimaryBrush"); Tip(b, T(tip)); } Off(mic, muted, "\uE720", "\uF781", muted ? "Unmute" : "Mute"); Off(ears, deaf, "\uE7F6", "\uE74F", deaf ? "Turn the sound on" : "Turn off all sound");
        DrawPads(); bool line = playing != null && Pad == null; var s = (line ? playing : null) ?? (Inside ? win.Here.Where(m => m.Inside).Select(m => m.Playing).FirstOrDefault(p => p != null) : null); See(song, s != null); songText.Text = s ?? ""; songStop.Visibility = line ? Visibility.Visible : Visibility.Collapsed; songVolume.Visibility = line ? Visibility.Collapsed : Visibility.Visible;
    }
    /// <summary>Whether the microphone goes out: not while it is off, nor while push to talk waits for its key.</summary>
    public void Gate() => Engine.Do("mute", ("on", muted || Keys.Quiet)); public void PressMic() => Press_(mic); /* for tests */ public string KeysNow => (Keys.Held ? "held" : "open hand") + (muted ? " off" : Keys.Quiet ? " quiet" : " heard");
    static void Press_(Button b) => ((Microsoft.UI.Xaml.Automation.Provider.IInvokeProvider)new Microsoft.UI.Xaml.Automation.Peers.ButtonAutomationPeer(b)).Invoke();
    public void CastLooks(bool on, bool can) { myLive.Visibility = on ? Visibility.Visible : Visibility.Collapsed; cast.IsEnabled = can; ((FontIcon)cast.Content).Foreground = on ? Red : Res("TextFillColorPrimaryBrush"); Tip(cast, T(on ? "Stop streaming" : can ? "Stream" : "Nobody here has an Alcove that can show a stream")); }
    public void SayCall() { Engine.Do("call", ("inside", Inside), ("muted", muted), ("deaf", deaf), ("music", playing)); SayPlaying(); Draw(); }
    static bool Clean => !Main.Has("microphone-as-it-is"); bool coming;
    public async void Join() => await JoinNow();
    public async System.Threading.Tasks.Task<bool> JoinNow() { if (Inside) return true; if (coming) return false; coming = true; Ring.Quiet(); win.Shut(); trial = false; bool ok = await Sound.Start(Chosen(true), Chosen(false), Clean); coming = false; if (!ok) { win.Wrong("The microphone or the speakers cannot be opened"); return false; } Inside = true; Keys.Anew(); Hush.Anew(); Tone("join"); SayCall(); Show.Draw(); return true; }
    public void Leave() { bool was = Inside; Ring.Ends(true); Inside = false; Keys.Anew(); Show.StopMine(); Show.Look(null); StopPlaying(); _ = Sound.Stop(); if (was) Tone("leave"); Inside = false; playing = null; myFace.Voice(0); foreach (var m in win.Mates) m.Voice(0); SayCall(); Show.Draw(); }
    /// <summary>What we listen to together ends, whatever it was.</summary>
    /// <summary>The sound of the board that is playing. Its own button is the stop button, so nothing under the lounge has to move.</summary>
    string Pad => playing != null && !program ? pad : null;
    public void PressPad(string f) { if (Pad == f) { StopPlaying(); SayCall(); } else Play(f, true); }
    void DrawPads() { foreach (var (f, b) in pads) { bool on = Pad == f; var n = Path.GetFileNameWithoutExtension(f); b.Content = on ? new FontIcon { Glyph = "\uE71A", FontSize = 14 } : Text(n, 13); b.Style = on ? (Style)Application.Current.Resources["AccentButtonStyle"] : null; Tip(b, n + "\n" + T(on ? "Stop" : "Right-click to remove")); } }
    public string PadsNow => string.Join(",", pads.Where(p => Pad == p.File).Select(p => Path.GetFileNameWithoutExtension(p.File))) + " " + board.TransformToVisual(null).TransformPoint(default).Y.ToString("0") + " " + song.Visibility;
    public void FilmBoard(string n) { if (n == "") Board().ShowAt(board); else PressPad(pads.First(p => Path.GetFileNameWithoutExtension(p.File) == n).File); }
    void StopPlaying() { Sound.StopSong(); Engine.Do("hearstop"); playing = null; }
    /// <summary>Other devices or settings in the middle of a call.</summary>
    public async void Renew() { if (!Inside) return; if (!await Sound.Start(Chosen(true), Chosen(false), Clean)) { Leave(); win.Wrong("The microphone or the speakers cannot be opened"); return; } Gate(); if (playing != null && !program) { playing = null; SayCall(); } }      // a program goes on by itself, a file has to be started again
    public void Away(Mate m) { Ring.Gone(m.Who); m.Inside = m.Muted = false; m.Playing = null; m.Voice(0); Show.Away(m); Draw(); }
    public void Quit() { Show.StopMine(); if (Inside) { Inside = false; Keys.Anew(); _ = Sound.Stop(); } }
    public async void Trial(bool on) { if (on == trial) return; trial = on; if (!on) { if (!Inside && !coming) await Sound.TrialOff(); return; } if (!await Sound.Trial(Chosen(true), Chosen(false), Clean, v => win.DispatcherQueue.TryEnqueue(() => { if (Level != null) Level.Value = v; }))) { trial = false; win.Shut(); win.Wrong("The microphone or the speakers cannot be opened"); } }
    public void Tone(string which) { if (!Main.Has("no-small-sounds")) Sound.Tone(which); }
    public void Full(bool on) => Show.Full(on);
    /// <summary>Listen together: a program that plays something now, or a file.</summary>
    Flyout Music()
    {
        var fly = new Flyout(); var c = Col(6, Text(T("Listen together"), 14, true)); c.Width = 270; List<(int, string)> all; try { all = JsonDocument.Parse(Engine.Ask("apps")).RootElement.EnumerateArray().Select(x => (x[0].GetInt32(), x[1].GetString())).ToList(); } catch { all = new(); } var q = Text(T(all.Count == 0 ? "Start some music first, for example in Spotify, and open this again. Or play a file." : "The others hear only what you choose here"), 12.5, false, Quiet); q.TextWrapping = TextWrapping.Wrap; c.Children.Add(q);
        foreach (var (pid, n) in all) { var b = Word(n, () => { fly.Hide(); PlayApp(pid, n); }); c.Children.Add(b); } c.Children.Add(Word(T("Play a file"), () => { fly.Hide(); Pick(); })); fly.Content = c; return fly;
    }
    public void PlayApp(int pid, string name) { StopPlaying(); Engine.Do("hear", ("pid", pid)); program = true; playing = name; SayCall(); }

    public List<(string Id, string Name)> Devices(bool mic) { try { return Sound.Devices(mic); } catch { return new(); } }
    static string[] Kept() { try { return File.ReadAllLines(Path.Combine(App.Home, "devices")); } catch { return new[] { "", "" }; } }
    public string Chosen(bool mic) => Kept().ElementAtOrDefault(mic ? 0 : 1) ?? "";
    public void Choose(bool mic, string id) { var k = new[] { Chosen(true), Chosen(false) }; if (k[mic ? 0 : 1] == id) return; k[mic ? 0 : 1] = id; File.WriteAllLines(Path.Combine(App.Home, "devices"), k); Renew(); if (trial) { Trial(false); Trial(true); } }

    /// <summary>The soundboard: a click and everybody hears it.</summary>
    Flyout Board()
    {
        var dir = Path.Combine(App.Home, "sounds"); Directory.CreateDirectory(dir); if (!File.Exists(Path.Combine(dir, ".made"))) { foreach (var f in Directory.GetFiles(Path.Combine(AppContext.BaseDirectory, "sounds"))) File.Copy(f, Path.Combine(dir, Path.GetFileName(f)), true); File.WriteAllText(Path.Combine(dir, ".made"), ""); }
        var g = new VariableSizedWrapGrid { Orientation = Orientation.Horizontal, MaximumRowsOrColumns = 3, ItemWidth = 118, ItemHeight = 42 }; var fly = new Flyout(); pads.Clear(); foreach (var f in Directory.GetFiles(dir).Where(f => !Path.GetFileName(f).StartsWith('.')).OrderBy(f => f.ToLower())) { var b = new Button { Width = 112, Height = 36, Padding = new Thickness(6, 0, 6, 0) }; pads.Add((f, b)); b.Click += (s, e) => PressPad(f); b.RightTapped += (s, e) => { if (Pad == f) PressPad(f); pads.RemoveAll(p => p.File == f); try { File.Delete(f); } catch { } g.Children.Remove(b); }; g.Children.Add(b); }
        DrawPads(); fly.Content = Col(10, Text(T("Soundboard"), 14, true), new ScrollViewer { Content = g, MaxHeight = 280 }, Word(T("Add a sound"), async () => { fly.Hide(); if (await Choose_() is string f) try { if (new FileInfo(f).Length > 8 << 20) win.Wrong("That sound is too big. 8 MB is the most."); else File.Copy(f, Path.Combine(dir, Path.GetFileName(f)), true); } catch (Exception x) { win.Wrong(x.Message); } })); return fly;
    }
    async System.Threading.Tasks.Task<string> Choose_() { var p = new Windows.Storage.Pickers.FileOpenPicker(); foreach (var x in new[] { ".mp3", ".wav", ".flac", ".m4a", ".aac", ".wma", ".ogg", ".opus" }) p.FileTypeFilter.Add(x); WinRT.Interop.InitializeWithWindow.Initialize(p, WinRT.Interop.WindowNative.GetWindowHandle(win)); return (await p.PickSingleFileAsync())?.Path; }
    async void Pick() { if (await Choose_() is string f) Play(f); }
    public async void Play(string f, bool board = false) { Engine.Do("hearstop"); if (!await Sound.Play(f)) { if (playing != null) { playing = null; SayCall(); } win.Wrong("That file cannot be played"); return; } program = false; pad = board ? f : null; playing = Path.GetFileNameWithoutExtension(f); SayCall(); }

    public double Heard, Tune, ShowHeard;
    public void Hear(string what, JsonElement e)
    {
        if (Show.Hear(what, e)) return; switch (what)
        {
            case "hearwrong": if (e.GetProperty("kind").GetInt32() == 1 && playing != null) { StopPlaying(); SayCall(); win.Wrong("That program cannot be heard"); } break;
            case "call": { var m = win.Of(e.GetProperty("who").GetString()); if (m == null) break; var c = e.GetProperty("call"); bool was = m.Inside; m.Inside = c.GetProperty("inside").GetBoolean(); m.Muted = c.GetProperty("muted").GetBoolean(); m.Deaf = c.GetProperty("deaf").GetBoolean(); m.Playing = c.GetProperty("music").GetString(); if (m.Inside) Ring.Less(m.Who); else Ring.Left(m.Who); if (m.Inside != was && m.Online) Tone(m.Inside ? "came" : "went"); if (!m.Inside) m.Voice(0); if (m.Inside && !was && !Inside && !win.active) win.Notify(m.Who, "Is in the lounge"); Draw(); break; }
            case "ring": Ring.Rung(e.GetProperty("who").GetString(), e.GetProperty("on").GetBoolean()); break;
            case "ping": { var m = win.Of(e.GetProperty("who").GetString()); if (m != null) { m.Ping = e.GetProperty("ms").GetInt32(); under.Text = Under(); } break; }
            case "level": { double v = e.GetProperty("v").GetDouble(); switch (e.GetProperty("who").GetString()) { case "mine": myFace.Voice(muted || Keys.Quiet ? 0 : v); break; case "theirs": Heard = Math.Max(v, Heard * .9); win.Of(e.GetProperty("from").GetString())?.Voice(v); break; case "music": Tune = Math.Max(v, Tune * .9); break; case "show": ShowHeard = Math.Max(v, ShowHeard * .9); break; } break; }
        }
    }
    public void FilmMute() => Press_(mic); public void FilmDeafen() => Press_(ears);
    public string Film(string l, Mate m) => l switch { "them" => $"{(m?.Inside == true ? "true" : "false")} {(m?.Muted == true ? "true" : "false")} {m?.Playing ?? ""}", "incall" => Inside ? "true" : "false", "music" => playing ?? "", "mylive" => myLive.Visibility == Visibility.Visible ? "true" : "false", _ => "" };
}
