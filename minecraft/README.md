# Tokio for Minecraft

A Fabric mod for Minecraft: Java Edition 26.3 that connects your world to [Tokio](https://tokio.ialfaro.com), so your LIVE's gifts, follows and chat can spawn mobs, give you items and run commands while you play. It works in single-player worlds and in LAN worlds you host, and cheats can stay off.

[Tokio's Minecraft page](https://tokio.ialfaro.com/docs/features/games/#java-edition) is the full guide, with every step, hazard and mob attack.

## Install

1. Install [Fabric Loader](https://fabricmc.net/use/installer/) for Minecraft 26.3.
2. Put [Fabric API](https://modrinth.com/mod/fabric-api) for 26.3 in your `mods` folder.
3. Put `tokio-<version>.jar` there too. [Tokio's page](https://tokio.ialfaro.com/docs/features/games/#java-edition) links the newest one, and shows how Tokio can install it for you.

## Connect

1. In Tokio, open **Games** and turn on **Minecraft**.
2. Open a world.
3. Type the command Tokio shows in the chat, like `/tokio connect 192.168.1.20:37892`. On the same PC as Tokio, `/tokio connect` is enough.

Type it again each time you open the world.

| Command                        | What it does                                                   |
| ------------------------------ | -------------------------------------------------------------- |
| `/tokio`                       | Says whether the world is connected to Tokio                   |
| `/tokio connect [address]`     | Connects to Tokio, at `localhost:37892` by default             |
| `/tokio disconnect`            | Disconnects from Tokio                                         |
| `/tokio meteor [count]`        | Drops 1 to 100 meteors on you, 1 by default                    |
| `/tokio laser [super [duper]]` | Fires a laser at you from the sky: plain, super or super duper |
| `/tokio morph <mob> [seconds]` | Turns you into a mob, until you turn back or for the seconds   |
| `/tokio unmorph`               | Turns you back                                                 |

Only the world's host can use them. When you type the last four yourself, they need cheats on. Tokio's **Hazard**, **Turn into mob** and **Back to normal** steps don't.

## Mobs Tokio spawns

- They don't burn in daylight, but fire and lava still burn them.
- For their first second they attack no one. Then the hostile ones come after you and don't give up, even endermen and piglins. Animals and neutral mobs, like wolves and iron golems, are left alone.
- They keep the tag `tokio`, so a command can find them with `@e[tag=tokio]`.

## Meteors and lasers

- **Meteor:** a burning rock falls to the ground under you, even when you fly. You have 2 seconds to get out of the way. With a count, the rest land around you.
- **Laser:** a red beam follows you for 2 seconds and stops. A second later it blasts a hole there.
- **Super laser:** night falls on your screen, lightning strikes around you, and the beam bores a tunnel about 60 blocks down, through anything but bedrock.
- **Super duper laser:** a super laser that first burns down through the ground over you, so it reaches you underground.

They break blocks and start fires like TNT, or only hurt while the `tnt_explodes` game rule is off. Their particles follow your **Particles** setting.

## Turning into a mob

You can be any living mob, bosses included. You get its size, health, damage, armor, pace and sounds, and what it can do: flying mobs fly, spiders climb walls, fish drown on land, zombies burn in the sun.

- Press **R** to use the mob's own attack where you look, like a wither's skulls or a Warden's sonic boom, and hold it to keep attacking. Mobs that only bite or punch hit with left-click. The key is **Mob attack** in **Options → Controls → Key Binds**, under **Tokio**.
- Your attacks never hurt you or other players. Their blasts break blocks, and the Ender Dragon smashes through what it flies into, unless the `mob_griefing` game rule is off.
- While you're a mob for a set time, the next one waits its turn. **Back to normal** also drops the ones waiting.
- If you die, you respawn as the mob for the time you had left. Closing the world turns you back.

## In a LAN world

What Tokio does is for you alone: its mobs never go after other players, and its explosions, lightning, arrows and potions don't hurt them. Only an evoker's vexes and a ravager's roar can. Only you see the meteors, the lasers and their night. What they leave behind, like broken blocks, fire and lava, is everyone's.

Guests need the mod to see you as a mob. Without it, they see you as a player.

## Build

With JDK 25 as `JAVA_HOME`, `./gradlew build` makes `build/libs/tokio-<version>.jar`. The repository's `AGENTS.md` has the rest, and [`PROTOCOL.md`](PROTOCOL.md) how the mod and Tokio talk.

## License

MIT ([`LICENSE`](LICENSE)). See [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft. Tokio is not affiliated with TikTok or ByteDance.
