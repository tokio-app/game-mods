using Tokio.Mods;
using Xunit;

public class ProtocolTests
{
    private static readonly Dictionary<string, bool> Actions = new() { ["rain_balls"] = true, ["night"] = false };

    private static Request? Parse(string json, out (long Id, Reply Reply)? refusal) => Requests.Parse(json, Actions, out refusal);

    [Fact]
    public void ReadsARequestWithAnAmount()
    {
        Assert.Equal(new Request(7, "rain_balls", 10), Parse("""{"id": 7, "action": "rain_balls", "amount": 10, "extra": true}""", out var refusal));
        Assert.Null(refusal);
    }

    [Fact]
    public void ReadsWhoAndWhatTheyDidTrimmedAndCut()
    {
        var name = new string('a', 60);
        Assert.Equal(
            new Request(4, "night", 0, "Ana", new string('b', 60)),
            Parse($$"""{"id": 4, "action": "night", "who": "  Ana ", "cause": "{{new string('b', 70)}}"}""", out _));
        Assert.Equal(new string('a', 50), Parse($$"""{"id": 5, "action": "night", "who": "{{name}}"}""", out _)!.Who);
        // Blank or not text reads as none
        Assert.Equal(new Request(6, "rain_balls", 2), Parse("""{"id": 6, "action": "rain_balls", "amount": 2, "who": " ", "cause": 3}""", out _));
    }

    [Fact]
    public void IgnoresTheAmountOfAnActionThatTakesNone()
    {
        Assert.Equal(new Request(3, "night", 0), Parse("""{"id": 3, "action": "night", "amount": 5}""", out _));
    }

    [Theory]
    [InlineData("""{"action": "night"}""")]
    [InlineData("""{"id": 0, "action": "night"}""")]
    [InlineData("""{"id": -2, "action": "night"}""")]
    [InlineData("""{"id": "7", "action": "night"}""")]
    [InlineData("""{"id": 1.5, "action": "night"}""")]
    [InlineData("""[1]""")]
    [InlineData("""not json""")]
    public void GivesNoReplyWithoutAnId(string json)
    {
        Assert.Null(Parse(json, out var refusal));
        Assert.Null(refusal);
    }

    [Theory]
    [InlineData("""{"id": 9, "action": "jump"}""")]
    [InlineData("""{"id": 9}""")]
    [InlineData("""{"id": 9, "action": 4}""")]
    public void RefusesAnUnknownAction(string json)
    {
        Assert.Null(Parse(json, out var refusal));
        Assert.Equal(9, refusal!.Value.Id);
        Assert.Equal(Codes.UnknownAction, refusal.Value.Reply.Code);
    }

    [Theory]
    [InlineData("""{"id": 4, "action": "rain_balls"}""")]
    [InlineData("""{"id": 4, "action": "rain_balls", "amount": 0}""")]
    [InlineData("""{"id": 4, "action": "rain_balls", "amount": 100000001}""")]
    [InlineData("""{"id": 4, "action": "rain_balls", "amount": 2.5}""")]
    [InlineData("""{"id": 4, "action": "rain_balls", "amount": "10"}""")]
    public void RefusesABadAmount(string json)
    {
        Assert.Null(Parse(json, out var refusal));
        Assert.Equal(4, refusal!.Value.Id);
        Assert.Equal(Codes.BadAmount, refusal.Value.Reply.Code);
    }

    [Theory]
    [InlineData(1)]
    [InlineData(100_000_000)]
    public void TakesTheAmountsAtTheEnds(int amount)
    {
        Assert.Equal(amount, Parse($$"""{"id": 1, "action": "rain_balls", "amount": {{amount}}}""", out _)!.Amount);
    }

    [Fact]
    public void WritesReplies()
    {
        Assert.Equal("""{"id":7,"ok":true}""", Reply.Done.ToJson(7));
        Assert.Equal(
            """{"id":7,"ok":false,"code":"not_in_game","detail":"BallService missing"}""",
            Reply.Fail(Codes.NotInGame, "BallService missing").ToJson(7));
    }
}
