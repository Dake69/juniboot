using System.Reflection;

namespace StardewModdingAPI
{
    public interface IReflectionHelper
    {
        IReflectedField<T> GetField<T>(object target, string name, bool required = true);
        IReflectedField<T> GetField<T>(Type type, string name, bool required = true);
        IReflectedProperty<T> GetProperty<T>(object target, string name, bool required = true);
        IReflectedProperty<T> GetProperty<T>(Type type, string name, bool required = true);
        IReflectedMethod GetMethod(object target, string name, bool required = true);
        IReflectedMethod GetMethod(Type type, string name, bool required = true);
    }

    public interface IReflectedField<T>
    {
        FieldInfo FieldInfo { get; }
        T GetValue();
        void SetValue(T value);
    }

    public interface IReflectedProperty<T>
    {
        PropertyInfo PropertyInfo { get; }
        T GetValue();
        void SetValue(T value);
    }

    public interface IReflectedMethod
    {
        MethodInfo MethodInfo { get; }
        T Invoke<T>(params object?[] arguments);
        void Invoke(params object?[] arguments);
    }
}

namespace Juniboot
{
    using StardewModdingAPI;

    internal sealed class CompatibilityReflection : IReflectionHelper
    {
        internal static readonly CompatibilityReflection Instance = new();

        public IReflectedField<T> GetField<T>(object target, string name, bool required = true)
        {
            ArgumentNullException.ThrowIfNull(target);
            return GetField<T>(target.GetType(), target, name, required);
        }

        public IReflectedField<T> GetField<T>(Type type, string name, bool required = true) =>
            GetField<T>(type, null, name, required);

        public IReflectedProperty<T> GetProperty<T>(object target, string name, bool required = true)
        {
            ArgumentNullException.ThrowIfNull(target);
            return GetProperty<T>(target.GetType(), target, name, required);
        }

        public IReflectedProperty<T> GetProperty<T>(Type type, string name, bool required = true) =>
            GetProperty<T>(type, null, name, required);

        public IReflectedMethod GetMethod(object target, string name, bool required = true)
        {
            ArgumentNullException.ThrowIfNull(target);
            return GetMethod(target.GetType(), target, name, required);
        }

        public IReflectedMethod GetMethod(Type type, string name, bool required = true) =>
            GetMethod(type, null, name, required);

        private static IReflectedField<T> GetField<T>(Type type, object? target, string name, bool required) =>
            Find(type, target, name, required, static (declaring, n, flags) => declaring.GetField(n, flags)) is { } field
                ? new Field<T>(field, target) : null!;

        private static IReflectedProperty<T> GetProperty<T>(Type type, object? target, string name, bool required) =>
            Find(type, target, name, required, static (declaring, n, flags) => declaring.GetProperty(n, flags)) is { } property
                ? new Property<T>(property, target) : null!;

        private static IReflectedMethod GetMethod(Type type, object? target, string name, bool required) =>
            Find(type, target, name, required, static (declaring, n, flags) => declaring.GetMethod(n, flags)) is { } method
                ? new Method(method, target) : null!;

        private static T? Find<T>(Type type, object? target, string name, bool required,
            Func<Type, string, BindingFlags, T?> select) where T : MemberInfo
        {
            ArgumentNullException.ThrowIfNull(type);
            ArgumentNullException.ThrowIfNull(name);
            var scope = target == null ? BindingFlags.Static : BindingFlags.Instance;
            var flags = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly | scope;
            for (Type? current = type; current != null; current = current.BaseType)
            {
                if (select(current, name, flags) is { } member)
                    return member;
            }
            if (required)
                throw new InvalidOperationException($"Member '{name}' was not found on {type.FullName}.");
            return null;
        }

        private sealed record Field<T>(FieldInfo FieldInfo, object? Target) : IReflectedField<T>
        {
            public T GetValue() => (T)FieldInfo.GetValue(Target)!;
            public void SetValue(T value) => FieldInfo.SetValue(Target, value);
        }

        private sealed record Property<T>(PropertyInfo PropertyInfo, object? Target) : IReflectedProperty<T>
        {
            public T GetValue() => (T)PropertyInfo.GetValue(Target)!;
            public void SetValue(T value) => PropertyInfo.SetValue(Target, value);
        }

        private sealed record Method(MethodInfo MethodInfo, object? Target) : IReflectedMethod
        {
            public T Invoke<T>(params object?[] arguments) => (T)MethodInfo.Invoke(Target, arguments)!;
            public void Invoke(params object?[] arguments) => MethodInfo.Invoke(Target, arguments);
        }
    }
}
