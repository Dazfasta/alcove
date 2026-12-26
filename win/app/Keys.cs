using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using Windows.System;
namespace Alcove;

/// <summary>Push to talk and the mute key, also while a game has the keyboard. Both are off until somebody turns them on.
/// Only the chosen keys are looked at, and only during a call; nothing is hooked into Windows.</summary>
sealed class Keys
{
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
    [DllImport("user32.dll")] static extern uint MapVirtualKeyW(uint code, uint kind);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetKeyNameTextW(int l, StringBuilder s, int n);
    readonly Call call; readonly DispatcherTimer clock = new() { Interval = TimeSpan.FromMilliseconds(15) }; int talk, mute; bool muteWas; DateTime until;
    public bool ToTalk { get; private set; } public bool MuteOn { get; private set; } public bool Held { get; private set; }
    /// <summary>Push to talk is on, and the key is not held.</summary>
    public bool Quiet => ToTalk && talk != 0 && !Held;
    public Keys(Call c) { call = c; (ToTalk, talk) = Read("push-to-talk"); (MuteOn, mute) = Read("mute-key"); clock.Tick += (s, e) => Look(); }
    static string F(string n) => Path.Combine(App.Home, n);
    static (bool, int) Read(string n) { try { var p = File.ReadAllText(F(n)).Split(' '); return (p[0] == "1", int.TryParse(p.Length > 1 ? p[1] : "", out var k) ? k : 0); } catch { return (false, 0); } }
    void Keep() { try { File.WriteAllText(F("push-to-talk"), (ToTalk ? "1 " : "0 ") + talk); File.WriteAllText(F("mute-key"), (MuteOn ? "1 " : "0 ") + mute); } catch { } Anew(); }
    /// <summary>The clock only runs when there is something to listen for.</summary>
    public void Anew() { Held = false; muteWas = true; var on = call.Inside && (ToTalk && talk != 0 || MuteOn && mute != 0); if (on) clock.Start(); else clock.Stop(); call.Gate(); }
    static bool Down(int k) => (GetAsyncKeyState(k) & 0x8000) != 0;
    void Look()
    {
        if (choosing) return;
        if (ToTalk && talk != 0) { if (Down(talk)) { until = DateTime.UtcNow.AddMilliseconds(200); Set(true); } else if (DateTime.UtcNow > until) Set(false); } // the end of the last word is still on its way
        if (MuteOn && mute != 0) { var d = Down(mute); if (d && !muteWas) call.PressMic(); muteWas = d; }
    }
    void Set(bool y) { if (Held == y) return; Held = y; call.Gate(); }
    public static string Name(int k)
    {
        if (k == 0) return W.T("Not chosen yet"); if (k is 4 or 5 or 6) return W.T("Mouse button {}", (k - 1).ToString());
        var ext = k is >= 0x21 and <= 0x2E || k is 0x6F or 0x90 or 0xA3 or 0xA5; var s = new StringBuilder(64); var l = (int)(MapVirtualKeyW((uint)k, 0) << 16) | (ext ? 1 << 24 : 0); return GetKeyNameTextW(l, s, 64) > 0 ? s.ToString() : ((VirtualKey)k).ToString();
    }
    bool choosing;
    /// <summary>A button that takes the next key or mouse button. Escape changes nothing.</summary>
    Button Choose(bool forTalk)
    {
        var b = new Button { Content = Name(forTalk ? talk : mute), MinWidth = 120, AllowFocusOnInteraction = false };
        b.Click += (s, e) =>
        {
            if (choosing) return; choosing = true; b.Content = W.T("Press a key or a mouse button"); var end = DateTime.UtcNow.AddSeconds(10); var t = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(15) }; var up = false;
            t.Tick += (x, y) =>
            {
                if (!b.IsLoaded) { t.Stop(); choosing = false; return; } // the settings were closed: the next key belongs to something else
                int got = 0; for (int k = 4; k < 0xFF && got == 0; k++) if (k is not (0x10 or 0x11 or 0x12) && Down(k)) got = k;
                if (!up) { up = got == 0; return; }
                if (got == 0 && DateTime.UtcNow < end) return; t.Stop(); choosing = false;
                if (got != 0 && got != 0x1B) { if (forTalk) talk = got; else mute = got; Keep(); } b.Content = Name(forTalk ? talk : mute);
            };
            t.Start();
        };
        return b;
    }
    /// <summary>For the settings: how the microphone works.</summary>
    public FrameworkElement HowTo()
    {
        var k = Choose(true); k.Visibility = ToTalk ? Visibility.Visible : Visibility.Collapsed; var c = new ComboBox { Width = 190 }; c.Items.Add(W.T("Always open")); c.Items.Add(W.T("Push to talk")); c.SelectedIndex = ToTalk ? 1 : 0;
        c.SelectionChanged += (s, e) => { ToTalk = c.SelectedIndex == 1; k.Visibility = ToTalk ? Visibility.Visible : Visibility.Collapsed; Keep(); }; return Kit.Row(8, k, c);
    }
    public FrameworkElement MuteKey()
    {
        var k = Choose(false); k.Visibility = MuteOn ? Visibility.Visible : Visibility.Collapsed; var t = new ToggleSwitch { IsOn = MuteOn, OnContent = "", OffContent = "", MinWidth = 0, Width = 44 };
        t.Toggled += (s, e) => { MuteOn = t.IsOn; k.Visibility = MuteOn ? Visibility.Visible : Visibility.Collapsed; Keep(); }; return Kit.Row(8, k, t);
    }
    /// <summary>For tests.</summary>
    public void Film(string what) { var p = what.Split(' '); if (p[0] == "talk") { ToTalk = p[1] == "1"; talk = int.Parse(p[2]); } else { MuteOn = p[1] == "1"; mute = int.Parse(p[2]); } Keep(); }
}
