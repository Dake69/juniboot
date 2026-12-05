using Mono.Cecil;

internal static class Compatibility
{
    private static bool IsUpstream(IMetadataScope scope) =>
        scope.Name is "StardewModdingAPI" or "SMAPI.Toolkit" or "SMAPI.Toolkit.CoreInterfaces";

    internal static void Retarget(string file, ModuleDefinition bridge)
    {
        using var resolver = new DefaultAssemblyResolver();
        resolver.AddSearchDirectory(Path.GetDirectoryName(bridge.FileName)!);
        resolver.AddSearchDirectory(Path.GetDirectoryName(Path.GetFullPath(file))!);
        ModuleDefinition module;
        try
        {
            module = ModuleDefinition.ReadModule(file, new ReaderParameters { InMemory = true, AssemblyResolver = resolver });
        }
        catch (BadImageFormatException) { return; }
        using (module)
        {
            var oldAssemblies = module.AssemblyReferences.Where(IsUpstream).ToArray();
            if (oldAssemblies.Length == 0)
                return;
            if (module.Assembly.Name.HasPublicKey)
                throw new InvalidDataException($"Cannot adapt signed assembly {Path.GetFileName(file)}.");

            var references = module.GetTypeReferences().Where(type => IsUpstream(type.Scope)).ToArray();
            var missing = references.Where(type => bridge.GetType(type.FullName) == null)
                .Select(type => type.FullName)
                .Concat(module.GetMemberReferences()
                    .Where(member => IsUpstream(member.DeclaringType.Scope) && !HasMember(member, bridge))
                    .Select(member => member.FullName))
                .Distinct(StringComparer.Ordinal)
                .OrderBy(name => name, StringComparer.Ordinal)
                .ToArray();
            if (missing.Length != 0)
                throw new InvalidDataException(
                    $"{Path.GetFileName(file)} requires {missing.Length} unsupported compatibility contracts:{Environment.NewLine}"
                    + string.Join(Environment.NewLine, missing.Take(12)));

            string identity = bridge.Assembly.Name.FullName;
            var replacement = module.AssemblyReferences.FirstOrDefault(reference => reference.FullName == identity);
            if (replacement == null)
            {
                replacement = AssemblyNameReference.Parse(identity);
                module.AssemblyReferences.Add(replacement);
            }
            foreach (var type in references.Where(type => type.DeclaringType == null))
                type.Scope = replacement;
            foreach (var old in oldAssemblies)
                module.AssemblyReferences.Remove(old);
            string output = file + "." + Guid.NewGuid().ToString("N") + ".tmp";
            try
            {
                module.Write(output);
                File.Move(output, file, overwrite: true);
            }
            finally
            {
                File.Delete(output);
            }
        }
    }

    private static bool HasMember(MemberReference member, ModuleDefinition bridge)
    {
        var type = bridge.GetType(member.DeclaringType.GetElementType().FullName);
        return member switch
        {
            MethodReference method => type?.Methods.Any(candidate =>
                candidate.Name == method.Name && candidate.HasThis == method.HasThis
                && candidate.GenericParameters.Count == method.GenericParameters.Count
                && SameType(candidate.ReturnType, method.ReturnType)
                && candidate.Parameters.Count == method.Parameters.Count
                && candidate.Parameters.Zip(method.Parameters).All(pair =>
                    SameType(pair.First.ParameterType, pair.Second.ParameterType))) == true,
            FieldReference field => type?.Fields.Any(candidate =>
                candidate.Name == field.Name && SameType(candidate.FieldType, field.FieldType)) == true,
            _ => false,
        };
    }

    private static bool SameType(TypeReference left, TypeReference right)
    {
        if (left is GenericParameter || right is GenericParameter)
            return left is GenericParameter a && right is GenericParameter b
                && a.Type == b.Type && a.Position == b.Position;
        if (left is GenericInstanceType || right is GenericInstanceType)
            return left is GenericInstanceType a && right is GenericInstanceType b
                && SameType(a.ElementType, b.ElementType)
                && a.GenericArguments.Count == b.GenericArguments.Count
                && a.GenericArguments.Zip(b.GenericArguments).All(pair => SameType(pair.First, pair.Second));
        if (left is ArrayType || right is ArrayType)
            return left is ArrayType a && right is ArrayType b
                && a.IsVector == b.IsVector && a.Rank == b.Rank && SameType(a.ElementType, b.ElementType);
        if (left is ByReferenceType || right is ByReferenceType)
            return left is ByReferenceType a && right is ByReferenceType b && SameType(a.ElementType, b.ElementType);
        return left.FullName == right.FullName;
    }
}
