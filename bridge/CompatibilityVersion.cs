using System.Globalization;
using System.Text.RegularExpressions;

namespace StardewModdingAPI;

public interface ISemanticVersion : IComparable<ISemanticVersion>, IEquatable<ISemanticVersion>
{
    int MajorVersion { get; }
    int MinorVersion { get; }
    int PatchVersion { get; }
    string? PrereleaseTag { get; }
    string? BuildMetadata { get; }
    bool IsPrerelease();
    bool IsOlderThan(ISemanticVersion? other);
    bool IsOlderThan(string? other);
    bool IsNewerThan(ISemanticVersion? other);
    bool IsNewerThan(string? other);
    bool IsBetween(ISemanticVersion? min, ISemanticVersion? max);
    bool IsBetween(string? min, string? max);
    bool IsNonStandard();
    string ToString();
}

public sealed class SemanticVersion : ISemanticVersion
{
    private static readonly Regex Pattern = new(
        @"^([0-9]+)(?:\.([0-9]+)(?:\.([0-9]+)(?:\.([0-9]+))?)?)?(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?(?:\+([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$",
        RegexOptions.CultureInvariant);
    private static readonly char[] TagSeparators = { '.', '-' };
    private readonly Version version;

    public SemanticVersion(string version) : this(version, false) { }

    public SemanticVersion(string version, bool allowNonStandard)
    {
        ArgumentNullException.ThrowIfNull(version);
        var match = Pattern.Match(version.Trim());
        if (!match.Success)
            throw new FormatException($"Invalid version '{version}'.");
        int Part(int number) => match.Groups[number].Success
            ? int.Parse(match.Groups[number].ValueSpan, NumberStyles.None, CultureInfo.InvariantCulture)
            : 0;
        int revision = Part(4);
        if (!allowNonStandard && revision != 0)
            throw new FormatException($"Four-part version '{version}' needs nonstandard version support.");
        this.version = new Version(Part(1), Part(2), Part(3), revision);
        PrereleaseTag = match.Groups[5].Success ? match.Groups[5].Value : null;
        BuildMetadata = match.Groups[6].Success ? match.Groups[6].Value : null;
    }

    public SemanticVersion(int major, int minor, int patch, string? prereleaseTag = null, string? buildMetadata = null)
        : this(major, minor, patch, 0, prereleaseTag, buildMetadata) { }

    public SemanticVersion(int major, int minor, int patch, int platformRelease, string? prereleaseTag = null,
        string? buildMetadata = null)
    {
        version = new Version(major, minor, patch, platformRelease);
        PrereleaseTag = NormalizeTag(prereleaseTag);
        BuildMetadata = NormalizeTag(buildMetadata);
    }

    public int MajorVersion => version.Major;
    public int MinorVersion => version.Minor;
    public int PatchVersion => version.Build;
    public int PlatformRelease => version.Revision;
    public string? PrereleaseTag { get; }
    public string? BuildMetadata { get; }

    public bool IsPrerelease() => PrereleaseTag != null;
    public bool IsNonStandard() => PlatformRelease != 0;
    public bool IsOlderThan(ISemanticVersion? other) => CompareTo(other) < 0;
    public bool IsOlderThan(string? other) => IsOlderThan(ParseOptional(other));
    public bool IsNewerThan(ISemanticVersion? other) => CompareTo(other) > 0;
    public bool IsNewerThan(string? other) => IsNewerThan(ParseOptional(other));
    public bool IsBetween(ISemanticVersion? min, ISemanticVersion? max) => CompareTo(min) >= 0 && CompareTo(max) <= 0;
    public bool IsBetween(string? min, string? max) => IsBetween(ParseOptional(min), ParseOptional(max));

    public int CompareTo(ISemanticVersion? other)
    {
        if (other == null)
            return 1;
        var otherCore = other is SemanticVersion known ? known.version : new Version(other.MajorVersion,
            other.MinorVersion, other.PatchVersion, 0);
        int result = version.CompareTo(otherCore);
        return result != 0 ? Math.Sign(result) : CompareTags(PrereleaseTag, other.PrereleaseTag);
    }

    private static int CompareTags(string? left, string? right)
    {
        if (string.Equals(left, right, StringComparison.OrdinalIgnoreCase))
            return 0;
        if (left == null || right == null)
            return left == null ? 1 : -1;
        var a = left.Split(TagSeparators);
        var b = right.Split(TagSeparators);
        for (int i = 0; i < Math.Min(a.Length, b.Length); i++)
        {
            bool aUnofficial = a[i].Equals("unofficial", StringComparison.OrdinalIgnoreCase);
            bool bUnofficial = b[i].Equals("unofficial", StringComparison.OrdinalIgnoreCase);
            if (aUnofficial != bUnofficial)
                return aUnofficial ? -1 : 1;
            int result = int.TryParse(a[i], NumberStyles.None, CultureInfo.InvariantCulture, out int aNumber)
                && int.TryParse(b[i], NumberStyles.None, CultureInfo.InvariantCulture, out int bNumber)
                ? aNumber.CompareTo(bNumber)
                : string.Compare(a[i], b[i], StringComparison.OrdinalIgnoreCase);
            if (result != 0)
                return Math.Sign(result);
        }
        return a.Length.CompareTo(b.Length);
    }

    public bool Equals(ISemanticVersion? other) => other != null && CompareTo(other) == 0;
    public override bool Equals(object? obj) => obj is ISemanticVersion other && Equals(other);
    // Prerelease parts may compare equal across spelling and separator changes.
    public override int GetHashCode() => version.GetHashCode();
    public override string ToString()
    {
        string core = version.ToString(IsNonStandard() ? 4 : 3);
        return core + (PrereleaseTag == null ? "" : "-" + PrereleaseTag)
            + (BuildMetadata == null ? "" : "+" + BuildMetadata);
    }

    internal static ISemanticVersion? ParseOptional(string? value) => value == null ? null : new SemanticVersion(value, true);

    private static string? NormalizeTag(string? value)
    {
        value = value?.Trim();
        return string.IsNullOrEmpty(value) ? null : value;
    }
}
