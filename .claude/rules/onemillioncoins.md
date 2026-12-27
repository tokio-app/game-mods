---
paths:
  - "native/onemillioncoins/**"
---

# One Million Coins

One Million Coins (Steam 5258340, `One Million Coins.exe`; Unity 6000.6 on Mono). Its code is in `One Million Coins_Data/Managed/Assembly-CSharp.dll`, namespace `GoldDigger`. `native/onemillioncoins/README.md` has each action's game call and what was checked in the game.

## What's decided

- `coins` go straight into the bank, flying to the deposit machine, and `coins_back` takes them out of it and back into the pile (the user's calls). Neither has a cap: that's up to the streamer (the user's call). A million coins bank the whole vault but its last coin.
- Both at once cancel out: `coins_back` counts the coins still flying in, and waits for them (`coming`, `share`).
- Coins that come back and trap the player send them back to the start (the user's call).
- Gifts' coins don't count for the game's leaderboards. An action that helps sets `RankingEligible` to false, as the game's test mode does (`HELPS` in `game/mod.rs`). One that gives coins also makes the run's id too long for the Collectors leaderboard to count (`GIVES`, `LifetimeCoinStats.Record`), after recording what the player banked until then. A new action goes in those lists when it does the same.
- **Never write `SaveManager._statisticsValid`** for that. The save it leaves has no receipt, and one save without it stops the player's whole lifetime history from syncing (`LifetimeCoinStats.ImportSave` reads every slot).
- The blackout is black fog (the user's call, over cutting the view short and over turning the lamps off).
- The shovel, the magnet and the pocket bank, which a player can earn, have the four tool actions. The other 13 tools are in the game's files but this version never gives them, so they're only lent (the user's call).
- The game's tool bar has four places. The mod draws the other tools after them, with the game's own methods (the user's call).

## How the game works

- `GameProgressManager.Instance` is the run, there only in a vault; `GameSceneController` holds everything else (`Scene`). `GoldDiggerHUD.BlocksGameplay` covers the pause, the menus, the background, the lift and the ending.
- Every coin is in the pile, the bag, the bank, a trap or on the floor. **The game refuses to load a save where they don't add up** (`TryDecodeDensity`: the pile holds 1,000,000 − `CollectedCoins`; `ValidSpills`: the rest is no more than `CollectedCoins`). So the pile and the books change in the same frame, whatever fails after.
- Money is only the bank's count: nothing costs money in this version.
- The pile is 56 × 56 columns, each cut by the vault's floors into layers (`GranularPileModel`). A column's coins are one list, and `_layerCounts` says how many of them each layer has.
- Skill points come from coins collected. `_legacySkillPointCredit` holds the ones that don't, and is saved. A load drops the skills there are no points for, so `coins_back` tops it up to what's spent (`keep_skills`).
- `_skillBonuses` is worked out again from the learned skills at each load, and never saved. A skill learned during an effect adds to what the mod wrote, so `own` keeps that part apart. It's a struct inside the object: `Field::inside` finds its fields.
- Tools read the bonuses at each grab, so a change works at once.
- `GameProgressManager.OwnsItem` is what everything goes by for tools: `IsToolUnlocked` (the keys, the wheel, the bar), `PlacePocketBank` and `CanThrowGrenade`. So that's the one the mod hooks (`tools.rs`). Hooked one level up, at `IsToolUnlocked`, a lent pocket bank couldn't be placed and G threw no lent grenade.
- Loading a vault asks it too, for the tool in hand and a standing pocket bank, before the mod's tick sees the new vault. So what viewers said is kept with the vault it was said in (`VAULT`, `BARE`).
- A pocket bank that stands goes on banking whoever has it: taking the tool away also packs it (`PackPocketBank`).
- A thrown grenade ("trap" in the code) fills up again until a bag takes all it holds at once, up to 1,200 coins, which a small bag never does. The save keeps it too, so it would stay for good. Taking the tool away bursts it onto the floor (`coins::burst`).
- The screen is IMGUI (`GoldDiggerHUD`), over Unity's UI. `DrawOverdriveShortcut` is the last thing the tool bar draws, and gets the bag's place: a place too close to the bag goes in the row above (`place`, the game's own rule).

## Traps

- `ImportCounts` is the game's only way to put coins in, made for old saves. It deals each column's coins to its layers from the bottom, so they'd move into the floors the player dug out below: `put_back` writes the layers' own counts over it right after. It takes about 20 ms.
- A layer with no coins at first (`_initialLayers`) is over the roof or inside a wall. A coin there can't be dug up, and the vault could never be finished.
- The pile's surface isn't solid from inside: coins that come back over the player bury them for good. So a big return lands in waves (`WAVE`), and the player is lifted while it slides (`keep_on_top`).
- The vault's middle is open up to the roof, with galleries along its walls. Coins fill the middle beside a player under a gallery and wall them in, which is `Tide::Shut`. Their own floor keeps `HEADROOM` under its ceiling until then.
- The game samples the vault's solids from about 40.8 metres down, where its first coins reach (`SampleStaticSupports`). So the pile knows the galleries and their beams, but not the platform by the machine, where the user got trapped: `way_out` asks a ray what's over each column that only has the roof.
- What traps the player is having no way out, never a low ceiling: they're 1.8 metres tall and dig under 1.83. The roof isn't a ceiling either. It's at 47.25 metres, 5 over a full pile, so a column is in the open when its coins can't get near what's over it.
- Taking 500,000 coins lowers the vault's middle by about 20 metres. Test with the player down there, not on the platform by the machine.
- `ValidateInventory` is the game's own check of the pile: call it in a test build after changing how coins move.
- The walking speed takes a negative bonus: that's all `reverse_controls` is.
- `TerminalCameraFocus` and the ending save the camera's field of view and give it back, so a narrowed one would stay for good. `tunnel_vision` changes the projection instead.
- The camera's own turn is set by the game on every frame of play, and by nobody while a menu is open: effects set it whole, never add to it.
- The vault's fog is on, in linear mode. A Unity build keeps only the fog modes its scenes use, so another mode may draw nothing.
- `ExtractWallCoins` sorts the whole pile's 3,136 columns at each call (about 2 ms), so a delivery takes its coins every 0.1 s, not on every frame.
- `ExtractWallCoins` takes any `List<GranularCoinPose>` for the poses it hands back. The mod lends it `ToolController._granularFeedback`, which each tool empties before it uses it.
