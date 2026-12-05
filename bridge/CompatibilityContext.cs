namespace StardewModdingAPI
{
    public enum GamePlatform { Android, Linux, Mac, Windows }

    public static class Constants
    {
        // The ABI revision these contracts target. Mod assembly compatibility is checked during baking.
        public static ISemanticVersion ApiVersion { get; } = new SemanticVersion(4, 5, 2, buildMetadata: "juniboot");
        public static GamePlatform TargetPlatform { get; } = OperatingSystem.IsMacOS() ? GamePlatform.Mac :
            OperatingSystem.IsWindows() ? GamePlatform.Windows : OperatingSystem.IsAndroid() ? GamePlatform.Android : GamePlatform.Linux;
        public static string GamePath { get; } = Path.TrimEndingDirectorySeparator(AppContext.BaseDirectory);
        public static string? SaveFolderName => Context.World?.GetSaveFolder()?.Name;
        public static string? CurrentSavePath => Context.World?.GetSaveFolder() is { Exists: true } folder ? folder.FullName : null;
    }

    public static class Context
    {
        internal static Juniboot.ICompatibilityWorld? World { get; set; }
        public static bool IsGameLaunched { get; internal set; }
        public static bool IsWorldReady => World?.IsWorldReady == true;
        public static bool IsPlayerFree => World?.IsPlayerFree == true;
        public static bool CanPlayerMove => World?.CanPlayerMove == true;
        public static int ScreenId => World?.ScreenId ?? 0;
        public static bool IsMainPlayer => World?.IsMainPlayer != false;
        public static bool IsSplitScreen => World?.IsSplitScreen == true;
        public static bool IsMultiplayer => World?.IsMultiplayer == true;
        public static bool HasRemotePlayers => World?.HasRemotePlayers == true;
        public static bool IsOnHostComputer => World?.IsOnHostComputer != false;
        public static bool HasScreenId(int id) => World?.HasScreenId(id) ?? id == 0;
    }
}

namespace StardewModdingAPI.Utilities
{
    public class PerScreen<T>
    {
        private readonly Func<T> create;
        private readonly Dictionary<int, T> values = new();

        public PerScreen() : this(() => default!) { }
        public PerScreen(Func<T> createNewState) => create = createNewState ?? throw new ArgumentNullException(nameof(createNewState));

        public T Value
        {
            get => GetValueForScreen(Context.ScreenId);
            set => SetValueForScreen(Context.ScreenId, value);
        }

        public T GetValueForScreen(int screenId)
        {
            if (values.TryGetValue(screenId, out var value))
                return value;
            value = create();
            values[screenId] = value;
            return value;
        }

        public void SetValueForScreen(int screenId, T value) => values[screenId] = value;
        public void ResetAllScreens() => values.Clear();
        public bool IsActiveForScreen() => values.ContainsKey(Context.ScreenId);

        public IEnumerable<KeyValuePair<int, T>> GetActiveValues()
        {
            var active = values.ToArray();
            foreach (var item in active)
            {
                if (!Context.HasScreenId(item.Key))
                    values.Remove(item.Key);
            }
            return values.ToArray();
        }
    }
}

namespace Juniboot
{
    internal interface ICompatibilityWorld
    {
        bool IsWorldReady { get; }
        bool IsPlayerFree { get; }
        bool CanPlayerMove { get; }
        int ScreenId { get; }
        bool IsMainPlayer { get; }
        bool IsSplitScreen { get; }
        bool IsMultiplayer { get; }
        bool HasRemotePlayers { get; }
        bool IsOnHostComputer { get; }
        bool HasScreenId(int id);
        DirectoryInfo? GetSaveFolder();
        string? ReadSaveValue(string key);
        void WriteSaveValue(string key, string? value);
    }
}
