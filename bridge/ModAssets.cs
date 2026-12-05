using StardewModdingAPI.Events;

namespace Juniboot;

/// <summary>Register exact asset targets for a Juniboot mod during initialization.</summary>
public static class ModAssets
{
    internal static Func<string, bool>? RequestInvalidation;

    public static void Load<T>(string assetName, Func<T> loader, int priority = 0) where T : notnull
    {
        ArgumentNullException.ThrowIfNull(loader);
        Register(new(AssetKey(assetName), typeof(T), priority, () => loader(), null));
    }

    public static void Edit<T>(string assetName, Action<T> edit, int priority = 0) where T : notnull
    {
        ArgumentNullException.ThrowIfNull(edit);
        Register(new(AssetKey(assetName), typeof(T), priority, null, value => edit((T)value)));
    }

    /// <summary>Refresh the specified game asset after a mod setting or local input changes.</summary>
    public static bool Invalidate(string assetName) =>
        Volatile.Read(ref RequestInvalidation)?.Invoke(AssetKey(assetName)) ?? false;

    private static void Register(AssetRegistration asset)
    {
        var registration = ModSettings.Registration
            ?? throw new InvalidOperationException("Register asset targets during mod initialization.");
        registration.Assets.Add(asset);
    }

    private static string AssetKey(string name)
    {
        if (string.IsNullOrWhiteSpace(name) || !StardewModdingAPI.Utilities.PathUtilities.IsSafeRelativePath(name))
            throw new ArgumentException("Expected a game-relative asset name.", nameof(name));
        return PackageFiles.Normalize(AssetName.Normalize(name));
    }
}

internal sealed record AssetRegistration(string Name, Type Type, int Priority,
    Func<object>? Load, Action<object>? Edit);

internal sealed partial class CompatibilitySession
{
    private readonly Dictionary<string, List<(AssetRegistration Asset, string Owner, StardewModdingAPI.IMonitor Monitor)>> assetTargets =
        new(StringComparer.OrdinalIgnoreCase);

    internal bool HasAssetTargets => assetTargets.Count > 0;

    internal void RegisterAssets(string owner, IReadOnlyList<AssetRegistration> registrations)
    {
        if (registrations.Count == 0)
            return;
        var monitor = new Monitor(owner);
        foreach (var registration in registrations)
        {
            if (!assetTargets.TryGetValue(registration.Name, out var targets))
                assetTargets.Add(registration.Name, targets = new());
            targets.Add((registration, owner, monitor));
        }
    }

    internal void RefreshRegisteredAssets()
    {
        if (GameContent is { } content && HasAssetTargets)
            content.InvalidateCache(asset => assetTargets.ContainsKey(asset.NameWithoutLocale.Name));
    }

    private void AddRegisteredAssets(AssetRequest request)
    {
        if (!assetTargets.TryGetValue(request.Info.NameWithoutLocale.Name, out var targets))
            return;
        foreach (var (asset, owner, monitor) in targets)
        {
            if (asset.Load is { } load && request.Info.DataType.IsAssignableFrom(asset.Type))
                request.Loads.Add((load, (AssetLoadPriority)asset.Priority, monitor, owner));
            if (asset.Edit is { } edit && asset.Type.IsAssignableFrom(request.Info.DataType))
                request.Edits.Add((data => edit(data.Data), (AssetEditPriority)asset.Priority, monitor, owner));
        }
    }
}
