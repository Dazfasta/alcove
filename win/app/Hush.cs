using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using System;
using static Alcove.Kit;
using static Alcove.W;
namespace Alcove;

/// <summary>A line on top while you sit in the lounge and nobody can hear you: the microphone is off, or nothing at all comes from it.</summary>
class Hush
{
    enum Why { None, Off, Dead }
    public readonly InfoBar All = new() { IsClosable = true, Severity = InfoBarSeverity.Warning, Margin = new Thickness(18, 10, 18, 0), Visibility = Visibility.Collapsed };
    readonly Call call; readonly Action act; readonly Button button = new(); readonly DispatcherTimer t = new() { Interval = TimeSpan.FromSeconds(1) }; Why says, closed; DateTime alive; bool inside, muted;
    public Hush(Call c, Action a) { call = c; act = a; button.Click += (s, e) => act(); All.ActionButton = button; All.CloseButtonClick += (s, e) => closed = says; All.Closed += (s, e) => { All.Visibility = Visibility.Collapsed; }; t.Tick += (s, e) => Look(inside, muted); }
    /// <summary>From the beginning: just sat down, or pressed the button.</summary>
    public void Anew() { alive = DateTime.UtcNow; closed = Why.None; Sound.Alive = false; }
    public void Look(bool inside, bool muted)
    {
        this.inside = inside; this.muted = muted; if (inside != t.IsEnabled) { if (inside) t.Start(); else t.Stop(); }
        // Windows takes noise away before we get the sound, and may leave nothing of a quiet room. So: once it has been heard in here, it works
        if (Sound.Alive && closed == Why.Dead) closed = Why.None; var why = !inside ? Why.None : muted ? Why.Off : !Sound.Alive && DateTime.UtcNow - alive > TimeSpan.FromSeconds(6) ? Why.Dead : Why.None;
        if (why != says && why != Why.None) { All.Message = T(why == Why.Off ? "Your microphone is off. Nobody hears you" : "Nothing is heard from your microphone. Is it plugged in, and switched on?"); button.Content = T(why == Why.Off ? "Turn on" : "Choose microphone"); }
        says = why; bool on = why != Why.None && closed != why; if (All.IsOpen == on && (All.Visibility == Visibility.Visible) == on) return; All.IsOpen = on; All.Visibility = on ? Visibility.Visible : Visibility.Collapsed; if (on) Arrive(All, -10);
    }
    /* for tests */ public string Now => All.IsOpen ? All.Message : ""; public void Act() => act(); public void Shut() { closed = says; All.IsOpen = false; }
}
