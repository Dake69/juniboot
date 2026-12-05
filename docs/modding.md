# Develop a Juniboot mod

## Create a managed package

Build your library for `net6.0`. Put `juniboot.json`, the compiled entry assembly, and any private files together. For managed and native dependencies, include the appropriate `.deps.json` and the files it references. In your build, reference the `Juniboot.Bridge` project or DLL to use its API. The loader provides the bridge at runtime.

```json
{
  "id": "Author.Workshop",
  "name": "Workshop",
  "version": "1.0.0",
  "entryDll": "Workshop.dll",
  "entryType": "Workshop.Entry",
  "dependencies": [{ "id": "Author.Core", "minVersion": "1.2.0" }]
}
```

Expose `public static void Initialize()` on the type named in the manifest. Juniboot calls it before Stardew's entry point continues. Use it to register your mod and defer access to the game world until the appropriate game event. Required dependencies initialize first. IDs are case-insensitive, and versions use SemVer. Entry files and texture sources must resolve inside the package directory.

The baked runtime normally loads your entry DLL from a resource in the copied `Stardew Valley.dll`. This preserves separate assembly identities and per-mod dependency resolution. If your mod uses `Assembly.Location` to find configuration or assets, add `"loadFromDisk": true` at the top level of its manifest. The same baked game then loads that entry from its private package directory. The baker accepts compiled DLLs. Build your C# project before packaging it. [Complete Hello package](../examples/Hello/Entry.cs)

## Register settings and windows

Register persistent options in `Initialize()`. Store the returned `ModSetting<T>` and read `Value` where the mod needs it.

```csharp
using Juniboot;

var showGreeting = ModSettings.Toggle("showGreeting", "Print greeting", true);
var count = ModSettings.Integer("count", "Greeting count", 1, 1, 5);
```

Use `ModMenu.Create` to build a standalone window. Add a text row, an action button, a toggle, or a bounded integer. `ModMenu.Register` adds the built window to your mod's F8 page. Call `window.TryShow()` during play to queue the same window directly.

```csharp
using Juniboot;

bool preview = true;
int count = 1;
var window = ModMenu.Create("My workshop")
    .Text("Preview settings")
    .Toggle("Show preview", () => preview, value => preview = value)
    .Integer("Count", 1, 5, () => count, value => count = value)
    .Button("Print count", () => Console.WriteLine(count))
    .Build();
ModMenu.Register(window);
```

`TryShow()` returns whether the request was queued. The game UI thread opens it at the title screen, on the farm, or on top of another Juniboot window. If another menu or an event blocks it, the log records why. Keep callbacks short. Read callbacks run when the window opens and after actions, and the mod owns values bound through the builder. Use `ModSettings` for fields you want Juniboot to persist per profile.

## Register asset providers and edits

Register exact game asset names during `Initialize()`. Juniboot calls a matching provider when Stardew requests the asset. A provider with a higher `priority` wins if several mods supply it. Compatible edits apply in ascending priority order.

```csharp
using System.Collections.Generic;
using Juniboot;

ModAssets.Load("Mods/Author.Workshop/Recipes",
    () => new Dictionary<string, string> { ["Sign"] = "Wood" });
ModAssets.Edit<Dictionary<string, string>>("Mods/Author.Workshop/Recipes",
    recipes => recipes["Sign"] = "Hardwood");
```

Call `ModAssets.Invalidate("Mods/Author.Workshop/Recipes")` on the game thread after a setting or input changes. The next request runs the registered provider and edits again. [Live reload and asset diagnostics](development.md)

## Replace an existing texture

A texture-only package contains a manifest and static PNGs. For a hybrid mod, put `textures` alongside `entryDll` and `entryType`. Use the game's asset name without the `Content/` prefix or `.xnb` suffix. Match the size and layout of the original sheets.

```json
{
  "id": "Author.Portraits",
  "name": "Portraits",
  "version": "1.0.0",
  "textures": [
    { "target": "Portraits/Abigail", "png": "assets/abigail.png" }
  ]
}
```

For Stardew 1.6.15, `Portraits/Abigail` is 128 × 320. For a localized texture, use the complete asset name, such as `Minigames/TitleButtons.ru-RU`. The compiler supports full replacements for existing `Texture2D` assets, including portraits, sprites, tilesheets, and UI sheets. Each PNG can contain up to 16 megapixels. The builder checks dimensions and premultiplies alpha while compiling the native resource.

If two mods replace the same texture, the last one in the resolved order wins. The build log identifies both. A malformed package or failed texture compilation stops a baked build before publication. A successfully baked texture is part of the generated game, so it remains there even if the package's managed entry later fails at startup. Rebuild with the desired package selection to change baked textures.

The development launch path mounts replacements in one memory bundle and supports up to 128 MiB of compiled texture data. Baked builds store each replacement as a native XNB in `Content` and use Stardew's regular content cache. [Build guide](builds.md)
