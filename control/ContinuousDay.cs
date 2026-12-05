using System.Reflection;
using System.Reflection.Emit;
using HarmonyLib;
using Microsoft.Xna.Framework;
using StardewModdingAPI;
using StardewValley;
using StardewValley.Locations;
using StardewValley.Objects;

namespace Juniboot.Control;

internal static class ContinuousDay
{
    private const int VanillaClosing = 2600;
    private const int Dawn = 3000;
    private const string PatchId = "juniboot.continuous-day";

    private sealed record Rollover(Farmer Farmer, GameLocation Location, Vector2 Position);
    private static Rollover? rollover;
    private static NativeMod? owner;
    private static bool finishNight;
    private static bool installed;

    private static bool CanUse => Game1.IsMasterGame && !Game1.IsMultiplayer;
    private static bool Enabled => owner?.Listening == true && CanUse;

    internal static NativeReply Set(NativeMod mod, bool enable)
    {
        if (enable)
        {
            if (!Context.IsWorldReady || !CanUse || (owner is { Listening: true } other && other != mod))
                return NativeReply.Unavailable;
            Install();
            owner = mod;
            finishNight = false;
        }
        else if (owner == mod)
        {
            if (Context.IsWorldReady && Game1.timeOfDay >= VanillaClosing && rollover == null && Enabled)
                finishNight = true;
            else
                owner = null;
        }
        return NativeReply.Ok;
    }

    private static void Install()
    {
        if (installed)
            return;

        var harmony = new Harmony(PatchId);
        try
        {
            // The public method delegates the actual clock logic through Stardew's ModHooks.
            var clock = typeof(Game1).GetNestedTypes(BindingFlags.NonPublic)
                .SelectMany(AccessTools.GetDeclaredMethods)
                .Single(method => method.Name.StartsWith("<performTenMinuteClockUpdate>", StringComparison.Ordinal)
                    && method.ReturnType == typeof(void) && method.GetParameters().Length == 0);
            harmony.Patch(clock, transpiler: Hook(nameof(PatchClock)));
            harmony.Patch(Required(typeof(Game1), nameof(Game1.UpdateOther), typeof(GameTime)),
                postfix: Hook(nameof(AdvanceAtDawn)), transpiler: Hook(nameof(PatchCollapse)));
            harmony.Patch(Required(typeof(Farmer), nameof(Farmer.Update), typeof(GameTime), typeof(GameLocation)),
                transpiler: Hook(nameof(PatchNightHealth)));
            harmony.Patch(Required(typeof(Farmer), nameof(Farmer.dayupdate), typeof(int)),
                prefix: Hook(nameof(KeepVitals)), postfix: Hook(nameof(RestoreVitals)));
            harmony.Patch(Required(typeof(BedFurniture), nameof(BedFurniture.ApplyWakeUpPosition), typeof(Farmer)),
                prefix: Hook(nameof(KeepPosition)));
            harmony.Patch(Required(typeof(Game1), "CleanupReturningToTitle"), prefix: Hook(nameof(Reset)));
            installed = true;
        }
        catch
        {
            harmony.UnpatchAll(PatchId);
            throw;
        }
    }

    private static MethodInfo Required(Type type, string name, params Type[] arguments) =>
        AccessTools.DeclaredMethod(type, name, arguments) ?? throw new MissingMethodException(type.FullName, name);

    private static HarmonyMethod Hook(string name) => new(typeof(ContinuousDay), name);

    private static int ClockLimit() => Enabled ? Dawn : VanillaClosing;
    private static int CollapseTime() => Enabled ? int.MaxValue : VanillaClosing;
    private static int LateCollapseTime() => Enabled ? int.MaxValue : 2800;

