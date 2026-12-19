using Il2CppInterop.Runtime.InteropTypes;
using Tokio.Mods;
using TwoPixels.Services.Core;

namespace Tokio.Playrooms;

internal static class Services
{
    /// <summary>A game service, or null outside a shift (the main menu), when it isn't registered.</summary>
    public static T? Get<T>() where T : Il2CppObjectBase
    {
        var core = ServiceCore.Instance;
        if (core == null) core = UnityEngine.Object.FindObjectOfType<ServiceCore>();
        return core == null ? null : core.GetService<T>();
    }

    public static Reply NotInGame<T>() => Reply.Fail(Codes.NotInGame, $"{typeof(T).Name} missing");
}
