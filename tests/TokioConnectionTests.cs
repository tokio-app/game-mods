using System.Collections.Concurrent;
using System.Net;
using System.Net.Sockets;
using System.Net.WebSockets;
using System.Security.Cryptography;
using System.Text;
using Tokio.Mods;
using Xunit;

public class TokioConnectionTests
{
    private static readonly TimeSpan Timeout = TimeSpan.FromSeconds(10);
    private static readonly Dictionary<string, bool> Actions = new() { ["rain_balls"] = true, ["night"] = false };

    private readonly ConcurrentQueue<string> _logs = new();

    private TokioConnection Connect(FakeTokio tokio, Func<Request, Task<Reply>>? handle = null) => new(
        "127.0.0.1",
        "playrooms",
        "TokioPlayrooms/0.1.0",
        Actions,
        handle ?? (_ => Task.FromResult(Reply.Done)),
        _logs.Enqueue,
        _logs.Enqueue,
        tokio.Port,
        TimeSpan.FromMilliseconds(50));

    [Fact]
    public async Task AnswersRequestsSplitOverFrames()
    {
        using var tokio = new FakeTokio();
        using var stop = new CancellationTokenSource(Timeout);
        var run = Connect(tokio, r => Task.FromResult(r.Amount == 10 ? Reply.Done : Reply.Fail(Codes.Failed, "wrong amount"))).RunAsync(stop.Token);

        var (socket, headers) = await tokio.AcceptAsync(stop.Token);
        Assert.StartsWith("GET /playrooms HTTP/1.1", headers);
        Assert.Contains("Sec-WebSocket-Protocol: tokio.mod.v1", headers);
        Assert.Contains("User-Agent: TokioPlayrooms/0.1.0", headers);
        Assert.DoesNotContain("Origin:", headers);

        var request = Encoding.UTF8.GetBytes("""{"id": 1, "action": "rain_balls", "amount": 10}""");
        await socket.SendAsync(request.AsMemory(0, 10), WebSocketMessageType.Text, false, stop.Token);
        await socket.SendAsync(request.AsMemory(10), WebSocketMessageType.Text, true, stop.Token);
        Assert.Equal("""{"id":1,"ok":true}""", await ReceiveAsync(socket, stop.Token));

        await SendAsync(socket, """{"id": 2, "action": "fly"}""", stop.Token);
        Assert.Equal("""{"id":2,"ok":false,"code":"unknown_action","detail":"Unknown action \u0022fly\u0022."}""", await ReceiveAsync(socket, stop.Token));

        stop.Cancel();
        await run;
    }

    [Fact]
    public async Task RetriesAndLogsTheSameFailureOnce()
    {
        using var tokio = new FakeTokio();
        using var stop = new CancellationTokenSource(Timeout);
        var run = Connect(tokio).RunAsync(stop.Token);

        await tokio.RefuseAsync(stop.Token);
        await tokio.RefuseAsync(stop.Token);
        var (socket, _) = await tokio.AcceptAsync(stop.Token);
        await SendAsync(socket, """{"id": 5, "action": "night"}""", stop.Token);
        Assert.Equal("""{"id":5,"ok":true}""", await ReceiveAsync(socket, stop.Token));

        Assert.Single(_logs, l => l.StartsWith("Can't connect to Tokio") && l.Contains("404"));
        Assert.Contains(_logs, l => l.StartsWith("Connected to Tokio"));
        stop.Cancel();
        await run;
    }

    [Fact]
    public async Task StopsWhenAnotherCopyTakesItsPlace()
    {
        using var tokio = new FakeTokio();
        using var stop = new CancellationTokenSource(Timeout);
        var run = Connect(tokio).RunAsync(stop.Token);

        var (socket, _) = await tokio.AcceptAsync(stop.Token);
        await socket.CloseAsync((WebSocketCloseStatus)4000, "Another copy of the game connected to Tokio.", stop.Token);

        await run.WaitAsync(Timeout);
        Assert.Contains(_logs, l => l.Contains("(4000): Another copy of the game connected to Tokio."));
    }

    private static Task SendAsync(WebSocket socket, string text, CancellationToken stop) =>
        socket.SendAsync(new ArraySegment<byte>(Encoding.UTF8.GetBytes(text)), WebSocketMessageType.Text, true, stop);

    private static async Task<string> ReceiveAsync(WebSocket socket, CancellationToken stop)
    {
        var buffer = new byte[4096];
        var result = await socket.ReceiveAsync(buffer, stop);
        Assert.True(result.EndOfMessage);
        return Encoding.UTF8.GetString(buffer, 0, result.Count);
    }

    /// <summary>Enough of Tokio's socket to accept or refuse the mod's handshake.</summary>
    private sealed class FakeTokio : IDisposable
    {
        private readonly TcpListener _listener = new(IPAddress.Loopback, 0);
        private readonly List<IDisposable> _open = new();

        public FakeTokio() => _listener.Start();

        public int Port => ((IPEndPoint)_listener.LocalEndpoint).Port;

        public async Task<(WebSocket Socket, string Headers)> AcceptAsync(CancellationToken stop)
        {
            var (stream, headers) = await ReadHandshakeAsync(stop);
            var key = headers.Split("\r\n").First(l => l.StartsWith("Sec-WebSocket-Key:"))["Sec-WebSocket-Key:".Length..].Trim();
            var accept = Convert.ToBase64String(SHA1.HashData(Encoding.ASCII.GetBytes(key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11")));
            await stream.WriteAsync(Encoding.ASCII.GetBytes(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n" +
                $"Sec-WebSocket-Accept: {accept}\r\nSec-WebSocket-Protocol: {Protocol.Subprotocol}\r\n\r\n"), stop);
            var socket = WebSocket.CreateFromStream(stream, true, Protocol.Subprotocol, System.Threading.Timeout.InfiniteTimeSpan);
            _open.Add(socket);
            return (socket, headers);
        }

        public async Task RefuseAsync(CancellationToken stop)
        {
            var (stream, _) = await ReadHandshakeAsync(stop);
            await stream.WriteAsync(Encoding.ASCII.GetBytes("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"), stop);
            stream.Dispose();
        }

        private async Task<(NetworkStream Stream, string Headers)> ReadHandshakeAsync(CancellationToken stop)
        {
            var client = await _listener.AcceptTcpClientAsync(stop);
            _open.Add(client);
            var stream = client.GetStream();
            var headers = new StringBuilder();
            var one = new byte[1];
            while (!headers.ToString().EndsWith("\r\n\r\n"))
            {
                if (await stream.ReadAsync(one, stop) == 0) throw new IOException("The mod hung up.");
                headers.Append((char)one[0]);
            }
            return (stream, headers.ToString());
        }

        public void Dispose()
        {
            foreach (var item in _open) item.Dispose();
            _listener.Stop();
        }
    }
}
