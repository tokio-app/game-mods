# Tokio game mods

Mods that connect games to [Tokio](https://tokio.ialfaro.com), so your LIVE's gifts, follows and chat can change the game while you play. Tokio's **Games** page decides what each event does. These are for games without a way in of their own.

| Game                                                               | Mod                                      | Details                                                          |
| ------------------------------------------------------------------ | ---------------------------------------- | ---------------------------------------------------------------- |
| Minecraft: Java Edition                                            | `tokio-<version>.jar`, a Fabric mod      | [minecraft](minecraft/README.md)                                 |
| [Playrooms](https://store.steampowered.com/app/5037510/)           | `tokio-playrooms-<version>.zip`          | [native/playrooms](native/playrooms/README.md)                   |
| [Ball Picker](https://store.steampowered.com/app/5035380/)         | `tokio-ballpicker-<version>.zip`         | [native/ballpicker](native/ballpicker/README.md)                 |
| [PEAK](https://store.steampowered.com/app/3527290/)                | `tokio-peak-<version>.zip`               | [native/peak](native/peak/README.md)                             |
| [One Million Coins](https://store.steampowered.com/app/5258340/)   | `tokio-onemillioncoins-<version>.zip`    | [native/onemillioncoins](native/onemillioncoins/README.md)       |
| [SHRED A BILLION](https://store.steampowered.com/app/5472080/)     | `tokio-shredabillion-<version>.zip`      | [native/shredabillion](native/shredabillion/README.md)           |
| [Quadrillion Carrots](https://store.steampowered.com/app/5152560/) | `tokio-quadrillioncarrots-<version>.zip` | [native/quadrillioncarrots](native/quadrillioncarrots/README.md) |
| [Drink the Ocean](https://store.steampowered.com/app/3498670/)     | `tokio-drinktheocean-<version>.zip`      | [native/drinktheocean](native/drinktheocean/README.md)           |
| [How to Fish](https://store.steampowered.com/app/4001890/)         | `tokio-howtofish-<version>.zip`          | [native/howtofish](native/howtofish/README.md)                   |

Each game's mod has its own releases, tagged `<game>-v<version>`: [Minecraft's](https://github.com/tokio-app/game-mods/releases?q=minecraft&expanded=true), [Playrooms'](https://github.com/tokio-app/game-mods/releases?q=playrooms&expanded=true), [Ball Picker's](https://github.com/tokio-app/game-mods/releases?q=ballpicker&expanded=true), [PEAK's](https://github.com/tokio-app/game-mods/releases?q=peak&expanded=true), [One Million Coins'](https://github.com/tokio-app/game-mods/releases?q=onemillioncoins&expanded=true), [Shred a Billion's](https://github.com/tokio-app/game-mods/releases?q=shredabillion&expanded=true), [Quadrillion Carrots'](https://github.com/tokio-app/game-mods/releases?q=quadrillioncarrots&expanded=true), [Drink the Ocean's](https://github.com/tokio-app/game-mods/releases?q=drinktheocean&expanded=true), [How to Fish's](https://github.com/tokio-app/game-mods/releases?q=howtofish&expanded=true). Minecraft's install and its commands are in [its README](minecraft/README.md); the rest of this page is about the other games.

## Install

Windows only, like the games.

1. Download the game's zip from its releases, and unzip `version.dll` from it.
2. Put `version.dll` in the game's folder, next to its exe (`Playrooms.exe`, `BallPicker.exe`, `PEAK.exe`, `One Million Coins.exe`, `ShredABillion.exe`, `Quadrillion_Carrots.exe`, `DrinkTheOcean.exe` or `How to Fish.exe`). In Steam: right-click the game, **Manage → Browse local files**. How to Fish's exe is one folder deeper, in another folder named `How to Fish`.

That's all: there's nothing else to install. To uninstall, delete `version.dll`. Close the game before you replace or delete it: Windows keeps it in use while the game runs.

## Connect

1. In Tokio, open **Games** and turn the game on.
2. Start the game. The mod connects by itself, and keeps trying while Tokio isn't there. Actions run during a shift in Playrooms, in the yard in Ball Picker, on the island in PEAK, in the vault in One Million Coins and Shred a Billion, and in a loaded save in Quadrillion Carrots; at the main menu they don't. Drink the Ocean's wait until you're out of its menus, and How to Fish's until you can play. In How to Fish most need you to host, or to play alone.

The mod writes what it does to `TokioPlayrooms.log`, `TokioBallPicker.log`, `TokioPeak.log`, `TokioOneMillionCoins.log`, `TokioShredABillion.log`, `TokioQuadrillionCarrots.log`, `TokioDrinkTheOcean.log` or `TokioHowToFish.log`, next to the game's exe.

### Tokio on another PC

The mod connects to Tokio on the same PC. When Tokio runs on another PC, open `TokioPlayrooms.ini` or `TokioBallPicker.ini` next to the game's exe (it's there after the first start with the mod), set `Address` to that PC's IP address, then restart the game.

```ini
[Tokio]
Address=192.168.1.20
```

## Build

`AGENTS.md` has how to build and test, and `PROTOCOL.md` how these mods and Tokio talk (Minecraft's is in `minecraft/PROTOCOL.md`).

## License

MIT ([`LICENSE`](LICENSE)). See [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

The mods contain no game code. Not made, approved or supported by the games' developers. Tokio is not affiliated with TikTok or ByteDance.
