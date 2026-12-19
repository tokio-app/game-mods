using System;
using DG.Tweening;
using Il2CppInterop.Runtime;
using Tokio.Mods;
using TwoPixels.Enemy;
using TwoPixels.Helper;
using TwoPixels.Player;
using UnityEngine;

namespace Tokio.Playrooms;

/// <summary>
/// The creature's scare without the death: it catches the player, plays its scare and is put away.
/// </summary>
internal static class Jumpscare
{
    // An interrupted scare never calls back. Real time, so a pause doesn't hold it.
    private const float ReleaseAfterSeconds = 15f;

    private static EnemyController? _enemy;
    private static EnemyJumpscare? _scare;
    private static bool _blackAtVoiceEnd;
    private static bool _fadeToBlack;
    private static float _releaseAt;
    private static bool _finished;
    // Held so the game's reference to the callback stays valid.
    private static Il2CppSystem.Action? _onFinished;

    public static Reply Start()
    {
        if (_enemy != null) return Reply.Fail(Codes.NotNow, "A jumpscare is already playing.");
        if (Services.Get<EnemyService>() == null) return Services.NotInGame<EnemyService>();
        var player = PersistentPlayer.Instance;
        if (player == null) return Services.NotInGame<PersistentPlayer>();
        var enemy = FindEnemy();
        if (enemy == null) return Reply.Fail(Codes.NotNow, "The creature isn't in this shift yet.");

        _enemy = enemy;
        _scare = enemy.jumpscare;
        if (_scare != null)
        {
            // They gate the scare's fades to black, which lead into the death screen. Restored on release:
            // blackAtVoiceEnd back before the scare's end would cut to black again.
            _blackAtVoiceEnd = _scare.blackAtVoiceEnd;
            _fadeToBlack = _scare.fadeToBlack;
            _scare.blackAtVoiceEnd = false;
            _scare.fadeToBlack = false;
        }
        _finished = false;
        _releaseAt = Time.realtimeSinceStartup + ReleaseAfterSeconds;
        _onFinished ??= DelegateSupport.ConvertDelegate<Il2CppSystem.Action>(new Action(() => _finished = true));
        try
        {
            enemy.gameObject.SetActive(true);
            var t = player.transform;
            TrailerShotRunner.PlaceEnemy(t.position + t.forward * 1.5f);
            enemy.CatchWithoutDeath();
            // Called from the game's coroutine when the scare ends; the release waits for the next Update.
            enemy.PlayJumpscare(_onFinished);
        }
        catch
        {
            Release();
            throw;
        }
        return Reply.Done;
    }

    /// <summary>
    /// The game's own catch and death: in Hardcore its death flow deletes the save slot, which the
    /// streamer allows (Tokio's MCP asks first).
    /// </summary>
    public static Reply Kill()
    {
        var enemies = Services.Get<EnemyService>();
        if (enemies == null) return Services.NotInGame<EnemyService>();
        if (_enemy != null) return Reply.Fail(Codes.NotNow, "A jumpscare is playing.");
        if (enemies.IsDeathFlowActive) return Reply.Fail(Codes.NotNow, "The player is already dying.");
        enemies.CatchPlayerOutright();
        return Reply.Done;
    }

    public static void Tick()
    {
        if (_enemy != null && (_finished || Time.realtimeSinceStartup >= _releaseAt)) Release();
    }

    private static void Release()
    {
        if (_enemy == null) return;
        var enemy = _enemy;
        var scare = _scare;
        _enemy = null;
        _scare = null;

        // A creep variant cuts to black whatever the flags say, and only the death flow clears it.
        Step("ScreenFade.Clear", ScreenFade.Clear);
        // The scare took over the camera and turned off the player's controls.
        Step("PlayerCameraFocus.Release", () => PlayerCameraFocus.Release(0.5f, Ease.InOutSine));
        if (scare != null)
        {
            Step("flags", () =>
            {
                scare.blackAtVoiceEnd = _blackAtVoiceEnd;
                scare.fadeToBlack = _fadeToBlack;
            });
        }
        Step("ClearCatch", enemy.ClearCatch);
        // Deactivating it stops the scare's coroutine and its tweens if it was interrupted.
        Step("ParkEnemy", TrailerShotRunner.ParkEnemy);
        if (scare != null)
        {
            // The scare's end does this itself; an interrupted one doesn't.
            Step("lens", () =>
            {
                if (scare.lensVolume != null) scare.lensVolume.weight = 0f;
            });
        }
    }

    // Each step runs even when one before it failed, so the screen, the camera and the flags come back.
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
