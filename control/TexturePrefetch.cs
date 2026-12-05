using System.Diagnostics;

namespace Juniboot.Control;

internal sealed class TexturePrefetch
{
    private const int MaxQueued = 32;
    private const long MaxBytes = 48L * 1024 * 1024;
    private readonly object gate = new();
    private readonly Queue<string> queue = new();
    private readonly HashSet<string> pending = new(StringComparer.Ordinal);
    private readonly Dictionary<string, RawTexture> ready = new(StringComparer.Ordinal);
    private readonly Queue<string> order = new();
    private bool running;
    private long readyBytes;

    internal void Enqueue(string file)
    {
        lock (gate)
        {
            if (queue.Count >= MaxQueued || ready.ContainsKey(file) || !pending.Add(file))
                return;
            queue.Enqueue(file);
            if (running)
                return;
            running = true;
            _ = Task.Run(ReadQueue);
        }
    }

    internal RawTexture? Take(string file)
    {
        lock (gate)
        {
            pending.Remove(file);
            if (!ready.Remove(file, out var texture))
                return null;
            readyBytes -= Bytes(texture);
            return texture;
        }
    }

    private void ReadQueue()
    {
        while (true)
        {
            string file;
            lock (gate)
            {
                if (!queue.TryDequeue(out file!))
                {
                    running = false;
                    return;
                }
                if (!pending.Contains(file))
                    continue;
            }

            RawTexture? texture = null;
            try
            {
                using var timing = RuntimeDiagnostics.Measure("prefetch", "Juniboot", Path.GetFileName(file));
                texture = CompatibilityAssets.DecodePreparedTexture(file);
            }
            catch (Exception error) when (error is IOException or UnauthorizedAccessException or InvalidDataException)
            {
                // A normal request retries the read and reports the error in the context of its asset.
                Debug.WriteLine(error.Message);
            }

            lock (gate)
            {
                if (!pending.Remove(file) || texture == null || Bytes(texture) > MaxBytes)
                    continue;
                while (readyBytes + Bytes(texture) > MaxBytes && order.TryDequeue(out var first))
                    if (ready.Remove(first, out var evicted))
                        readyBytes -= Bytes(evicted);
                ready[file] = texture;
                order.Enqueue(file);
                readyBytes += Bytes(texture);
                // Keep the eviction queue bounded when reads consume entries ahead of eviction.
                if (order.Count > MaxQueued * 4)
                {
                    string[] live = order.Where(ready.ContainsKey).Distinct(StringComparer.Ordinal).ToArray();
                    order.Clear();
                    foreach (string entry in live)
                        order.Enqueue(entry);
                }
            }
        }
    }

    private static long Bytes(RawTexture texture) => 4L * texture.Width * texture.Height;
}
