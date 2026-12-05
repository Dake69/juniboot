using System.Diagnostics;
using System.Text.Json;
using Newtonsoft.Json.Linq;

namespace Juniboot.Control;

internal sealed class DevelopmentAssets
{
    private readonly string directory;
    private readonly Dictionary<string, Payload?> overrides = new(StringComparer.OrdinalIgnoreCase);
    private readonly Dictionary<string, HashSet<string>> parents = new(StringComparer.OrdinalIgnoreCase);
    private readonly Dictionary<string, HashSet<string>> children = new(StringComparer.OrdinalIgnoreCase);
    private readonly Stack<string> loading = new();
    private long nextPoll;

    internal DevelopmentAssets(string directory) => this.directory = directory;

    internal bool TryGet(string name, out Payload? payload) => overrides.TryGetValue(name, out payload);

    internal void Observe(string source)
    {
        if (loading.TryPeek(out string? parent))
            Link(parent, source);
    }

    internal void Link(string parent, string source)
    {
        if (parent.Equals(source, StringComparison.OrdinalIgnoreCase))
            return;
        Get(children, parent).Add(source);
        Get(parents, source).Add(parent);
    }

    internal void Begin(string name)
    {
        Observe(name);
        if (children.Remove(name, out var previous))
            foreach (string source in previous)
                if (parents.TryGetValue(source, out var existing) && existing.Remove(name) && existing.Count == 0)
                    parents.Remove(source);
        loading.Push(name);
    }

    internal void End() => loading.Pop();

    internal HashSet<string>? Poll()
    {
        long now = Stopwatch.GetTimestamp();
        if (now < nextPoll || !Directory.Exists(directory))
            return null;
        nextPoll = now + Stopwatch.Frequency / 5;

        var changes = Directory.EnumerateFiles(directory, "*.change").OrderBy(name => name, StringComparer.Ordinal).Take(32).ToArray();
        if (changes.Length == 0)
            return null;
        var dirty = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (string path in changes)
        {
            try
            {
                var job = JsonSerializer.Deserialize<Change>(File.ReadAllText(path), JsonOptions)
                    ?? throw new InvalidDataException("Missing change.");
                string name = $"Mods/{PackageFiles.Normalize(job.Package)}/{PackageFiles.Normalize(job.Path)}";
                var payload = job.File == null ? null : new Payload(LocalFile(job.File),
                    job.Prepared == null ? null : LocalFile(job.Prepared));
                if (payload != null && Path.GetExtension(job.Path).Equals(".json", StringComparison.OrdinalIgnoreCase))
                    JToken.Parse(File.ReadAllText(payload.File));
                overrides[name] = payload;
                AddDependents(dirty, name);
                RuntimeDiagnostics.Asset(name, job.Package, job.File == null ? "dev removed" : "dev reloaded");
            }
            catch (Exception error) when (error is JsonException or Newtonsoft.Json.JsonException or IOException or InvalidOperationException or ArgumentException)
            {
                Console.Error.WriteLine($"[Juniboot Dev] Could not apply {Path.GetFileName(path)}: {error.Message}");
            }
            File.Delete(path);
        }
        return dirty;
    }

    private string LocalFile(string name)
    {
        if (PackageFiles.Normalize(name) != name || Path.GetFileName(name) != name)
            throw new InvalidDataException("Expected a file from the development queue.");
        return Path.Combine(directory, name);
    }

    private void AddDependents(HashSet<string> dirty, string root)
    {
        var queue = new Queue<string>();
        queue.Enqueue(root);
        while (queue.TryDequeue(out var name))
        {
            if (!dirty.Add(name) || !parents.TryGetValue(name, out var related))
                continue;
            foreach (string parent in related)
                queue.Enqueue(parent);
        }
    }

    private static HashSet<string> Get(Dictionary<string, HashSet<string>> map, string key)
    {
        if (!map.TryGetValue(key, out var set))
            map.Add(key, set = new(StringComparer.OrdinalIgnoreCase));
        return set;
    }

    private static readonly JsonSerializerOptions JsonOptions = new() { PropertyNameCaseInsensitive = true };
    private sealed record Change(string Package, string Path, string? File, string? Prepared);
    internal sealed record Payload(string File, string? Prepared);
}