    private static IEnumerable<CodeInstruction> PatchClock(IEnumerable<CodeInstruction> instructions)
    {
        var code = instructions.ToList();
        var minimum = Required(typeof(Math), nameof(Math.Min), typeof(int), typeof(int));
        int caps = 0, warnings = 0, lateCollapse = 0;
        for (int i = 0; i < code.Count; i++)
        {
            if (code[i].LoadsConstant(VanillaClosing))
            {
                if (i + 1 < code.Count && code[i + 1].Calls(minimum))
                {
                    Replace(code[i], nameof(ClockLimit));
                    caps++;
                }
                else
                {
                    Replace(code[i], nameof(CollapseTime));
                    warnings++;
                }
            }
            else if (code[i].LoadsConstant(2800))
            {
                Replace(code[i], nameof(LateCollapseTime));
                lateCollapse++;
            }
        }
        if (caps != 1 || warnings != 1 || lateCollapse != 1)
            throw new InvalidDataException($"Unexpected Stardew clock layout ({caps}/{warnings}/{lateCollapse}).");
        return code;
    }

    private static IEnumerable<CodeInstruction> PatchCollapse(IEnumerable<CodeInstruction> instructions) =>
        PatchThreshold(instructions, nameof(CollapseTime));

    private static IEnumerable<CodeInstruction> PatchNightHealth(IEnumerable<CodeInstruction> instructions) =>
        PatchThreshold(instructions, nameof(ClockLimit));

    private static IEnumerable<CodeInstruction> PatchThreshold(IEnumerable<CodeInstruction> instructions, string replacement)
    {
        var code = instructions.ToList();
        var clock = AccessTools.Field(typeof(Game1), nameof(Game1.timeOfDay));
        int hits = 0;
        for (int i = 1; i < code.Count; i++)
        {
            if (code[i - 1].LoadsField(clock) && code[i].LoadsConstant(VanillaClosing))
            {
                Replace(code[i], replacement);
                hits++;
            }
        }
        if (hits != 1)
            throw new InvalidDataException($"Unexpected Stardew time check ({replacement}: {hits}).");
        return code;
    }

    private static void Replace(CodeInstruction instruction, string name)
    {
        instruction.opcode = OpCodes.Call;
        instruction.operand = Required(typeof(ContinuousDay), name);
    }

    private static void AdvanceAtDawn()
    {
        if (!Enabled || Game1.timeOfDay < Dawn || rollover != null || Game1.newDay
            || !Context.IsWorldReady || Game1.eventUp || Game1.dialogueUp || Game1.killScreen
            || Game1.locationRequest != null || Game1.activeClickableMenu != null
            || Game1.fadeToBlack || Game1.globalFade || Game1.farmEvent != null
            || Game1.player is not { CanMove: true } player || player.UsingTool || player.isInBed.Value
            || Game1.currentLocation is not { } location)
            return;

        // A generated floor is retired with the old day. Leave by the normal warp path before rollover.
        if (MineShaft.IsGeneratedLevel(location.NameOrUniqueName) || VolcanoDungeon.IsGeneratedLevel(location.NameOrUniqueName))
        {
            var farm = Game1.getFarm();
            var tile = farm.GetMainFarmHouseEntry();
            Game1.warpFarmer(farm.NameOrUniqueName, tile.X, tile.Y, false);
            return;
        }

        rollover = new(player, location, player.Position);
        Game1.saveOnNewDay = true;
        Game1.NewDay(0f);
        // A standing player leaves NewDay without a bed fade. Enter the normal
        // simulation and save phase directly, with no sleep or pass-out animation.
        Game1.newDayAfterFade(Finish);
    }

    private static bool KeepPosition(Farmer __0)
    {
        if (rollover is not { } morning || morning.Farmer != __0)
            return true;
        __0.currentLocation = morning.Location;
        __0.Position = morning.Position;
        return false;
    }

    private static void KeepVitals(Farmer __instance, out (bool Preserve, float Stamina, int Health) __state) =>
        __state = (rollover?.Farmer == __instance, __instance.Stamina, __instance.health);

    private static void RestoreVitals(Farmer __instance, (bool Preserve, float Stamina, int Health) __state)
    {
        if (!__state.Preserve)
            return;
        __instance.Stamina = __state.Stamina;
        __instance.health = __state.Health;
    }

    private static void Finish()
    {
        rollover = null;
        if (finishNight)
            owner = null;
        finishNight = false;
    }

    private static void Reset()
    {
        owner = null;
        finishNight = false;
        rollover = null;
    }
}
