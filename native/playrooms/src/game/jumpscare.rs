//! The creature's scare without the death: it catches the player, plays its scare and is put away.

use super::{busy, not_in_game, not_now, unity, Done};
use std::cell::RefCell;
use std::ptr::null_mut;
use std::time::{Duration, Instant};
use tokio_mod_core::log;
use tokio_mod_core::runtime::{arg, class, field, method, unbox_bool, Obj, Pin};

// An interrupted scare never ends its sequence. Real time, so a pause doesn't hold it.
const RELEASE_AFTER: Duration = Duration::from_secs(15);

struct Scare {
    enemy: Pin,
    // The creature's EnemyJumpscare, if it has one
    scare: Option<Pin>,
    black_at_voice_end: bool,
    fade_to_black: bool,
    started: Instant,
    // The DayTimeService of the shift it started in, compared only
    day: usize,
}

thread_local! {
    static PLAYING: RefCell<Option<Scare>> = const { RefCell::new(None) };
}

pub fn start(day: Obj) -> Done {
    if PLAYING.with_borrow(|p| p.is_some()) {
        return Err(busy("A jumpscare is already playing."));
    }
    let enemies = unity::service(class!("TwoPixels.Enemy", "EnemyService"))?;
    // The game's busy check sees a death only once the HUD hides, after the death's own scare,
    // which this one would take over
    if dying(enemies)? {
        return Err(busy("The player is dying."));
    }
    let player = method!("TwoPixels.Player", "PersistentPlayer", "get_Instance", 0)?.call(null_mut(), &mut [])?;
    if !unity::alive(player) {
        return Err(not_in_game("PersistentPlayer"));
    }
    let enemies = unity::find_all(class!("TwoPixels.Enemy", "EnemyController")?)?;
    let Some(enemy) = unity::first_in(enemies, unity::in_scene)? else {
        return Err(not_now("The creature isn't in this shift yet."));
    };

    let scare: Obj = field!("TwoPixels.Enemy", "EnemyController", "jumpscare")?.get(enemy);
    let scare = unity::alive(scare).then_some(scare);
    let black = field!("TwoPixels.Enemy", "EnemyJumpscare", "blackAtVoiceEnd")?;
    let fade = field!("TwoPixels.Enemy", "EnemyJumpscare", "fadeToBlack")?;
    let (mut black_at_voice_end, mut fade_to_black) = (false, false);
    if let Some(scare) = scare {
        // They gate the scare's fades to black, which lead into the death screen. Restored on
        // release: blackAtVoiceEnd back before the scare's end would cut to black again.
        black_at_voice_end = black.get::<u8>(scare) != 0;
        fade_to_black = fade.get::<u8>(scare) != 0;
        black.set(scare, 0u8);
        fade.set(scare, 0u8);
    }
    PLAYING.set(Some(Scare {
        enemy: Pin::new(enemy),
        scare: scare.map(Pin::new),
        black_at_voice_end,
        fade_to_black,
        started: Instant::now(),
        day: day as usize,
    }));

    let played = (|| {
        unity::set_active(unity::game_object(enemy)?, true)?;
        let t = unity::transform(player)?;
        let mut spot = unity::position(t)?.add(unity::forward(t)?.scale(1.5));
        method!("TwoPixels.Helper", "TrailerShotRunner", "PlaceEnemy", 1)?.call(null_mut(), &mut [arg(&mut spot)])?;
        method!("TwoPixels.Enemy", "EnemyController", "CatchWithoutDeath", 0)?.call(enemy, &mut [])?;
        // No callback: the game checks it for null, and the scare's end clears its _sequence,
        // which the tick watches
        method!("TwoPixels.Enemy", "EnemyController", "PlayJumpscare", 1)?.call(enemy, &mut [null_mut()])?;
        Ok::<(), String>(())
    })();
    if let Err(e) = played {
        release();
        return Err(e.into());
    }
    Ok(())
}

