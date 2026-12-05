using Newtonsoft.Json;
using StardewValley;

namespace StardewModdingAPI.Utilities;

public sealed class SDate : IEquatable<SDate>
{
    private const int DaysPerSeason = 28;
    private const int DaysPerYear = 4 * DaysPerSeason;

    public int Day { get; }
    private static readonly string[] Seasons = { "spring", "summer", "fall", "winter" };

    public string SeasonKey => Seasons[SeasonIndex];
    public int SeasonIndex { get; }
    public int Year { get; }
    public DayOfWeek DayOfWeek => (DayOfWeek)(Day % 7);
    public int DaysSinceStart => checked((Year - 1) * DaysPerYear + SeasonIndex * DaysPerSeason + Day);

    [JsonConstructor]
    public SDate(int day, string season, int year)
        : this(day, Array.FindIndex(Seasons, name => name.Equals(season, StringComparison.OrdinalIgnoreCase)), year) { }

    private SDate(int day, int season, int year) : this(day, season, year, allowDayZero: false) { }

    private SDate(int day, int season, int year, bool allowDayZero)
    {
        if (day < (allowDayZero ? 0 : 1) || day > DaysPerSeason)
            throw new ArgumentOutOfRangeException(nameof(day));
        if ((uint)season >= 4)
            throw new ArgumentOutOfRangeException(nameof(season));
        if (year < 1)
            throw new ArgumentOutOfRangeException(nameof(year));
        (Day, SeasonIndex, Year) = (day, season, year);
    }

    public static SDate Now() => new(Game1.dayOfMonth, Array.IndexOf(Seasons, Game1.currentSeason), Math.Max(1, Game1.year), allowDayZero: true);

    public static SDate FromDaysSinceStart(int daysSinceStart)
    {
        if (daysSinceStart < 1)
            throw new ArgumentOutOfRangeException(nameof(daysSinceStart));
        int offset = daysSinceStart - 1;
        return new SDate(offset % DaysPerSeason + 1, offset / DaysPerSeason % 4, offset / DaysPerYear + 1);
    }

    public SDate AddDays(int offset) => offset == 0 ? this : FromDaysSinceStart(checked(DaysSinceStart + offset));
    public bool Equals(SDate? other) => other?.DaysSinceStart == DaysSinceStart;
    public override bool Equals(object? other) => Equals(other as SDate);
    public override int GetHashCode() => DaysSinceStart;
    public override string ToString() => $"{Day} {SeasonKey} Y{Year}";
}
