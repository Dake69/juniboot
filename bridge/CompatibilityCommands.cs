using System.Collections.Concurrent;
using StardewModdingAPI;

namespace StardewModdingAPI
{
    public interface IModLinked
    {
        string ModID { get; }
    }

    public interface ICommandHelper : IModLinked
    {
        ICommandHelper Add(string name, string documentation, Action<string, string[]> callback);
    }
}

namespace Juniboot
{
    internal sealed class CompatibilityCommands
    {
        private readonly ConcurrentDictionary<string, RegisteredCommand> names = new(StringComparer.OrdinalIgnoreCase);
        private readonly ConcurrentQueue<RegisteredCommand> pending = new();

        internal ICommandHelper ForMod(string id, IMonitor monitor) => new CommandHelper(this, id, monitor);

        internal void Discard(string id)
        {
            foreach (var item in names)
            {
                if (item.Value.Owner == id)
                    names.TryRemove(item);
            }
        }

        internal void Publish(Action<RegisteredCommand> register)
        {
            while (pending.TryDequeue(out var command))
            {
                if (!names.TryGetValue(command.Name, out var current) || !ReferenceEquals(command, current))
                    continue;
                try { register(command); }
                catch (Exception error)
                {
                    names.TryRemove(new KeyValuePair<string, RegisteredCommand>(command.Name, command));
                    command.Monitor.Log($"Could not register /{command.Name}: {error.Message}", LogLevel.Error);
                }
            }
        }

        internal sealed record RegisteredCommand(string Owner, string Name, string Documentation,
            Action<string, string[]> Callback, IMonitor Monitor);

        private sealed class CommandHelper : ICommandHelper
        {
            private readonly CompatibilityCommands commands;
            private readonly IMonitor monitor;

            internal CommandHelper(CompatibilityCommands commands, string id, IMonitor monitor) =>
                (this.commands, ModID, this.monitor) = (commands, id, monitor);

            public string ModID { get; }

            public ICommandHelper Add(string name, string documentation, Action<string, string[]> callback)
            {
                ArgumentNullException.ThrowIfNull(name);
                ArgumentNullException.ThrowIfNull(callback);
                name = name.Trim().ToLowerInvariant();
                if (name.Length == 0)
                    throw new ArgumentNullException(nameof(name));
                if (name.Any(char.IsWhiteSpace))
                    throw new FormatException("Command names can't contain whitespace.");

                var command = new RegisteredCommand(ModID, name, documentation, callback, monitor);
                if (!commands.names.TryAdd(name, command))
                    throw new ArgumentException($"The command '{name}' is already registered.", nameof(name));
                commands.pending.Enqueue(command);
                return this;
            }
        }
    }
}
