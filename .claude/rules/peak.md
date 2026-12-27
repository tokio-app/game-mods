---
paths:
  - "native/peak/**"
---

# PEAK

PEAK (Steam 3527290, `PEAK.exe`; Unity 6000.3 on Mono). Its code is in `PEAK_Data/Managed/Assembly-CSharp.dll`, almost all of it in the global namespace (`field!("", "Character", …)`), and Photon's in `PhotonUnityNetworking.dll`. `native/peak/README.md` has each action's game call and what was checked in the game.

## What's decided

- Four kinds of actions and whatever else the game offers: statuses, items, pranks, creatures and weather (the user's call). Each joins Tokio's `MOD_ACTIONS.peak` only once it works in the game.
- Nothing is lost to a scout who can't feel it now: dead, passed out or invincible is `busy`, so it waits in Tokio's queue. The airport and the end screen are `not_in_game`, which bounds that wait to the climb.
- Reviving works alone too, while the scout is passed out (the user asked for it): hence the last minute instead of the game's 10 s, only while Tokio is connected. After a solo death the game ends the climb at once, and nothing undoes that short of patching its code.

## How the game works

- The owner's game decides: a client changes its own scout's statuses, afflictions, position and items, and PUN sends them on. `WarpPlayerRPC` is refused from anyone but the host, so the mod calls `WarpPlayer` on its own scout.
- Prefer the game's own calls that send the RPC themselves (`Fall`, `SetSkeleton`, `DieInstantly`, `TieNewBalloon`, `SetCurrentTarget`). An RPC with parameters needs a managed `object[]`, which the runtime API can't make; one without takes null.
- For the host's timers, set the field the host's game acts on (`WindChillZone.untilSwitch`), and it tells everyone.
- Items are in `Resources/0_Items`, everything else spawnable is in `Resources` itself. Unity looks them up whatever their case.
- Game updates break calls by changing their parameters: `AddStatus` has 7, and other mods broke when it gained one. The lookup fails by name and count, and the action answers `failed`.

## Traps

- `Character.Revive` warps to where the scout last died. For one who only passed out that's the world's origin or an older death, so `revive` heals them instead.
- The game's afflictions keep the longer of two when they stack, so the mod adds the seconds to the one that's running.
- `tornado` needs a `targetParent` with children. Only the desert's spawner has one, so it gets the scout's hip.
- `TumbleWeed` only rolls towards the world's -X, and only takes targets there.
- `CharacterInput`'s movement actions are static: reversed keys outlive the climb unless they're put back, and the game may have set them again meanwhile (`Keys::restore`).
- The game doesn't stop for its menu (`GUIManager.pauseMenu`), and dims its own bars with a layer that ours would be over: so ours hide. The top centre is the game's while the scout is out (whom they're watching, and a bar), so the messages start under it.
