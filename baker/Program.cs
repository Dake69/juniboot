using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.Loader;
using System.Text.Json;
using Mono.Cecil;
using Mono.Cecil.Cil;

internal static class Program
{
    private const string Prefix = "Juniboot.Baked.";

    private static int Main(string[] args)
    {
        try
        {
            if (args.Length == 2 && args[0] == "--validate-json")
            {
                ValidatePackageJson(args[1]);
                return 0;
            }
            if (args.Length != 1)
                throw new ArgumentException("Expected a bake input file.");
            string directory = Path.GetDirectoryName(Path.GetFullPath(args[0]))!;
            AssemblyLoadContext.Default.LoadFromAssemblyPath(Path.Combine(directory, "Mono.Cecil.dll"));
            Bake(JsonSerializer.Deserialize<BakeInput>(File.ReadAllText(args[0]))
                ?? throw new InvalidDataException("Missing bake input."));
            return 0;
        }
        catch (Exception error)
        {
            Console.Error.WriteLine($"[Juniboot Bake] {error}");
            return 1;
        }
    }

    private static void ValidatePackageJson(string input)
    {
        var stage = Path.GetDirectoryName(Path.GetFullPath(input))!;
        var bridge = AssemblyLoadContext.Default.LoadFromAssemblyPath(Path.Combine(stage, "Juniboot.Bridge.dll"));
        using var resource = bridge.GetManifestResourceStream("Juniboot.Json")
            ?? throw new InvalidDataException("Missing runtime JSON parser.");
        var json = AssemblyLoadContext.Default.LoadFromStream(resource);
        var parse = json.GetType("Newtonsoft.Json.Linq.JToken", throwOnError: true)!
            .GetMethod("Parse", new[] { typeof(string) })!;
        var paths = JsonSerializer.Deserialize<string[]>(File.ReadAllText(input))
            ?? throw new InvalidDataException("Missing JSON input paths.");
        foreach (string path in paths)
        {
            try { parse.Invoke(null, new object[] { File.ReadAllText(path) }); }
            catch (Exception error) { throw new InvalidDataException($"{path}: {error.GetBaseException().Message}"); }
        }
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static void Bake(BakeInput input)
    {
        if (input.Compatibility is { Length: > 0 } files)
        {
            using var bridge = ModuleDefinition.ReadModule(
                input.Resources.Single(resource => resource.Name == Prefix + "Bridge").Path);
            var failures = new List<string>();
            foreach (string file in files)
            {
                try { Compatibility.Retarget(file, bridge); }
                catch (InvalidDataException error) { failures.Add(error.Message); }
            }
            if (failures.Count != 0)
                throw new InvalidDataException(string.Join(Environment.NewLine, failures));
        }
        using var module = ModuleDefinition.ReadModule(input.Game, new ReaderParameters { InMemory = true });
        var entry = module.EntryPoint ?? throw new InvalidDataException("Stardew has no managed entry point.");
        if (!entry.HasBody || entry.Body.Instructions.Count == 0 || !entry.IsStatic || module.Assembly.Name.HasPublicKey)
            throw new InvalidDataException("Expected an unsigned Stardew image with a managed entry point.");
        if (module.Resources.Any(resource => resource.Name.StartsWith(Prefix, StringComparison.Ordinal)))
            throw new InvalidDataException("Select the original Stardew installation as the input.");

        foreach (var resource in input.Resources)
        {
            if (!resource.Name.StartsWith(Prefix, StringComparison.Ordinal))
                throw new InvalidDataException("Invalid baked resource name.");
            module.Resources.Add(new EmbeddedResource(resource.Name, Mono.Cecil.ManifestResourceAttributes.Private,
                File.ReadAllBytes(resource.Path)));
        }

        AddBootCall(module, entry);
        module.Write(input.Output);
    }

    private static void AddBootCall(ModuleDefinition module, MethodDefinition entry)
    {
        var boot = new MethodDefinition("JunibootInitialize", Mono.Cecil.MethodAttributes.Static
            | Mono.Cecil.MethodAttributes.Private, module.TypeSystem.Void);
        entry.DeclaringType.Methods.Add(boot);
        var body = boot.Body;
        body.InitLocals = true;
        var buffer = new VariableDefinition(module.ImportReference(typeof(MemoryStream)));
        var bridge = new VariableDefinition(module.ImportReference(typeof(Assembly)));
        body.Variables.Add(buffer);
        body.Variables.Add(bridge);
        var il = body.GetILProcessor();

        il.Emit(OpCodes.Newobj, module.ImportReference(typeof(MemoryStream).GetConstructor(Type.EmptyTypes)!));
        il.Emit(OpCodes.Stloc, buffer);
        il.Emit(OpCodes.Call, Import(typeof(Assembly), nameof(Assembly.GetExecutingAssembly)));
        il.Emit(OpCodes.Ldstr, Prefix + "Bridge");
        il.Emit(OpCodes.Callvirt, Import(typeof(Assembly), nameof(Assembly.GetManifestResourceStream), typeof(string)));
        il.Emit(OpCodes.Ldloc, buffer);
        il.Emit(OpCodes.Callvirt, Import(typeof(Stream), nameof(Stream.CopyTo), typeof(Stream)));
        il.Emit(OpCodes.Ldloc, buffer);
        il.Emit(OpCodes.Ldc_I4_0);
        il.Emit(OpCodes.Conv_I8);
        il.Emit(OpCodes.Callvirt, module.ImportReference(typeof(MemoryStream).GetProperty(nameof(Stream.Position))!.SetMethod!));
        il.Emit(OpCodes.Call, module.ImportReference(typeof(AssemblyLoadContext).GetProperty(nameof(AssemblyLoadContext.Default))!.GetMethod!));
        il.Emit(OpCodes.Ldloc, buffer);
        il.Emit(OpCodes.Callvirt, Import(typeof(AssemblyLoadContext), nameof(AssemblyLoadContext.LoadFromStream), typeof(Stream)));
        il.Emit(OpCodes.Stloc, bridge);
        il.Emit(OpCodes.Ldloc, buffer);
        il.Emit(OpCodes.Callvirt, Import(typeof(Stream), nameof(Stream.Dispose)));
        il.Emit(OpCodes.Ldloc, bridge);
        il.Emit(OpCodes.Ldstr, "Juniboot.BakedEntry");
        il.Emit(OpCodes.Callvirt, Import(typeof(Assembly), nameof(Assembly.GetType), typeof(string)));
        il.Emit(OpCodes.Ldstr, "Initialize");
        il.Emit(OpCodes.Callvirt, Import(typeof(Type), nameof(Type.GetMethod), typeof(string)));
        il.Emit(OpCodes.Ldnull);
        il.Emit(OpCodes.Ldnull);
        il.Emit(OpCodes.Callvirt, Import(typeof(MethodBase), nameof(MethodBase.Invoke), typeof(object), typeof(object[])));
        il.Emit(OpCodes.Pop);
        il.Emit(OpCodes.Ret);

        var entryIl = entry.Body.GetILProcessor();
        entryIl.InsertBefore(entry.Body.Instructions[0], entryIl.Create(OpCodes.Call, boot));

        MethodReference Import(Type type, string name, params Type[] parameters) =>
            module.ImportReference(type.GetMethod(name, parameters)
                ?? throw new MissingMethodException(type.FullName, name));
    }

    private sealed record BakeInput(string Game, string Output, ResourceInput[] Resources, string[]? Compatibility);
    private sealed record ResourceInput(string Name, string Path);
}
