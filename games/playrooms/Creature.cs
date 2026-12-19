using System;
using Tokio.Mods;
using TwoPixels.Enemy;

namespace Tokio.Playrooms;

/// <summary>
/// The creature turned harmless, kept so. EnemyService and the creature it spawns (EnemyController) each
/// have an IsHarmless of their own, and a creature spawned for the night starts dangerous, so the mod sets
/// both, again on every frame, until it's turned dangerous or the shift ends.
/// </summary>
internal static class Creature
{
    private static bool _harmless;
    private static IntPtr _service; // The EnemyService of the shift it was turned harmless in

    public static Reply SetHarmless(bool harmless)
    {
        var enemies = Services.Get<EnemyService>();
        if (enemies == null) return Services.NotInGame<EnemyService>();
        _harmless = harmless;
        _service = enemies.Pointer;
        Apply(enemies, harmless);
        return Reply.Done;
    }

    public static void Tick()
    {
        if (!_harmless) return;
        var enemies = Services.Get<EnemyService>();
        // A new shift starts with the game's own creature
        if (enemies == null || enemies.Pointer != _service)
        {
            _harmless = false;
            return;
        }
        Apply(enemies, true);
    }

    private static void Apply(EnemyService enemies, bool harmless)
    {
        if (enemies.IsHarmless != harmless) enemies.IsHarmless = harmless;
        var creature = enemies._activeEnemy;
        if (creature != null && creature.IsHarmless != harmless) creature.IsHarmless = harmless;
    }
}
