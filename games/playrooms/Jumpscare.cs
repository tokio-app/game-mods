using System;
using Il2CppInterop.Runtime;
using Tokio.Mods;
using TwoPixels.Enemy;
using TwoPixels.Helper;
using TwoPixels.Player;
using UnityEngine;

namespace Tokio.Playrooms;

/// <summary>
/// The creature's scare without the death: it catches the player, plays its scare and is put away.
/// Unverified in the game (README.md).
/// </summary>
internal static class Jumpscare
{
    // In case the game never says the scare finished. Real time, so a pause doesn't hold it.
    private const float ReleaseAfterSeconds = 10f;

    private static EnemyController? _enemy;
    private static EnemyJumpscare? _scare;
    private static bool _blackAtVoiceEnd;
    private static bool _fadeToBlack;
    private static float _releaseAt;

    public static Reply Start()
    {
        if (_enemy != null) return Reply.Fail(Codes.Failed, "A jumpscare is already playing.");
        var service = Services.Get<EnemyService>();
        if (service == null) return Services.NotInGame<EnemyService>();
        var player = PersistentPlayer.Instance;
        if (player == null) return Services.NotInGame<PersistentPlayer>();
        var enemy = FindEnemy();
        if (enemy == null) return Reply.Fail(Codes.Failed, "The creature isn't in this shift yet.");

        _enemy = enemy;
        _scare = enemy.jumpscare;
        if (_scare != null)
        {
            // The game's own scares end in black for the death screen; this one must not.
            _blackAtVoiceEnd = _scare.blackAtVoiceEnd;
            _fadeToBlack = _scare.fadeToBlack;
            _scare.blackAtVoiceEnd = false;
            _scare.fadeToBlack = false;
        }
        _releaseAt = Time.realtimeSinceStartup + ReleaseAfterSeconds;
        try
        {
            enemy.gameObject.SetActive(true);
            var t = player.transform;
            TrailerShotRunner.PlaceEnemy(t.position + t.forward * 1.5f);
            enemy.CatchWithoutDeath();
            // Called on the main thread when the scare ends; the release runs on the next frame.
            enemy.PlayJumpscare(DelegateSupport.ConvertDelegate<Il2CppSystem.Action>(new Action(() => _releaseAt = 0f)));
        }
        catch
        {
            Release();
            throw;
        }
        return Reply.Done;
    }

    public static void Tick()
    {
        if (_enemy != null && Time.realtimeSinceStartup >= _releaseAt) Release();
    }

    private static void Release()
    {
        var enemy = _enemy!;
        var scare = _scare;
        _enemy = null;
        _scare = null;

        Step("ClearCatch", () => enemy.ClearCatch());
        if (scare != null)
        {
            Step("lens", () =>
            {
                if (scare.lensVolume != null) scare.lensVolume.weight = 0f;
            });
            Step("flags", () =>
            {
                scare.blackAtVoiceEnd = _blackAtVoiceEnd;
                scare.fadeToBlack = _fadeToBlack;
            });
        }
        Step("ParkEnemy", () => Services.Get<EnemyService>()?.ParkEnemy());
        Step("ScreenFade", () =>
        {
            ScreenFade.Kill();
            ScreenFade.Clear();
        });
    }

    // Each step runs even when one before it failed, so the screen and the flags come back.
    private static void Step(string name, Action step)
    {
        try
        {
            step();
        }
        catch (Exception e)
        {
            Plugin.Logs.LogWarning($"Jumpscare release, {name}: {e.GetType().Name}: {e.Message}");
        }
    }

    private static EnemyController? FindEnemy()
    {
        foreach (var enemy in Resources.FindObjectsOfTypeAll<EnemyController>())
            if (enemy != null && enemy.gameObject.scene.IsValid()) return enemy;
        return null;
    }
}
