using System.Reflection.Emit;
using System.Runtime.CompilerServices;
using HarmonyLib;
using Microsoft.Xna.Framework;
using StardewValley;
using StardewValley.Pathfinding;

namespace Juniboot.Control;

internal static class PathfindingOptimization
{
    private static readonly ConditionalWeakTable<PriorityQueue, object> OwnedQueues = new();
    private static readonly object Marker = new();
    private static AccessTools.FieldRef<PriorityQueue, SortedDictionary<int, Queue<PathNode>>> queues = null!;
    private static AccessTools.FieldRef<PriorityQueue, int> count = null!;

    internal static void TryInstall()
    {
        if (Environment.GetEnvironmentVariable("JUNIBOOT_PATH_QUEUE") != "1")
            return;
        var version = typeof(Game1).Assembly.GetName().Version;
        if (version != new Version(1, 6, 15, 24356))
        {
            Console.Error.WriteLine($"[Juniboot] Pathfinding optimization is unavailable on Stardew build {version}.");
            return;
        }

        const string patchId = "juniboot.pathfinding";
        var harmony = new Harmony(patchId);
        try
        {
            var schedule = AccessTools.DeclaredMethod(typeof(PathFindController), nameof(PathFindController.findPathForNPCSchedules),
                new[] { typeof(Point), typeof(Point), typeof(GameLocation), typeof(int), typeof(Character) });
            var dequeue = AccessTools.DeclaredMethod(typeof(PriorityQueue), nameof(PriorityQueue.Dequeue), Type.EmptyTypes);
            var enqueue = AccessTools.DeclaredMethod(typeof(PriorityQueue), nameof(PriorityQueue.Enqueue));
            var directed = AccessTools.DeclaredMethod(typeof(PriorityQueue), nameof(PriorityQueue.Dequeue), new[] { typeof(int) });
            if (new[] { schedule, dequeue, enqueue, directed }.Any(method => method == null || Harmony.GetPatchInfo(method)?.Owners.Any(owner => owner != "juniboot.diagnostics") == true))
            {
                Console.Error.WriteLine("[Juniboot] Pathfinding optimization skipped because another patch owns the schedule or queue.");
                return;
            }

            queues = AccessTools.FieldRefAccess<PriorityQueue, SortedDictionary<int, Queue<PathNode>>>("nodes");
            count = AccessTools.FieldRefAccess<PriorityQueue, int>("total_size");
            harmony.Patch(dequeue, prefix: new HarmonyMethod(typeof(PathfindingOptimization), nameof(Dequeue)));
            harmony.Patch(schedule, transpiler: new HarmonyMethod(typeof(PathfindingOptimization), nameof(RegisterScheduleQueue)));
            Console.Error.WriteLine("[Juniboot] NPC schedule queue optimization installed.");
        }
        catch (Exception error)
        {
            harmony.UnpatchAll(patchId);
            Console.Error.WriteLine($"[Juniboot] Pathfinding optimization skipped: {error.Message}");
        }
    }

    private static IEnumerable<CodeInstruction> RegisterScheduleQueue(IEnumerable<CodeInstruction> instructions)
    {
        var items = instructions.ToArray();
        var constructor = AccessTools.Constructor(typeof(PriorityQueue), Type.EmptyTypes);
        var matches = items.Where(item => item.opcode == OpCodes.Newobj && Equals(item.operand, constructor)).ToArray();
        if (matches.Length != 1)
            throw new InvalidOperationException("The schedule pathfinder has a different queue implementation.");
        matches[0].opcode = OpCodes.Call;
        matches[0].operand = AccessTools.DeclaredMethod(typeof(PathfindingOptimization), nameof(CreateScheduleQueue));
        return items;
    }

    private static PriorityQueue CreateScheduleQueue()
    {
        var queue = new PriorityQueue();
        OwnedQueues.Add(queue, Marker);
        return queue;
    }

    private static bool Dequeue(PriorityQueue __instance, ref PathNode? __result)
    {
        if (!OwnedQueues.TryGetValue(__instance, out _))
            return true;
        var buckets = queues(__instance);
        if (count(__instance) == 0 || buckets.Count == 0)
        {
            __result = null;
            return false;
        }

        // Entries within a priority still leave in their original FIFO order.
        using var items = buckets.GetEnumerator();
        if (!items.MoveNext() || items.Current.Value.Count == 0)
            return true;
        var first = items.Current;
        __result = first.Value.Dequeue();
        count(__instance)--;
        if (first.Value.Count == 0)
            buckets.Remove(first.Key);
        return false;
    }
}
