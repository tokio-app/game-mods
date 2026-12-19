using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Text.Json;

namespace Tokio.Mods;

/// <summary>The constants of protocol tokio.mod.v1 (PROTOCOL.md).</summary>
public static class Protocol
{
    public const string Subprotocol = "tokio.mod.v1";
    public const int Port = 37893;
    public const int MaxAmount = 1000;
}

public static class Codes
{
    public const string NotInGame = "not_in_game";
    public const string UnknownAction = "unknown_action";
    public const string BadAmount = "bad_amount";
    public const string NotNow = "not_now";
    public const string Failed = "failed";
}

/// <summary>An action Tokio asked for. <see cref="Amount"/> is 0 for actions that take none.</summary>
public sealed record Request(long Id, string Action, int Amount);

/// <summary>How an action went, without its request's id.</summary>
public sealed record Reply(bool Ok, string? Code = null, string? Detail = null)
{
    public static readonly Reply Done = new(true);

    public static Reply Fail(string code, string detail) => new(false, code, detail);

    public string ToJson(long id)
    {
        using var buffer = new MemoryStream();
        using (var json = new Utf8JsonWriter(buffer))
        {
            json.WriteStartObject();
            json.WriteNumber("id", id);
            json.WriteBoolean("ok", Ok);
            if (!Ok)
            {
                json.WriteString("code", Code ?? Codes.Failed);
                if (Detail != null) json.WriteString("detail", Detail);
            }
            json.WriteEndObject();
        }
        return Encoding.UTF8.GetString(buffer.ToArray());
    }
}

public static class Requests
{
    /// <summary>
    /// Reads one message from Tokio. <paramref name="actions"/> maps each action id the game knows
    /// to whether it takes an amount. Returns the request, or null with the reply to send right away
    /// in <paramref name="refusal"/>; both are null for a message with no usable id, which gets no reply.
    /// </summary>
    public static Request? Parse(string text, IReadOnlyDictionary<string, bool> actions, out (long Id, Reply Reply)? refusal)
    {
        refusal = null;
        JsonDocument doc;
        try
        {
            doc = JsonDocument.Parse(text);
        }
        catch (JsonException)
        {
            return null;
        }
        using (doc)
        {
            var root = doc.RootElement;
            if (root.ValueKind != JsonValueKind.Object
                || !root.TryGetProperty("id", out var idElement)
                || idElement.ValueKind != JsonValueKind.Number
                || !idElement.TryGetInt64(out var id)
                || id <= 0)
                return null;

            var action = root.TryGetProperty("action", out var a) && a.ValueKind == JsonValueKind.String ? a.GetString()! : null;
            if (action == null || !actions.TryGetValue(action, out var takesAmount))
            {
                refusal = (id, Reply.Fail(Codes.UnknownAction, action == null ? "No action given." : $"Unknown action \"{action}\"."));
                return null;
            }
            if (!takesAmount) return new Request(id, action, 0);

            if (!root.TryGetProperty("amount", out var amountElement)
                || amountElement.ValueKind != JsonValueKind.Number
                || !amountElement.TryGetInt32(out var amount)
                || amount < 1
                || amount > Protocol.MaxAmount)
            {
                refusal = (id, Reply.Fail(Codes.BadAmount, $"The amount must be a whole number from 1 to {Protocol.MaxAmount}."));
                return null;
            }
            return new Request(id, action, amount);
        }
    }
}
