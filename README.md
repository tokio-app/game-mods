# Tokio game mods

Mods that connect games to [Tokio](https://tokio.ialfaro.com), so your LIVE's gifts, follows and chat can change the game while you play. Tokio's **Games** page decides what each event does.

| Game                                                       | The mod goes next to      | Downloads                                                                                      |
| ---------------------------------------------------------- | ------------------------- | ---------------------------------------------------------------------------------------------- |
| [Minecraft: Java Edition](minecraft/README.md)             | your other Fabric mods    | [Releases](https://github.com/tokio-app/game-mods/releases?q=minecraft&expanded=true)          |
| [Playrooms](native/playrooms/README.md)                    | `Playrooms.exe`           | [Releases](https://github.com/tokio-app/game-mods/releases?q=playrooms&expanded=true)          |
| [Ball Picker](native/ballpicker/README.md)                 | `BallPicker.exe`          | [Releases](https://github.com/tokio-app/game-mods/releases?q=ballpicker&expanded=true)         |
| [PEAK](native/peak/README.md)                              | `PEAK.exe`                | [Releases](https://github.com/tokio-app/game-mods/releases?q=peak&expanded=true)               |
| [One Million Coins](native/onemillioncoins/README.md)      | `One Million Coins.exe`   | [Releases](https://github.com/tokio-app/game-mods/releases?q=onemillioncoins&expanded=true)    |
| [Shred a Billion](native/shredabillion/README.md)          | `ShredABillion.exe`       | [Releases](https://github.com/tokio-app/game-mods/releases?q=shredabillion&expanded=true)      |
| [Quadrillion Carrots](native/quadrillioncarrots/README.md) | `Quadrillion_Carrots.exe` | [Releases](https://github.com/tokio-app/game-mods/releases?q=quadrillioncarrots&expanded=true) |
| [Drink the Ocean](native/drinktheocean/README.md)          | `DrinkTheOcean.exe`       | [Releases](https://github.com/tokio-app/game-mods/releases?q=drinktheocean&expanded=true)      |
| [How to Fish](native/howtofish/README.md)                  | `How to Fish.exe`         | [Releases](https://github.com/tokio-app/game-mods/releases?q=howtofish&expanded=true)          |

Minecraft's install is in [its README](minecraft/README.md). What follows is for the other games, on Windows only.

## Install

In Tokio, open **Games**, pick the game and select **Install**. Tokio keeps the mod up to date. [Each game's page](https://tokio.ialfaro.com/docs/features/games/) has the steps and what viewers can do there.

To install one by hand:

1. Download the game's zip and unzip `version.dll` from it.
2. Close the game, and put `version.dll` next to its exe. In Steam, right-click the game, then **Manage → Browse local files**. How to Fish's exe is one folder deeper, in another `How to Fish` folder.

To uninstall, delete `version.dll`.

## Connect

Turn the game on in Tokio's **Games** page, then start it. The mod connects by itself, and keeps trying while Tokio isn't there. It writes what it does to `Tokio<Game>.log`, next to the game's exe.

If Tokio runs on another PC, set that PC's IP address in `Tokio<Game>.ini`, beside the log, and restart the game:

```ini
[Tokio]
Address=192.168.1.20
```

## Build

`AGENTS.md` has how to build and test, and `PROTOCOL.md` how these mods and Tokio talk.

## License

MIT ([`LICENSE`](LICENSE)). See [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

The mods contain no game code. Not made, approved or supported by the games' developers. Tokio is not affiliated with TikTok or ByteDance.
