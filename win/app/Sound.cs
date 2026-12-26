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

    static async Task<bool> Open(string mic, string @out, bool clean, Action<AudioDeviceInputNode> join, bool listen = false)
    {
        var s = new AudioGraphSettings(AudioRenderCategory.Communications) { EncodingProperties = Pcm(2), /* a few milliseconds at a time. The shortest Windows can do is heard no sooner, but wakes the program 500 times a second, and crackles easily when a game takes all there is */ QuantumSizeSelectionMode = QuantumSizeSelectionMode.ClosestToDesired, DesiredSamplesPerQuantum = 480, PrimaryRenderDevice = await Find(@out) }; var g = await AudioGraph.CreateAsync(s); if (g.Status != AudioGraphCreationStatus.Success) return false; graph = g.Graph;
        var o = await graph.CreateDeviceOutputNodeAsync(); if (o.Status != AudioDeviceNodeCreationStatus.Success) { Close(); return false; } speakers = o.DeviceOutputNode; graph.UnrecoverableErrorOccurred += (x, e) => { if (x == graph) Broken?.Invoke(); };
        if (Fake) { join(null); return true; } var c = clean ? MediaCategory.Communications : MediaCategory.Media; var d = await Find(mic); var i = d == null ? await graph.CreateDeviceInputNodeAsync(c, Pcm(1)) : await graph.CreateDeviceInputNodeAsync(c, Pcm(1), d); if (i.Status == AudioDeviceNodeCreationStatus.Success) { join(i.DeviceInputNode); return true; }
        // no microphone that can be opened: in a call the others are still heard, and the line on top says that nobody hears you
        if (!listen) { Close(); return false; } Without = true; join(null); return true;
    }
    /// <summary>In the call without a microphone. When Windows gets one, the sound is opened anew.</summary>
    static volatile bool Without;
    static Sound() => Windows.Media.Devices.MediaDevice.DefaultAudioCaptureDeviceChanged += (s, e) => { if (Without && graph != null && !string.IsNullOrEmpty(e.Id)) { Without = false; Broken?.Invoke(); } };
    static void Close() { Without = false; running = false; pretend?.Join(500); pretend = null; var g = graph; graph = null; song = null; songTap = tap = null; voices = null; speakers = null; try { g?.Stop(); g?.Dispose(); } catch { } }

    /// <summary>Into the call. False: no microphone or no speakers.</summary>
    public static async Task<bool> Start(string mic, string @out, bool clean)
    {
        await one.WaitAsync(); try
        {
            Close(); if (!Engine.Do("voice", ("on", true))) return false; bool ok = await Open(mic, @out, clean, m => { tap = graph.CreateFrameOutputNode(Pcm(1)); m?.AddOutgoingConnection(tap); }, true); if (!ok) { Engine.Do("voice", ("on", false)); return false; }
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

    // ---------------- Alcove's own small sounds, made by tools/tones.py
    [DllImport("winmm", CharSet = CharSet.Unicode)] static extern bool PlaySoundW(string p, IntPtr h, int f);
    /// <summary>Somebody rings: your own sound, over and over, or Alcove's. False: your own cannot be played.</summary>
    static Windows.Media.Playback.MediaPlayer own; static bool rings;
    public static void Ring(string file, Action wrong)
    {
        RingOff(); if (string.IsNullOrEmpty(file) || !File.Exists(file)) { rings = true; Play_("ring", 0x8); return; }
        var p = own = new Windows.Media.Playback.MediaPlayer { IsLoopingEnabled = true, Volume = .7, AudioCategory = Windows.Media.Playback.MediaPlayerAudioCategory.Alerts }; p.CommandManager.IsEnabled = false; p.MediaFailed += (s, e) => { if (p == own) wrong(); }; p.Source = Windows.Media.Core.MediaSource.CreateFromUri(new Uri(file)); p.Play();
    }
    public static bool OwnPlays => own?.PlaybackSession.PlaybackState == Windows.Media.Playback.MediaPlaybackState.Playing;
    public static void RingOff() { var p = own; own = null; p?.Dispose(); if (rings) { rings = false; PlaySoundW(null, IntPtr.Zero, 0); } }
    public static bool Tone(string which) => !rings && Play_(which, 0);
    /// <summary>From a file, in the background, and silent if it is not there.</summary>
    static bool Play_(string which, int more) => PlaySoundW(Path.Combine(AppContext.BaseDirectory, "tones", which + ".wav"), IntPtr.Zero, 0x20000 | 0x1 | 0x2 | more);
}
