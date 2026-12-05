using System.Diagnostics;
using System.Text.Json;

namespace Juniboot;

internal static class RuntimeDiagnostics
{
    private static Capture? capture;
    private static readonly object AssetGate = new();
    private static readonly AssetOperation[] Assets = new AssetOperation[2048];
    private static long assetCount;

    internal static bool IsRecording => Volatile.Read(ref capture) != null;

    internal static void Start() => Interlocked.Exchange(ref capture, new Capture());

    internal static Report Stop()
    {
        var current = Interlocked.Exchange(ref capture, null);
        return new Report
        {
            Version = 1,
            Performance = current?.Snapshot(),
            Assets = GetAssets(),
        };
    }

    internal static Scope Measure(string kind, string owner, string operation) =>
        new(Volatile.Read(ref capture), kind, owner, operation);

    internal static void Frame()
    {
        Volatile.Read(ref capture)?.Frame();
    }

    internal static void Asset(string name, string owner, string action, string? detail = null, int priority = 0)
    {
        lock (AssetGate)
        {
            Assets[(int)(assetCount % Assets.Length)] = new(name, owner, action, detail, priority);
            assetCount++;
        }
    }

    internal static AssetOperation[] GetAssets(string? filter = null)
    {
        lock (AssetGate)
        {
            var result = new List<AssetOperation>();
            for (long i = Math.Max(0, assetCount - Assets.Length); i < assetCount; i++)
            {
                var asset = Assets[(int)(i % Assets.Length)];
                if (filter == null || asset.Name.Equals(filter, StringComparison.OrdinalIgnoreCase))
                    result.Add(asset);
            }
            return result.ToArray();
        }
    }

    internal static string WriteReport(string directory, Report report)
    {
        Directory.CreateDirectory(directory);
        string file = Path.Combine(directory, $"juniboot-{DateTime.UtcNow:yyyyMMdd-HHmmss}-{Guid.NewGuid():N}.json");
        string temporary = file + ".tmp";
        try
        {
            using (var output = new FileStream(temporary, FileMode.CreateNew))
                JsonSerializer.Serialize(output, report, new JsonSerializerOptions { WriteIndented = true });
            File.Move(temporary, file);
        }
        finally
        {
            File.Delete(temporary);
        }
        return file;
    }

    internal readonly struct Scope : IDisposable
    {
        private readonly Capture? capture;
        private readonly string kind;
        private readonly string owner;
        private readonly string operation;
        private readonly long start;

        internal Scope(Capture? capture, string kind, string owner, string operation)
        {
            this.capture = capture;
            (this.kind, this.owner, this.operation) = (kind, owner, operation);
            start = capture == null ? 0 : Stopwatch.GetTimestamp();
        }

        public void Dispose()
        {
            if (capture != null)
                capture.Record(kind, owner, operation, start, Stopwatch.GetTimestamp());
        }
    }

    internal sealed class Capture
    {
        private static readonly double TickMs = 1000d / Stopwatch.Frequency;
        private readonly object gate = new();
        private readonly long origin = Stopwatch.GetTimestamp();
        private readonly Dictionary<(string Kind, string Owner, string Operation), Totals> totals = new();
        private readonly Sample[] samples = new Sample[4096];
        private readonly double[] frames = new double[3600];
        private long sampleCount;
        private long frameCount;
        private long lastFrame;

        internal void Frame()
        {
            long now = Stopwatch.GetTimestamp();
            lock (gate)
            {
                if (lastFrame != 0)
                {
                    frames[(int)(frameCount % frames.Length)] = (now - lastFrame) * TickMs;
                    frameCount++;
                }
                lastFrame = now;
            }
        }

        internal void Record(string kind, string owner, string operation, long start, long end)
        {
            double elapsed = (end - start) * TickMs;
            lock (gate)
            {
                var key = (kind, owner, operation);
                if (totals.TryGetValue(key, out var previous))
                    totals[key] = new(previous.Calls + 1, previous.TotalMs + elapsed, Math.Max(previous.MaxMs, elapsed));
                else if (totals.Count < 8192)
                    totals.Add(key, new(1, elapsed, elapsed));

                if (elapsed >= 1)
                {
                    samples[(int)(sampleCount % samples.Length)] = new(kind, owner, operation,
                        Environment.CurrentManagedThreadId, (start - origin) * TickMs, elapsed);
                    sampleCount++;
                }
            }
        }

        internal PerformanceReport Snapshot()
        {
            lock (gate)
            {
                double[] durations = frames.Take((int)Math.Min(frameCount, frames.Length)).ToArray();
                Array.Sort(durations);
                var metrics = totals.Select(entry => new Metric(entry.Key.Kind, entry.Key.Owner, entry.Key.Operation,
                    entry.Value.Calls, entry.Value.TotalMs, entry.Value.MaxMs))
                    .OrderByDescending(entry => entry.TotalMs).ToArray();
                var recent = new Sample[Math.Min(sampleCount, samples.Length)];
                for (int i = 0; i < recent.Length; i++)
                    recent[i] = samples[(int)((sampleCount - recent.Length + i) % samples.Length)];
                double Percentile(double p) => durations.Length == 0 ? 0 : durations[(int)Math.Ceiling(p * durations.Length) - 1];
                return new PerformanceReport((Stopwatch.GetTimestamp() - origin) * TickMs, GC.CollectionCount(0) - gen0,
                    GC.CollectionCount(1) - gen1, GC.CollectionCount(2) - gen2, GC.GetTotalAllocatedBytes() - allocated,
                    frameCount, durations.Length, Percentile(0.5), Percentile(0.95), Percentile(0.99), metrics, recent);
            }
        }

        private readonly int gen0 = GC.CollectionCount(0);
        private readonly int gen1 = GC.CollectionCount(1);
        private readonly int gen2 = GC.CollectionCount(2);
        private readonly long allocated = GC.GetTotalAllocatedBytes();
        private readonly record struct Totals(long Calls, double TotalMs, double MaxMs);
    }

    internal sealed class Report
    {
        public int Version { get; init; }
        public PerformanceReport? Performance { get; init; }
        public AssetOperation[] Assets { get; init; } = Array.Empty<AssetOperation>();
        public object[] Patches { get; set; } = Array.Empty<object>();
    }

    internal sealed record PerformanceReport(double DurationMs, int Gen0Collections, int Gen1Collections, int Gen2Collections,
        long AllocatedBytes, long Frames, int FrameSampleCount, double FrameP50Ms, double FrameP95Ms, double FrameP99Ms,
        Metric[] Metrics, Sample[] SlowSpans);
    internal sealed record Metric(string Kind, string Owner, string Operation, long Calls, double TotalMs, double MaxMs);
    internal readonly record struct Sample(string Kind, string Owner, string Operation, int Thread, double StartMs, double DurationMs);
    internal readonly record struct AssetOperation(string Name, string Owner, string Action, string? Detail, int Priority);
}
