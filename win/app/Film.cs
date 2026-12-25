using Microsoft.UI.Xaml;
using System;
using System.IO;
using System.Linq;
namespace Alcove;
/// <summary>Drives the real window for tests, with the same words as on Linux: ALCOVE_FILM=folder, ALCOVE_ROLE=a or b.</summary>
static class Film
{
    public static void Run(Main w, string dir)
    {
        string me = Environment.GetEnvironmentVariable("ALCOVE_ROLE") ?? "a"; int n = 0; var t = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(60) }; t.Tick += (s, e) =>
        {
            string all; try { all = File.ReadAllText(Path.Combine(dir, me + ".do")); } catch { return; } if (!all.EndsWith('\n')) return; var L = all.Split('\n'); if (n >= L.Length - 1) return; var l = L[n++].TrimEnd('\r'); int i = l.IndexOf(' '); var (what, text) = i < 0 ? (l, "") : (l[..i], l[(i + 1)..]); string r = "";
            try
            {
                switch (what)
                {
                    case "name": w.Rename(text); break; case "make": Engine.Do("invite"); break; case "code" or "number" or "online" or "friend" or "state": r = w.Get(what, text); break; case "ask": w.Ask_(text); break; case "remove": w.Remove(w.Named_(text)); break; case "again": w.Back(w.Named_(text)); break; case "paste": w.JoinWith(text); break; case "same": w.Same(); break; case "add" or "have": break; case "forget": w.Forget(); break;
                    case "say": w.chat.FilmType(text); w.chat.Say(); break; case "type": w.chat.FilmType(text); break; case "text": r = w.chat.FilmText(); break; case "like": w.chat.FilmLike(text); break; case "edit": w.chat.FilmEdit(text); break; case "send": w.chat.SendFile(text); break; case "go": w.Go(int.Parse(text)); break; case "writes": r = w.chat.Writes ? "true" : "false"; break; case "heads": r = w.chat.Heads; break; case "shown": r = w.chat.Count.ToString(); break; case "many": for (int k = 0; k < int.Parse(text); k++) Engine.Do("say", ("room", 0), ("text", $"message nr {k} about something")); break; case "find": r = w.chat.Search(text).Count().ToString(); break;
                    case "join": w.call.Join(); break; case "mute": w.call.FilmMute(); break; case "ring": w.call.Ring.Press_(); break; case "rings": r = w.call.Ring.Now; break; case "answer": w.call.Ring.Answer(); break; case "decline": w.call.Ring.Decline(); break; case "under": r = w.call.Ring.Says ?? ""; break; case "peek": r = w.call.Show.PeekSize; break; case "board": w.call.FilmBoard(text); break; case "pads": r = w.call.PadsNow; break; case "tone": r = Sound.Tone(text) ? "true" : "false"; break; case "language": r = w.Speak(int.Parse(text)) ? "true" : "false"; break; case "title": r = W.T("Language"); break; case "ringtone": Ring.File_ = text; break; case "ringplays": r = Sound.OwnPlays ? "true" : "false"; break; case "hush": r = w.call.Hush.Now; break; case "hushact": w.call.Hush.Act(); break; case "hushshut": w.call.Hush.Shut(); break; case "pull": Sound.Pulled = text != "off"; break; case "leave": w.call.Leave(); break; case "them" or "incall" or "music" or "mylive": r = w.call.Film(what, w.Named_(text)); break; case "heard": r = w.call.Heard.ToString("0.00", System.Globalization.CultureInfo.InvariantCulture); w.call.Heard = 0; break; case "tune": r = w.call.Tune.ToString("0.00", System.Globalization.CultureInfo.InvariantCulture); w.call.Tune = 0; break; case "play": w.call.Play(text); break;
                    case "settings": w.Settings(); break; case "show": w.call.Show.Begin(IntPtr.Zero, 9999, 60, text != "quiet"); break; case "change": w.call.Show.FilmChange(); break; case "games": w.call.Look(); r = w.call.GameNow; break; case "playgame": w.call.FilmGame(); break; case "sub": r = w.Named_(text)?.PlaysNow ?? "?"; break; case "hoverlive": w.Named_(text)?.Card(); break; case "peeked": r = w.Named_(text)?.CardNow ?? "?"; break; case "watching": r = w.call.Show.Watching == null ? "-" : w.NameOf(w.call.Show.Watching); break; case "popout": w.call.Show.Pop(!w.call.Show.Popped); break; case "poppedout": r = w.call.Show.Popped ? "true" : "false"; break; case "shh": w.Named_(text)?.Quiet_(true); break; case "shhstream": w.call.Show.Shh(text != "off"); break; case "stopshow": w.call.Show.StopMine(); break; case "live": r = w.Named_(text)?.Shows == true ? "true" : "false"; break; case "watch": w.call.Show.Look(text == "off" ? null : (text == "" ? w.Here.FirstOrDefault(m => m.Shows) : w.Named_(text))?.Who); break; case "wide": w.call.Show.Full(text != "off"); break; case "fps": r = w.call.Show.Fps + " " + w.call.Show.Tall; break; case "way": r = w.call.Show.Way; break; case "streamsheet": w.call.Show.Choose(); break; case "showheard": r = w.call.ShowHeard.ToString("0.00", System.Globalization.CultureInfo.InvariantCulture); w.call.ShowHeard = 0; break; case "apps": r = Engine.Ask("apps"); break; case "hear": w.call.PlayApp(int.Parse(text), "App"); break; case "renew": w.call.Renew(); break; case "broken": Sound.Break(); break; case "close": w.Shut(); break; case "wrong": r = w.WrongNow; break; case "newest": r = w.renew.Newest; break; case "said": r = w.renew.Said; break; case "fresh": r = w.renew.Bar.IsOpen ? w.renew.Bar.Message : ""; break; case "update": w.renew.Go(); break; case "version": r = Renew.Version; break; case "quit": w.QuitAll(); return; default: r = "?"; break;
                }
            }
            catch (Exception x) { r = "WRONG " + x.Message; }
            File.AppendAllText(Path.Combine(dir, me + ".did"), n + " " + r + "\n");
        }; t.Start(); Keep = t;
    }
    static DispatcherTimer Keep;
}
