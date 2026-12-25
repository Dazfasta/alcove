using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using Windows.Devices.Enumeration;
using Windows.Foundation;
using Windows.Media;
using Windows.Media.Audio;
using Windows.Media.Capture;
using Windows.Media.MediaProperties;
using Windows.Media.Render;
using Windows.Storage;
using WinRT;
namespace Alcove;

/// <summary>Windows' own sound: the microphone with its echo and noise taken away, and the speakers. The engine makes packets of it.</summary>
static class Sound
{
    [ComImport, Guid("5B0D3235-4DBA-4D44-865E-8F1D0E4FD04D"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IMemoryBufferByteAccess { void GetBuffer(out IntPtr p, out uint n); }
    /// <summary>The few places where samples are touched directly.</summary>
    static unsafe class Raw
    {
        [DllImport("alcove_engine")] static extern void alcove_give(int kind, float* pcm, nuint n);
        [DllImport("alcove_engine")] static extern void alcove_next(float* to, nuint n);
        public static void Give(int kind, IntPtr p, int n) => alcove_give(kind, (float*)p, (nuint)n);
        public static void Give(int kind, float[] b) { fixed (float* p = b) alcove_give(kind, p, (nuint)b.Length); }
        /// <summary>A microphone that works always hisses a little. Complete silence comes from none, or from one that is switched off.</summary>
        public static bool Any(IntPtr p, int n) { var f = (float*)p; for (int i = 0; i < n; i++) if (f[i] > 6e-5f || f[i] < -6e-5f) return true; return false; }
        public static void Next(IntPtr p, int n) => alcove_next((float*)p, (nuint)n);
        public static void Later(IntPtr p, int n, Queue<float> q) { var f = (float*)p; lock (q) for (int i = 0; i < n; i++) f[i] = q.Count > 0 ? q.Dequeue() : 0; }
        public static double Keep(IntPtr p, int n, Queue<float> q) { var f = (float*)p; double r = 0; lock (q) for (int i = 0; i < n; i++) { r += f[i] * f[i]; if (q.Count < 96000) q.Enqueue(f[i]); } return n > 0 ? Math.Sqrt(r / n) : 0; }
    }
    static AudioGraph graph; static AudioDeviceOutputNode speakers; static AudioFrameOutputNode tap, songTap; static AudioFrameInputNode voices; static AudioFileInputNode song; static Thread pretend; static volatile bool running; static double musicVolume = .7;
    static readonly bool Fake = Environment.GetEnvironmentVariable("ALCOVE_FAKE") != null; static readonly SemaphoreSlim one = new(1, 1);
    public static event Action Ended, Broken; /* for tests */ public static void Break() => Broken?.Invoke();
    static AudioEncodingProperties Pcm(uint ch) { var p = AudioEncodingProperties.CreatePcm(48000, ch, 32); p.Subtype = "Float"; return p; }
    static async Task<DeviceInformation> Find(string id) { if (string.IsNullOrEmpty(id)) return null; try { return await DeviceInformation.CreateFromIdAsync(id); } catch { return null; } }      // not plugged in any more: what the system uses
    static void With(AudioFrame f, bool write, Action<IntPtr, int> go) { using var b = f.LockBuffer(write ? AudioBufferAccessMode.Write : AudioBufferAccessMode.Read); using var r = b.CreateReference(); r.As<IMemoryBufferByteAccess>().GetBuffer(out var p, out _); go(p, (int)b.Length); }
    static void Give(AudioFrameOutputNode n, int kind) { using var f = n.GetFrame(); With(f, false, (p, len) => { if (len <= 0) return; if (kind == 0 && !Alive && Raw.Any(p, len / 4)) Alive = true; Raw.Give(kind, p, len / 4); }); }
    /// <summary>Whether anything has come from the microphone since this was last set to false.</summary>
    public static volatile bool Alive; /* for tests */ public static volatile bool Pulled;

    static async Task<bool> Open(string mic, string @out, bool clean, Action<AudioDeviceInputNode> join)
    {
        var s = new AudioGraphSettings(AudioRenderCategory.Communications) { EncodingProperties = Pcm(2), QuantumSizeSelectionMode = QuantumSizeSelectionMode.LowestLatency, PrimaryRenderDevice = await Find(@out) }; var g = await AudioGraph.CreateAsync(s); if (g.Status != AudioGraphCreationStatus.Success) return false; graph = g.Graph;
        var o = await graph.CreateDeviceOutputNodeAsync(); if (o.Status != AudioDeviceNodeCreationStatus.Success) { Close(); return false; } speakers = o.DeviceOutputNode; graph.UnrecoverableErrorOccurred += (x, e) => { if (x == graph) Broken?.Invoke(); };
        if (Fake) { join(null); return true; } var c = clean ? MediaCategory.Communications : MediaCategory.Media; var d = await Find(mic); var i = d == null ? await graph.CreateDeviceInputNodeAsync(c, Pcm(1)) : await graph.CreateDeviceInputNodeAsync(c, Pcm(1), d); if (i.Status != AudioDeviceNodeCreationStatus.Success) { Close(); return false; } join(i.DeviceInputNode); return true;
    }
    static void Close() { running = false; pretend?.Join(500); pretend = null; var g = graph; graph = null; song = null; songTap = tap = null; voices = null; speakers = null; try { g?.Stop(); g?.Dispose(); } catch { } }

    /// <summary>Into the call. False: no microphone or no speakers.</summary>
    public static async Task<bool> Start(string mic, string @out, bool clean)
    {
        await one.WaitAsync(); try
        {
            Close(); if (!Engine.Do("voice", ("on", true))) return false; bool ok = await Open(mic, @out, clean, m => { tap = graph.CreateFrameOutputNode(Pcm(1)); m?.AddOutgoingConnection(tap); }); if (!ok) { Engine.Do("voice", ("on", false)); return false; }
            voices = graph.CreateFrameInputNode(Pcm(2)); voices.AddOutgoingConnection(speakers); voices.QuantumStarted += (n, e) => { if (e.RequiredSamples <= 0) return; var f = new AudioFrame((uint)e.RequiredSamples * 8); With(f, true, (p, len) => Raw.Next(p, len / 4)); n.AddFrame(f); };
            var (t, g) = (tap, graph); graph.QuantumStarted += (x, e) => { if (x != graph) return; try { if (!Fake) Give(t, 0); if (songTap is AudioFrameOutputNode q) Give(q, 1); } catch { } }; running = true; graph.Start(); if (Fake) { pretend = new Thread(Pretend) { IsBackground = true }; pretend.Start(); } return true;
        }
        catch { Close(); Engine.Do("voice", ("on", false)); return false; } finally { one.Release(); }
    }
    /// <summary>For tests: a microphone that ticks.</summary>
    static void Pretend() { var b = new float[960]; long n = 0; var w = System.Diagnostics.Stopwatch.StartNew(); while (running) { for (int i = 0; i < 960; i++, n++) b[i] = n % 14400 < 2400 && !Pulled ? (float)Math.Sin(n * .06) * .5f : 0; if (!Pulled) Alive = true; Raw.Give(0, b); var wait = n / 48.0 - w.ElapsedMilliseconds; if (wait > 1) Thread.Sleep((int)wait); } }
    public static async Task Stop() { await one.WaitAsync(); try { Close(); Engine.Do("voice", ("on", false)); } finally { one.Release(); } }

    /// <summary>Plays a file for both. False: Windows does not understand it.</summary>
    public static async Task<bool> Play(string file)
    {
        StopSong(); var g = graph; if (g == null) return false; try { var r = await g.CreateFileInputNodeAsync(await StorageFile.GetFileFromPathAsync(file)); if (r.Status != AudioFileNodeCreationStatus.Success || g != graph) return false; var n = r.FileInputNode; var t = g.CreateFrameOutputNode(Pcm(2)); n.AddOutgoingConnection(speakers, musicVolume); n.AddOutgoingConnection(t); n.FileCompleted += (s, e) => { if (s == song) { StopSong(); Ended?.Invoke(); } }; song = n; songTap = t; n.Start(); return true; } catch { return false; }
    }
    public static void StopSong() { var (s, t) = (song, songTap); song = null; songTap = null; try { s?.Dispose(); t?.Dispose(); } catch { } }

    /// <summary>You hear yourself, a moment later, the way the friend would.</summary>
    public static async Task<bool> Trial(string mic, string @out, bool clean, Action<double> level)
    {
        await one.WaitAsync(); try
        {
            Close(); var late = new Queue<float>(); for (int i = 0; i < 43200; i++) late.Enqueue(0); int k = 0; bool ok = await Open(mic, @out, clean, m => { tap = graph.CreateFrameOutputNode(Pcm(1)); m?.AddOutgoingConnection(tap); }); if (!ok) return false;
            voices = graph.CreateFrameInputNode(Pcm(1)); voices.AddOutgoingConnection(speakers); voices.QuantumStarted += (n, e) => { if (e.RequiredSamples <= 0) return; var f = new AudioFrame((uint)e.RequiredSamples * 4); With(f, true, (p, len) => Raw.Later(p, len / 4, late)); n.AddFrame(f); };
            var t = tap; graph.QuantumStarted += (x, e) => { if (x != graph) return; try { using var f = t.GetFrame(); With(f, false, (p, len) => { double r = Raw.Keep(p, len / 4, late); if (len > 0 && ++k % 6 == 0) level(Math.Clamp((20 * Math.Log10(Math.Max(1e-10, r)) + 52) / 36, 0, 1)); }); } catch { } }; running = true; graph.Start(); return true;
        }
        catch { Close(); return false; } finally { one.Release(); }
    }
    public static async Task TrialOff() { await one.WaitAsync(); try { Close(); } finally { one.Release(); } }

    public static void Volume(string which, double v) { Engine.Do("volume", ("which", which), ("v", v)); }
    public static List<(string Id, string Name)> Devices(bool mic) => Task.Run(async () => (await DeviceInformation.FindAllAsync(mic ? DeviceClass.AudioCapture : DeviceClass.AudioRender)).Select(d => (d.Id, d.Name)).ToList()).Result;

    // ---------------- the small sounds: two short tones, up when somebody comes, down when they go
    [DllImport("winmm")] static extern bool PlaySoundW(IntPtr p, IntPtr h, int f); static IntPtr last;
    /// <summary>Somebody rings: your own sound, over and over, or Alcove's. False: your own cannot be played.</summary>
    static Windows.Media.Playback.MediaPlayer own; static bool rings;
    public static void Ring(string file, Action wrong)
    {
        RingOff(); if (string.IsNullOrEmpty(file) || !File.Exists(file)) { rings = true; Play_(Chime(new[] { (0.0, 587.33), (.15, 739.99), (.3, 880.0), (.45, 1174.66), (.9, 880.0), (1.05, 1174.66) }, 4.5, .17, 2.6), 0x8); return; }
        var p = own = new Windows.Media.Playback.MediaPlayer { IsLoopingEnabled = true, Volume = .7, AudioCategory = Windows.Media.Playback.MediaPlayerAudioCategory.Alerts }; p.CommandManager.IsEnabled = false; p.MediaFailed += (s, e) => { if (p == own) wrong(); }; p.Source = Windows.Media.Core.MediaSource.CreateFromUri(new Uri(file)); p.Play();
    }
    public static bool OwnPlays => own?.PlaybackSession.PlaybackState == Windows.Media.Playback.MediaPlaybackState.Playing;
    public static void RingOff() { var p = own; own = null; p?.Dispose(); if (rings) { rings = false; PlaySoundW(IntPtr.Zero, IntPtr.Zero, 0); } }
    public static void Tone(string which) { if (!rings) Play_(which switch { "live" => Chime(new[] { (0.0, 523.25), (.09, 784.0), (.18, 1046.5) }, 7, .09, 0), "unlive" => Chime(new[] { (0.0, 784.0), (.1, 523.25) }, 8, .07, 0), _ => Chime(new[] { (0.0, 440.0), (0.0, 554.0) }, 5, .05, 0) }, 0); }
    static List<short> Chime((double At, double F)[] notes, double fade, double loud, double at_least)
    {
        int n = (int)(Math.Max(at_least, notes.Max(x => x.At) + 5 / fade) * 48000); var v = new double[n]; foreach (var (at, f) in notes) for (int k = (int)(at * 48000); k < n; k++) { double x = k / 48000.0 - at, w = x * f * Math.Tau; v[k] += (Math.Sin(w) + .28 * Math.Sin(w * 2) * Math.Exp(-x * 9) + .12 * Math.Sin(w * 4) * Math.Exp(-x * 22)) * Math.Clamp(x / .005, 0, 1) * Math.Exp(-x * fade); }
        return v.Select((y, k) => (short)(Math.Clamp(y * loud * Math.Min(1, (n - k) / 960.0), -1, 1) * 32767)).ToList();
    }
    public static void Blip(string which)
    {
        if (rings) return; double[] notes = which switch { "join" => new[] { 523.0, 784 }, "leave" => new[] { 659.0, 440 }, "come" => new[] { 587.0, 880 }, "go" => new[] { 587.0, 392 }, _ => new[] { 740.0 } }; var pcm = new List<short>();
        for (int i = 0; i < notes.Length; i++) { double lng = i == notes.Length - 1 ? .22 : .085; for (int k = 0; k < lng * 48000; k++) { double x = k / 48000.0, sh = Math.Min(1, x / .006) * Math.Exp(-x * (lng > .1 ? 17 : 9)) * Math.Min(1, (lng - x) / .012); pcm.Add((short)((Math.Sin(x * notes[i] * Math.Tau) + .18 * Math.Sin(x * notes[i] * 2 * Math.Tau)) * sh * 3600)); } }
        Play_(pcm, 0);
    }
    static void Play_(List<short> pcm, int more)
    {
        using var m = new MemoryStream(); using var w = new BinaryWriter(m); int n = pcm.Count * 2; w.Write("RIFF"u8); w.Write(36 + n); w.Write("WAVEfmt "u8); w.Write(16); w.Write((short)1); w.Write((short)1); w.Write(48000); w.Write(96000); w.Write((short)2); w.Write((short)16); w.Write("data"u8); w.Write(n); foreach (var s in pcm) w.Write(s); var b = m.ToArray(); PlaySoundW(IntPtr.Zero, IntPtr.Zero, 0); if (last != IntPtr.Zero) Marshal.FreeHGlobal(last); last = Marshal.AllocHGlobal(b.Length); Marshal.Copy(b, 0, last, b.Length); PlaySoundW(last, IntPtr.Zero, 0x4 | 0x1 | 0x2 | more);
    }
}
