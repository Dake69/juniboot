using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Text.Json;
using Microsoft.Xna.Framework;
using StardewModdingAPI;
using StardewValley.Pathfinding;
using StardewModdingAPI.Events;
using StardewValley;

public sealed partial class ModEntry
{
    private static readonly (string Location, int X, int Y)[] Route =
        { ("Farm", 64, 15), ("Town", 48, 23), (Vineyard, 38, 29) };
    private const int SamplesPerLocation = 120;

    private string benchmarkPath;
    private double titleStartupMs;
    private double saveLoadMs;
    private long saveStart;
    private long warpStart;
    private long previousFrame;
    private long allocatedBefore;
    private int gen0Before, gen1Before, gen2Before;
    private double transitionMs;
    private bool legFinished;
    private bool reportedSlowLoad;
    private int warmupFrames;
    private readonly double[] frameTimes = new double[SamplesPerLocation];
    private readonly List<object> legs = new();
    private int sampleIndex;

    private void StartLeg()
    {
        var (location, x, y) = Route[legs.Count];
        legFinished = false;
        sampleIndex = 0;
        previousFrame = 0;
        allocatedBefore = GC.GetTotalAllocatedBytes();
        gen0Before = GC.CollectionCount(0);
        gen1Before = GC.CollectionCount(1);
        gen2Before = GC.CollectionCount(2);
        Mark($"benchmark-warp {location}");
        warpStart = Stopwatch.GetTimestamp();
        Game1.warpFarmer(location, x, y, false);
    }

    private void OnBenchmarkFrame(object sender, RenderedWorldEventArgs args)
    {
        if (phase == 10)
        {
            warmupFrames++;
            return;
        }
        if (phase != 8 || legFinished || Game1.currentLocation?.Name != Route[legs.Count].Location)
            return;
        long now = Stopwatch.GetTimestamp();
        if (previousFrame == 0)
            transitionMs = Milliseconds(now - warpStart);
        else
            frameTimes[sampleIndex++] = Milliseconds(now - previousFrame);
        previousFrame = now;
        if (sampleIndex < SamplesPerLocation)
            return;

        var viewport = args.SpriteBatch.GraphicsDevice.Viewport;
        var ordered = frameTimes.OrderBy(time => time).ToArray();
        legs.Add(new
        {
            location = Route[legs.Count].Location,
            transitionMs,
            frameCount = sampleIndex,
            p50Ms = Percentile(0.50),
            p95Ms = Percentile(0.95),
            p99Ms = Percentile(0.99),
            width = viewport.Width,
            height = viewport.Height,
            allocatedBytes = GC.GetTotalAllocatedBytes() - allocatedBefore,
            gen0Collections = GC.CollectionCount(0) - gen0Before,
            gen1Collections = GC.CollectionCount(1) - gen1Before,
            gen2Collections = GC.CollectionCount(2) - gen2Before,
        });
        legFinished = true;

        double Percentile(double fraction) => ordered[(int)Math.Ceiling(ordered.Length * fraction) - 1];
    }

    private void WriteBenchmark()
    {
        var report = new { titleStartupMs, saveLoadMs, legs, schedules = BenchmarkSchedules() };
        File.WriteAllText(benchmarkPath, JsonSerializer.Serialize(report, new JsonSerializerOptions { WriteIndented = true }));
        Mark("benchmark-completed");
    }

    private void ReportSlowBenchmarkLoad()
    {
        if (reportedSlowLoad || Milliseconds(Stopwatch.GetTimestamp() - saveStart) < 15_000)
            return;
        reportedSlowLoad = true;
        Mark($"benchmark waiting phase={phase} world={Context.IsWorldReady} playerFree={Context.IsPlayerFree} " +
            $"menu={Game1.activeClickableMenu?.GetType().Name} event={Game1.eventUp} warmup={warmupFrames}");
    }

    private static object BenchmarkSchedules()
    {
        var town = Game1.getLocationFromName("Town") ?? throw new InvalidOperationException("Town is unavailable.");
        var routes = new (Point From, Point To)[]
        {
            (new(43, 26), new(69, 54)),
            (new(27, 24), new(84, 31)),
            (new(13, 30), new(64, 34)),
            (new(44, 71), new(79, 89)),
        };
        var character = Game1.getCharacterFromName("Sophia");
        var lengths = new int[routes.Length];
        var signatures = new string[routes.Length];
        long start = Stopwatch.GetTimestamp();
        for (int attempt = 0; attempt < 5; attempt++)
        {
            for (int i = 0; i < routes.Length; i++)
            {
                var route = routes[i];
                var path = PathFindController.findPathForNPCSchedules(route.From, route.To, town, 1600, character);
                lengths[i] = path?.Count ?? -1;
                if (path == null)
                {
                    signatures[i] = "";
                    continue;
                }
                ulong hash = 14695981039346656037;
                foreach (var point in path)
                {
                    hash = unchecked((hash ^ (uint)point.X) * 1099511628211);
                    hash = unchecked((hash ^ (uint)point.Y) * 1099511628211);
                }
                signatures[i] = hash.ToString("x16");
            }
        }
        return new { durationMs = Milliseconds(Stopwatch.GetTimestamp() - start), lengths, signatures };
    }

    private static double Milliseconds(long ticks) => ticks * 1000d / Stopwatch.Frequency;
}
