namespace Juniboot.Examples.Hello;

public static class Entry
{
    public static ModSetting<bool> ShowGreeting { get; private set; } = null!;
    public static ModSetting<int> GreetingCount { get; private set; } = null!;
    private static bool PreviewEnabled = true;
    private static int PreviewCount = 1;

    public static void Initialize()
    {
        ShowGreeting = ModSettings.Toggle("showGreeting", "Print greeting at startup", true);
        GreetingCount = ModSettings.Integer("greetingCount", "Greeting count", 1, 1, 5);
        Console.WriteLine($"[Hello] Juniboot mod initialized inside {Environment.ProcessPath}");
        if (ShowGreeting.Value)
        {
            for (int i = 0; i < GreetingCount.Value; i++)
                Console.WriteLine("[Hello] Welcome to Stardew Valley!");
        }

        var preview = ModMenu.Create("Greeting preview", "Hello example")
            .Text("These values are specific to this window.")
            .Toggle("Show greeting", () => PreviewEnabled, value => PreviewEnabled = value)
            .Integer("Greeting count", 1, 5, () => PreviewCount, value => PreviewCount = value)
            .Button("Print preview", () =>
            {
                if (PreviewEnabled)
                    Console.WriteLine($"[Hello] Preview count: {PreviewCount}");
            })
            .Build();
        ModMenu.Register(ModMenu.Create("Hello workshop")
            .Text("A window built with Juniboot.")
            .Button("Open preview", () => preview.TryShow())
            .Build());
    }
}
