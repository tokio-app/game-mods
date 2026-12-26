# Third-party notices

The mods are MIT ([`LICENSE`](LICENSE)). A native mod's `version.dll` holds this project's code and the two rows below. The Minecraft mod's notices are in [`minecraft/THIRD_PARTY_NOTICES.md`](minecraft/THIRD_PARTY_NOTICES.md).

| What                                                         | License                                                              | How it's used                                                                                            |
| ------------------------------------------------------------ | -------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| [Rust's standard library](https://github.com/rust-lang/rust) | MIT or Apache-2.0                                                    | Compiled into `version.dll`.                                                                             |
| Microsoft's C runtime (static)                               | Visual Studio's license, which allows redistributing it in a program | Linked into `version.dll` by the MSVC toolchain, so players don't need the Visual C++ runtime installed. |

The games, Unity and Godot belong to their owners. The mods contain none of their code: `version.dll` calls it at runtime, through the IL2CPP or Mono runtime a Unity game brings, or Godot's interface for extensions.
