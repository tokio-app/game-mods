using Tokio.Mods;
using Xunit;

public class MainThreadQueueTests
{
    [Fact]
    public async Task RunsWorkOnDrain()
    {
        var queue = new MainThreadQueue();
        var ran = false;
        var task = queue.Run(() =>
        {
            ran = true;
            return Reply.Done;
        });

        Assert.False(task.IsCompleted);
        Assert.False(ran);
        queue.Drain();
        Assert.Same(Reply.Done, await task);
    }

    [Fact]
    public async Task TurnsAThrowIntoFailed()
    {
        var queue = new MainThreadQueue();
        var task = queue.Run(() => throw new InvalidOperationException("BallService broke"));

        queue.Drain();
        var reply = await task;
        Assert.Equal(Codes.Failed, reply.Code);
        Assert.Equal("InvalidOperationException: BallService broke", reply.Detail);
    }

    [Fact]
    public async Task SkipsWorkThatWaitedTooLong()
    {
        var queue = new MainThreadQueue(TimeSpan.Zero);
        var ran = false;
        var task = queue.Run(() =>
        {
            ran = true;
            return Reply.Done;
        });

        await Task.Delay(20);
        queue.Drain();
        Assert.Equal(Codes.Failed, (await task).Code);
        Assert.False(ran);
    }
}
