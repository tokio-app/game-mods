# Tokio game mods

Mods that connect games to [Tokio](https://tokio.ialfaro.com), so your LIVE's gifts, follows and chat can change the game while you play. Tokio's **Games** page decides what each event does. These are for games without a way in of their own; each mod is a [BepInEx](https://github.com/BepInEx/BepInEx) plugin that connects its game to Tokio.

| Game                                                              | Mod                  | Actions                                       |
| ----------------------------------------------------------------- | -------------------- | --------------------------------------------- |
| [Playrooms](https://store.steampowered.com/app/5037510/) | `TokioPlayrooms.dll` | [games/playrooms](games/playrooms/README.md) |

## Install

Windows only, like the games.

1. Download [BepInEx 6 bleeding-edge build 794 for Unity IL2CPP, Windows x64](https://builds.bepinex.dev/projects/bepinex_be/794/BepInEx-Unity.IL2CPP-win-x64-6.0.0-be.794%2B54792c7.zip). Other BepInEx builds may not work.
2. Extract it into the game's folder, next to the game's `.exe`. In Steam: right-click the game, **Manage → Browse local files**.
3. Start the game once and wait at its main menu: the first start takes a few minutes while BepInEx sets itself up. Then quit.
4. Download the mod's zip from the [latest release](https://github.com/tokio-app/game-mods/releases) and extract it into the game's folder too. It puts the mod in `BepInEx\plugins`.

## Connect

1. In Tokio, open **Games** and turn the game on.
2. Start the game. The mod connects by itself, and keeps trying while Tokio isn't there.

### Tokio on another PC

The mod connects to Tokio on the same PC. When Tokio runs on another PC, open the game's `BepInEx\config\com.ialfaro.tokio.<game>.cfg` (it's there after the first start with the mod) and set `Address` to that PC's IP address, then restart the game.

```ini
[Tokio]
Address = 192.168.1.20
```

## Build

`AGENTS.md` has how to build and test, and `PROTOCOL.md` how the mods and Tokio talk.

## License

MIT ([`LICENSE`](LICENSE)). See [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

The mods contain no game code. Not made, approved or supported by the games' developers. Tokio is not affiliated with TikTok or ByteDance.
