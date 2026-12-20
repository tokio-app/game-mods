# Tokio game mods

Mods that connect games to [Tokio](https://tokio.ialfaro.com), so your LIVE's gifts, follows and chat can change the game while you play. Tokio's **Games** page decides what each event does. These are for games without a way in of their own.

| Game                                                     | Mod           | Actions                                      |
| -------------------------------------------------------- | ------------- | -------------------------------------------- |
| [Playrooms](https://store.steampowered.com/app/5037510/) | `version.dll` | [games/playrooms](games/playrooms/README.md) |

## Install

Windows only, like the games.

1. Download `version.dll` from the [latest release](https://github.com/tokio-app/game-mods/releases).
2. Put it in the game's folder, next to `Playrooms.exe`. In Steam: right-click the game, **Manage → Browse local files**.

That's all: there's nothing else to install. To uninstall, delete `version.dll`.

If you installed the older BepInEx version of this mod (`BepInEx\plugins\TokioPlayrooms.dll`), delete that file: both would connect to Tokio and take the connection from each other.

## Connect

1. In Tokio, open **Games** and turn the game on.
2. Start the game. The mod connects by itself, and keeps trying while Tokio isn't there. It runs actions during a shift; at the main menu they don't run.

The mod writes what it does to `TokioPlayrooms.log`, next to `Playrooms.exe`.

### Tokio on another PC

The mod connects to Tokio on the same PC. When Tokio runs on another PC, open `TokioPlayrooms.ini` next to `Playrooms.exe` (it's there after the first start with the mod), set `Address` to that PC's IP address, then restart the game.

```ini
[Tokio]
Address=192.168.1.20
```

## Build

`AGENTS.md` has how to build and test, and `PROTOCOL.md` how the mods and Tokio talk.

## License

MIT ([`LICENSE`](LICENSE)). See [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

The mods contain no game code. Not made, approved or supported by the games' developers. Tokio is not affiliated with TikTok or ByteDance.
