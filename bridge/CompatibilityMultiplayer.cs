using Newtonsoft.Json;
using Newtonsoft.Json.Linq;

namespace StardewModdingAPI
{
    public partial interface IModHelper
    {
        IMultiplayerHelper Multiplayer { get; }
    }

    public interface IMultiplayerHelper
    {
        void SendMessage<T>(T message, string messageType, string[]? modIDs = null, long[]? playerIDs = null);
    }
}

namespace StardewModdingAPI.Events
{
    public partial interface IModEvents
    {
        IMultiplayerEvents Multiplayer { get; }
    }

    public interface IMultiplayerEvents
    {
        event EventHandler<ModMessageReceivedEventArgs> ModMessageReceived;
    }

    public sealed class ModMessageReceivedEventArgs : EventArgs
    {
        private readonly JToken data;
        public long FromPlayerID { get; }
        public string FromModID { get; }
        public string Type { get; }

        internal ModMessageReceivedEventArgs(long fromPlayer, string fromMod, string type, JToken data) =>
            (FromPlayerID, FromModID, Type, this.data) = (fromPlayer, fromMod, type, data);

        public T ReadAs<T>() => data.ToObject<T>(JsonSerializer.Create(Juniboot.CompatibilityJson.Settings))!;
    }
}

namespace Juniboot
{
    using StardewModdingAPI;
    using StardewModdingAPI.Events;

    internal sealed record ModEnvelope(long Sender, string Mod, string Type, string[]? Recipients,
        long[]? Players, JToken Data);

    internal sealed partial class CompatibilitySession
    {
        internal Action<string, string, string[]?, long[]?, JToken>? SendMessage { private get; set; }

        internal Dictionary<string, NativeMod> NativeNetworkReceivers { get; } = new(StringComparer.OrdinalIgnoreCase);

        internal NativeReply SendNativeNetwork(string id, string topic, string raw, string player)
        {
            if (SendMessage is not { } send || !NativeNetworkReceivers.ContainsKey(id) || !Context.IsMultiplayer)
                return NativeReply.Unavailable;
            if (System.Text.Encoding.UTF8.GetByteCount(raw) > 32 * 1024)
                return NativeReply.BadArgument;
            long[]? players = player.Length == 0 ? null
                : new[] { long.Parse(player, System.Globalization.CultureInfo.InvariantCulture) };
            send(id, topic, new[] { id }, players, JToken.Parse(raw));
            return NativeReply.Ok;
        }

        internal void ReceiveMessage(ModEnvelope message)
        {
            if (NativeNetworkReceivers.Count > 0)
            {
                foreach (var (id, mod) in NativeNetworkReceivers)
                {
                    if (!mod.Listening || (message.Recipients != null && !message.Recipients.Contains(id, StringComparer.OrdinalIgnoreCase))
                        || message.Mod.Contains('\0') || message.Type.Contains('\0'))
                        continue;
                    QueueNativeEvent(mod, 22, message.Sender.ToString(System.Globalization.CultureInfo.InvariantCulture)
                        + "\0" + message.Mod + "\0" + message.Type + "\0" + message.Data.ToString(Formatting.None));
                }
            }
            var args = new ModMessageReceivedEventArgs(message.Sender, message.Mod, message.Type, message.Data);
            foreach (var helper in active)
                if (message.Recipients == null || message.Recipients.Contains(helper.ModId, StringComparer.OrdinalIgnoreCase))
                    helper.RaiseMessage(args);
        }

        private sealed partial class Helper : IMultiplayerEvents, IMultiplayerHelper
        {
            internal string ModId { get; }
            IMultiplayerHelper IModHelper.Multiplayer => this;
            IMultiplayerEvents IModEvents.Multiplayer => this;
            public event EventHandler<ModMessageReceivedEventArgs>? ModMessageReceived;

            internal void RaiseMessage(ModMessageReceivedEventArgs args) => Raise(ModMessageReceived, args);

            public void SendMessage<T>(T message, string messageType, string[]? modIDs = null, long[]? playerIDs = null)
            {
                if (string.IsNullOrWhiteSpace(messageType))
                    throw new ArgumentException("Expected a message type.", nameof(messageType));
                if (session.SendMessage is { } send)
                {
                    var data = message == null ? JValue.CreateNull()
                        : JToken.FromObject(message, JsonSerializer.Create(CompatibilityJson.Settings));
                    send(ModId, messageType, modIDs, playerIDs, data);
                }
            }
        }
    }
}
