using System;
using System.Collections.Generic;
using System.IO;
using System.Net.WebSockets;
using System.Text;
using System.Threading;
using System.Threading.Tasks;

namespace Tokio.Mods;

/// <summary>
/// The game's socket to Tokio (PROTOCOL.md): connects, retries while Tokio isn't there, hands each
/// request to the game and sends the replies back one at a time.
/// </summary>
public sealed class TokioConnection
{
    public const int ReplacedCode = 4000;
    private const int MaxMessageBytes = 64 * 1024;

    private readonly Uri _uri;
    private readonly string _userAgent;
    private readonly IReadOnlyDictionary<string, bool> _actions;
    private readonly Func<Request, Task<Reply>> _handle;
    private readonly Action<string> _info;
    private readonly Action<string> _warn;
    private readonly TimeSpan _retryDelay;
    private string? _lastFailure;

    /// <param name="address">Tokio's host name or IP address.</param>
    /// <param name="game">The game's id in Tokio, the socket's path.</param>
    /// <param name="userAgent">Tokio&lt;Game&gt;/&lt;version&gt;, which Tokio logs.</param>
    /// <param name="actions">Each action id the game knows, and whether it takes an amount.</param>
    /// <param name="handle">Runs a request; called on the socket's thread, so it must not touch the game.</param>
    public TokioConnection(
        string address,
        string game,
        string userAgent,
        IReadOnlyDictionary<string, bool> actions,
        Func<Request, Task<Reply>> handle,
        Action<string> info,
        Action<string> warn,
        int port = Protocol.Port,
        TimeSpan? retryDelay = null)
    {
        _uri = new UriBuilder("ws", address, port, "/" + game).Uri;
        _userAgent = userAgent;
        _actions = actions;
        _handle = handle;
        _info = info;
        _warn = warn;
        _retryDelay = retryDelay ?? TimeSpan.FromSeconds(5);
    }

    public Uri Uri => _uri;

    /// <summary>Stays connected until <paramref name="stop"/> is canceled.</summary>
    public async Task RunAsync(CancellationToken stop)
    {
        while (!stop.IsCancellationRequested)
        {
            using (var socket = new ClientWebSocket())
            {
                socket.Options.AddSubProtocol(Protocol.Subprotocol);
                socket.Options.SetRequestHeader("User-Agent", _userAgent);
                if (await ConnectAsync(socket, stop) && await ReceiveAsync(socket, stop) == ReplacedCode)
                {
                    // Retrying would take the socket back from the other copy, and the two would take turns.
                    _warn("Not reconnecting until the game restarts.");
                    return;
                }
            }
            try
            {
                await Task.Delay(_retryDelay, stop);
            }
            catch (OperationCanceledException)
            {
                return;
            }
        }
    }

    private async Task<bool> ConnectAsync(ClientWebSocket socket, CancellationToken stop)
    {
        try
        {
            await socket.ConnectAsync(_uri, stop);
        }
        catch (Exception e)
        {
            var failure = e.GetBaseException().Message;
            if (!stop.IsCancellationRequested && failure != _lastFailure)
                _warn($"Can't connect to Tokio at {_uri}: {failure} Trying again every {_retryDelay.TotalSeconds:0} s.");
            _lastFailure = failure;
            return false;
        }
        _lastFailure = null;
        _info($"Connected to Tokio at {_uri}.");
        return true;
    }

    /// <returns>The close code Tokio sent, or null.</returns>
    private async Task<int?> ReceiveAsync(ClientWebSocket socket, CancellationToken stop)
    {
        var sendLock = new SemaphoreSlim(1, 1);
        var buffer = new byte[4096];
        var message = new MemoryStream();
        try
        {
            while (true)
            {
                var result = await socket.ReceiveAsync(new ArraySegment<byte>(buffer), stop);
                if (result.MessageType == WebSocketMessageType.Close)
                {
                    _warn($"Tokio closed the connection ({(int?)socket.CloseStatus}): {socket.CloseStatusDescription}");
                    await CloseAsync(socket, sendLock, WebSocketCloseStatus.NormalClosure, null);
                    return (int?)socket.CloseStatus;
                }
                message.Write(buffer, 0, result.Count);
                if (message.Length > MaxMessageBytes)
                {
                    _warn($"Closed the connection: Tokio sent a message over {MaxMessageBytes / 1024} KiB.");
                    await CloseAsync(socket, sendLock, WebSocketCloseStatus.MessageTooBig, "Message too big.");
                    return null;
                }
                if (!result.EndOfMessage) continue;
                if (result.MessageType == WebSocketMessageType.Text)
                    Handle(Encoding.UTF8.GetString(message.GetBuffer(), 0, (int)message.Length), socket, sendLock);
                message.SetLength(0);
            }
        }
        catch (Exception e)
        {
            if (!stop.IsCancellationRequested) _warn($"Lost the connection to Tokio: {e.GetBaseException().Message}");
            return null;
        }
    }

    private void Handle(string text, ClientWebSocket socket, SemaphoreSlim sendLock)
    {
        var request = Requests.Parse(text, _actions, out var refusal);
        if (request != null)
            _ = AnswerAsync(request, socket, sendLock);
        else if (refusal is { } r)
            _ = SendAsync(socket, sendLock, r.Reply.ToJson(r.Id));
        else
            _warn("Ignored a message from Tokio without a valid id.");
    }

    private async Task AnswerAsync(Request request, ClientWebSocket socket, SemaphoreSlim sendLock)
    {
        Reply reply;
        try
        {
            reply = await _handle(request);
        }
        catch (Exception e)
        {
            reply = Reply.Fail(Codes.Failed, $"{e.GetType().Name}: {e.Message}");
        }
        await SendAsync(socket, sendLock, reply.ToJson(request.Id));
    }

    // The socket takes one send at a time.
    private static async Task SendAsync(ClientWebSocket socket, SemaphoreSlim sendLock, string json)
    {
        await sendLock.WaitAsync();
        try
        {
            if (socket.State == WebSocketState.Open)
                await socket.SendAsync(new ArraySegment<byte>(Encoding.UTF8.GetBytes(json)), WebSocketMessageType.Text, true, CancellationToken.None);
        }
        catch (Exception)
        {
            // The socket closed meanwhile; Tokio fails the request as dropped.
        }
        finally
        {
            sendLock.Release();
        }
    }

    private static async Task CloseAsync(ClientWebSocket socket, SemaphoreSlim sendLock, WebSocketCloseStatus status, string? reason)
    {
        await sendLock.WaitAsync();
        try
        {
            await socket.CloseOutputAsync(status, reason, CancellationToken.None);
        }
        catch (Exception)
        {
            // Already gone.
        }
        finally
        {
            sendLock.Release();
        }
    }
}
