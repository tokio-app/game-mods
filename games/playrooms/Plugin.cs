using System;
using System.Threading;
using System.Threading.Tasks;
using BepInEx;
using BepInEx.Logging;
using BepInEx.Unity.IL2CPP;
using Tokio.Mods;

namespace Tokio.Playrooms;

[BepInPlugin(Guid, Name, Version)]
public sealed class Plugin : BasePlugin
{
    public const string Guid = "com.ialfaro.tokio.playrooms";
    public const string Name = "Tokio for Playrooms";
    public const string Version = "0.1.0"; // Keep in step with <Version> in TokioPlayrooms.csproj.

    // Here rather than on the MonoBehaviour: the socket's threads use the queue, and must not touch game types.
    internal static readonly MainThreadQueue Queue = new();
    internal static ManualLogSource Logs = null!;

    public override void Load()
    {
        var address = Config.Bind(
            "Tokio",
            "Address",
            "127.0.0.1",
            "The IP address or name of the PC that runs Tokio. Change it only when Tokio runs on another PC.").Value.Trim();

        Logs = Log;
        Effects.Host = AddComponent<PlayroomsBehaviour>();

        TokioConnection connection;
        try
        {
            connection = new TokioConnection(
                address,
                "playrooms",
                $"TokioPlayrooms/{Version}",
                Actions.Catalog,
                request => Queue.Run(() => Actions.Run(request)),
                Log.LogInfo,
                Log.LogWarning);
        }
        catch (UriFormatException)
        {
            Log.LogError($"Address \"{address}\" in {Config.ConfigFilePath} isn't an IP address or a PC's name.");
            return;
        }
        Log.LogInfo($"Connecting to Tokio at {connection.Uri}.");
        // Nothing awaits it, so an error that ends the loop would otherwise go unseen.
        connection.RunAsync(CancellationToken.None).ContinueWith(
            task => Log.LogError($"Stopped connecting to Tokio: {task.Exception?.GetBaseException()}"),
            TaskContinuationOptions.OnlyOnFaulted);
    }
}
