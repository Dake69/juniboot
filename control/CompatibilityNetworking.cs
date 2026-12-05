using System.Text;
using HarmonyLib;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using StardewValley;
using StardewValley.Network;

namespace Juniboot.Control;

internal sealed class CompatibilityNetworking
{
    // Stardew's vanilla network message IDs occupy the low byte values.
    private const byte Packet = 250;
    private const string Protocol = "Juniboot/1";
    private const int MessageLimit = 256 * 1024;
    private static CompatibilityNetworking current = null!;
    private readonly CompatibilitySession session;

    private CompatibilityNetworking(CompatibilitySession session) => this.session = session;

    internal static void Install(Harmony harmony, CompatibilitySession session)
    {
        current = new CompatibilityNetworking(session);
        harmony.Patch(AccessTools.DeclaredMethod(typeof(Multiplayer), nameof(Multiplayer.processIncomingMessage)),
            prefix: new HarmonyMethod(typeof(CompatibilityNetworking), nameof(Receive)));
        session.SendMessage = current.Send;
    }

    private void Send(string mod, string type, string[]? modIds, long[]? playerIds, JToken data)
    {
        if (Game1.player is not { } player)
            return;
        long local = player.UniqueMultiplayerID;
        var message = new ModEnvelope(local, mod, type, modIds, playerIds, data);
        if (playerIds?.Contains(local) == true)
            session.ReceiveMessage(message);

        if (Game1.server != null && Game1.IsMasterGame)
            Relay(message, local);
        else if (Game1.client != null)
            Game1.client.sendMessage(Packet, Protocol, Serialize(message));
    }

    private static bool Receive(IncomingMessage __0)
    {
        if (__0.MessageType != Packet)
            return true;
        if (__0.Data.Length > MessageLimit)
            return false;

        ModEnvelope? message;
        try
        {
            if (__0.Reader.ReadString() != Protocol)
                return false;
            message = JsonConvert.DeserializeObject<ModEnvelope>(__0.Reader.ReadString(), CompatibilityJson.Settings);
        }
        catch (Exception error) when (error is JsonException or IOException or ArgumentException or FormatException)
        {
            return false;
        }
        if (message == null || string.IsNullOrWhiteSpace(message.Mod) || string.IsNullOrWhiteSpace(message.Type)
            || message.Data == null || Game1.player is not { } player)
            return false;

        long receiver = player.UniqueMultiplayerID;
        if (Game1.IsMasterGame)
        {
            if (__0.FarmerID == receiver || !Game1.getOnlineFarmers().Any(farmer => farmer.UniqueMultiplayerID == __0.FarmerID))
                return false;
            message = message with { Sender = __0.FarmerID };
            Relay(message, receiver);
        }
        if (message.Sender != receiver && (message.Players == null || message.Players.Contains(receiver)))
            current.session.ReceiveMessage(message);
        return false;
    }

    private static string Serialize(ModEnvelope message)
    {
        string json = JsonConvert.SerializeObject(message, Formatting.None, CompatibilityJson.Settings);
        if (Encoding.UTF8.GetByteCount(json) > MessageLimit - 32)
            throw new InvalidDataException("Mod network messages must fit within 256 KiB.");
        return json;
    }

    private static void Relay(ModEnvelope message, long local)
    {
        if (Game1.server is not { } server)
            return;
        var players = Game1.getOnlineFarmers().Select(player => player.UniqueMultiplayerID)
            .Where(id => id != local && id != message.Sender && (message.Players == null || message.Players.Contains(id)));
        string? json = null;
        foreach (long recipient in players)
            server.sendMessage(recipient, new OutgoingMessage(Packet, message.Sender, Protocol, json ??= Serialize(message)));
    }
}
