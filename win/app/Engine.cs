using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
namespace Alcove;

/// <summary>The part written in Rust, the same as on Linux: finds the friend, encrypts, remembers.</summary>
static unsafe class Engine
{
    [DllImport("alcove_engine")] static extern int alcove_start(byte* dir, nuint len, delegate* unmanaged[Cdecl]<byte*, nuint, byte*, nuint, void> hear);
    [DllImport("alcove_engine")] static extern int alcove_do(byte* json, nuint len, byte* data, nuint dataLen);
    [DllImport("alcove_engine")] static extern int alcove_is_code(byte* s, nuint len);
    [DllImport("alcove_engine")] static extern nuint alcove_ask(byte* json, nuint len, byte* to, nuint room);
    [DllImport("alcove_engine")] static extern void alcove_stop();
    public static event Action<JsonElement, byte[]> Heard;
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    static void Hear(byte* j, nuint n, byte* d, nuint m)
    {
        try { var e = JsonDocument.Parse(new ReadOnlySpan<byte>(j, (int)n).ToArray()).RootElement; Heard?.Invoke(e, m == 0 ? null : new ReadOnlySpan<byte>(d, (int)m).ToArray()); } catch { }
    }
    public static void Start(string dir) { var b = Encoding.UTF8.GetBytes(dir); fixed (byte* p = b) alcove_start(p, (nuint)b.Length, &Hear); }
    public static void Stop() => alcove_stop();
    static byte[] Json(string what, (string, object)[] more) { var o = new JsonObject { ["do"] = what }; foreach (var (k, v) in more) o[k] = v switch { null => null, string s => s, bool b => b, int i => i, long l => l, double d => d, _ => v.ToString() }; return Encoding.UTF8.GetBytes(o.ToJsonString()); }
    /// <summary>A question that is answered at once.</summary>
    public static string Ask(string what, params (string, object)[] more) { var j = Json(what, more); var to = new byte[1 << 16]; fixed (byte* p = j) fixed (byte* q = to) return Encoding.UTF8.GetString(to, 0, (int)alcove_ask(p, (nuint)j.Length, q, (nuint)to.Length)); }
    public static bool IsCode(string s) { var b = Encoding.UTF8.GetBytes(s + " "); fixed (byte* p = b) return alcove_is_code(p, (nuint)b.Length) == 1; }
    public static bool Do(string what, params (string, object)[] more) => Do(null, what, more);
    public static bool Do(byte[] data, string what, params (string, object)[] more)
    {
        var j = Json(what, more); fixed (byte* p = j) fixed (byte* q = data) return alcove_do(p, (nuint)j.Length, q, (nuint)(data?.Length ?? 0)) == 0;
    }
}
class FileInfo_ { public string Name, Hash; public long Size; public bool Picture; }
class Msg
{
    public string Id, Text, Answers, Who, /* only between me and this one */ With; public bool Mine, Edited; public int Room; public long At, Nr; public FileInfo_ File; public List<(string E, bool Mine, List<string> Theirs)> Likes = new();
    public static Msg Read(JsonElement e)
    {
        var m = new Msg { Id = e.GetProperty("id").GetString(), Text = e.GetProperty("text").GetString(), Answers = e.GetProperty("answers").GetString(), Who = e.GetProperty("who").GetString(), With = e.GetProperty("with").GetString(), Mine = e.GetProperty("mine").GetBoolean(), Edited = e.GetProperty("edited").GetBoolean(), Room = e.GetProperty("room").GetInt32(), At = e.GetProperty("at").GetInt64(), Nr = e.GetProperty("nr").GetInt64() };
        foreach (var l in e.GetProperty("likes").EnumerateArray()) m.Likes.Add((l[0].GetString(), l[1].GetBoolean(), l[2].EnumerateArray().Select(x => x.GetString()).ToList()));
        var f = e.GetProperty("file"); if (f.ValueKind == JsonValueKind.Object) m.File = new FileInfo_ { Name = f.GetProperty("name").GetString(), Hash = f.GetProperty("hash").GetString(), Size = f.GetProperty("size").GetInt64(), Picture = f.GetProperty("picture").GetBoolean() };
        return m;
    }
    public string Says => File != null ? "📎 " + File.Name : Text;
}