/// The game's own catch and death: in Hardcore its death flow deletes the save slot, which the
/// streamer allows (Tokio's MCP asks first).
pub fn kill() -> Done {
    let enemies = unity::service(class!("TwoPixels.Enemy", "EnemyService"))?;
    if PLAYING.with_borrow(|p| p.is_some()) {
        return Err(busy("A jumpscare is playing."));
    }
    // Every kill counts: one sent during a death kills again after the respawn
    if dying(enemies)? {
        return Err(busy("The player is already dying."));
    }
    method!("TwoPixels.Enemy", "EnemyService", "CatchPlayerOutright", 0)?.call(enemies, &mut [])?;
    Ok(())
}

pub fn dying(enemies: Obj) -> Result<bool, String> {
    unbox_bool(method!("TwoPixels.Enemy", "EnemyService", "get_IsDeathFlowActive", 0)?.call(enemies, &mut [])?)
}

pub fn tick(day: Obj) -> Result<(), String> {
    let Some((ended, same_shift)) = PLAYING.with_borrow(|p| {
        p.as_ref().map(|s| {
            let sequence = field!("TwoPixels.Enemy", "EnemyJumpscare", "_sequence");
            // Without an EnemyJumpscare the game ends the scare at once
            let over = match (&s.scare, sequence) {
                (Some(scare), Ok(sequence)) => sequence.get::<usize>(scare.get()) == 0,
                (Some(_), Err(_)) => false,
                (None, _) => true,
            };
            (over || s.started.elapsed() >= RELEASE_AFTER, s.day == day as usize)
        })
    }) else {
        return Ok(());
    };
    if !same_shift {
        // Its creature and screen went with the shift; releasing now would clear the new one's fade
        log!("The shift ended during a jumpscare.");
        if let Some(s) = PLAYING.take() {
            s.enemy.free();
            if let Some(scare) = s.scare {
                scare.free();
            }
        }
    } else if ended {
        release();
    }
    Ok(())
}

fn release() {
    let Some(s) = PLAYING.take() else { return };
    let enemy = s.enemy.get();
    let scare = s.scare.as_ref().map(Pin::get);

    // A creep variant cuts to black whatever the flags say, and only the death flow clears it
    step("ScreenFade.Clear", || {
        method!("TwoPixels.Helper", "ScreenFade", "Clear", 0)?.call(null_mut(), &mut [])?;
        Ok(())
    });
    // The scare took over the camera and turned off the player's controls
    step("PlayerCameraFocus.Release", || {
        let (mut seconds, mut ease) = (0.5f32, EASE_IN_OUT_SINE);
        method!("TwoPixels.Helper", "PlayerCameraFocus", "Release", 2)?
            .call(null_mut(), &mut [arg(&mut seconds), arg(&mut ease)])?;
        Ok(())
    });
    if let Some(scare) = scare {
        step("flags", || {
            field!("TwoPixels.Enemy", "EnemyJumpscare", "blackAtVoiceEnd")?.set(scare, s.black_at_voice_end as u8);
            field!("TwoPixels.Enemy", "EnemyJumpscare", "fadeToBlack")?.set(scare, s.fade_to_black as u8);
            Ok(())
        });
    }
    step("ClearCatch", || {
        method!("TwoPixels.Enemy", "EnemyController", "ClearCatch", 0)?.call(enemy, &mut [])?;
        Ok(())
    });
    // Deactivating it stops the scare's coroutine and its tweens if it was interrupted
    step("ParkEnemy", || {
        method!("TwoPixels.Helper", "TrailerShotRunner", "ParkEnemy", 0)?.call(null_mut(), &mut [])?;
        Ok(())
    });
    if let Some(scare) = scare {
        // The scare's end does this itself; an interrupted one doesn't
        step("lens", || {
            let lens: Obj = field!("TwoPixels.Enemy", "EnemyJumpscare", "lensVolume")?.get(scare);
            if unity::alive(lens) {
                unity::class_of(lens).field("weight")?.set(lens, 0f32);
            }
            Ok(())
        });
    }
    s.enemy.free();
    if let Some(scare) = s.scare {
        scare.free();
    }
}

// DG.Tweening.Ease.InOutSine
const EASE_IN_OUT_SINE: i32 = 4;

// Each step runs even when one before it failed, so the screen, the camera and the flags come back
fn step(name: &str, f: impl FnOnce() -> Result<(), String>) {
    if let Err(e) = f() {
        log!("Jumpscare release, {name}: {e}");
    }
}
