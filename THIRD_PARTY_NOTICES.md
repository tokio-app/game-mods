# Third-party notices

The mods are MIT ([`LICENSE`](LICENSE)). `version.dll` holds this project's code and the two rows below.

| What                                                         | License                                                              | How it's used                                                                                            |
| ------------------------------------------------------------ | -------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| [Rust's standard library](https://github.com/rust-lang/rust) | MIT or Apache-2.0                                                    | Compiled into `version.dll`.                                                                             |
| Microsoft's C runtime (static)                               | Visual Studio's license, which allows redistributing it in a program | Linked into `version.dll` by the MSVC toolchain, so players don't need the Visual C++ runtime installed. |

The games and Unity belong to their owners. The mods contain none of their code: `version.dll` calls it at runtime through IL2CPP's API in the game's own `GameAssembly.dll`.
