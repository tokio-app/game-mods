using System;
using UnityEngine;

namespace Tokio.Playrooms;

/// <summary>Runs on the game's main thread, the only one that may touch the game.</summary>
public sealed class PlayroomsBehaviour : MonoBehaviour
{
    public PlayroomsBehaviour(IntPtr pointer) : base(pointer) { }

    private void Update()
    {
        Plugin.Queue.Drain();
        Balls.Tick();
        Jumpscare.Tick();
        Foods.Tick();
        Effects.Tick();
        Creature.Tick();
    }
}
