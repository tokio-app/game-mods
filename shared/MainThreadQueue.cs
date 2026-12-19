using System;
using System.Collections.Concurrent;
using System.Diagnostics;
using System.Threading.Tasks;

namespace Tokio.Mods;

/// <summary>
/// Hands work from the socket's threads to the game's main thread, whose Update calls
/// <see cref="Drain"/>. Nothing waits on a thread: each item completes its task when it runs.
/// </summary>
public sealed class MainThreadQueue
{
    private readonly ConcurrentQueue<(Func<Reply> Work, TaskCompletionSource<Reply> Done, long Queued)> _items = new();
    private readonly TimeSpan _maxWait;

    // 9 s is under Tokio's 10 s timeout, so an action Tokio already gave up on never runs late.
    public MainThreadQueue(TimeSpan? maxWait = null) => _maxWait = maxWait ?? TimeSpan.FromSeconds(9);

    public Task<Reply> Run(Func<Reply> work)
    {
        // Continuations (the socket send) must not run on the game's main thread.
        var done = new TaskCompletionSource<Reply>(TaskCreationOptions.RunContinuationsAsynchronously);
        _items.Enqueue((work, done, Stopwatch.GetTimestamp()));
        return done.Task;
    }

    /// <summary>Runs everything queued. Call it on the main thread only.</summary>
    public void Drain()
    {
        while (_items.TryDequeue(out var item))
        {
            if (Stopwatch.GetTimestamp() - item.Queued > _maxWait.TotalSeconds * Stopwatch.Frequency)
            {
                item.Done.TrySetResult(Reply.Fail(Codes.Failed, $"The game was busy for over {_maxWait.TotalSeconds:0} s."));
                continue;
            }
            try
            {
                item.Done.TrySetResult(item.Work());
            }
            catch (Exception e)
            {
                item.Done.TrySetResult(Reply.Fail(Codes.Failed, $"{e.GetType().Name}: {e.Message}"));
            }
        }
    }
}
