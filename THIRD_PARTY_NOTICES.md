# Third-party notices

The mods are MIT ([`LICENSE`](LICENSE)). The native `version.dll` holds this project's code and the first two rows below; the C# mod's DLL holds only this project's code.

| What | License | How it's used |
| ---- | ------- | ------------- |
| [Rust's standard library](https://github.com/rust-lang/rust) | MIT or Apache-2.0 | Compiled into `version.dll`. |
| Microsoft's C runtime (static) | Visual Studio's license, which allows redistributing it in a program | Linked into `version.dll` by the MSVC toolchain, so players don't need the Visual C++ runtime installed. |
| [BepInEx](https://github.com/BepInEx/BepInEx) | LGPL-2.1 | Loads the C# mod. Players install it; the mods link against `BepInEx.Core` and `BepInEx.Unity.IL2CPP` at runtime. |
| [Il2CppInterop](https://github.com/BepInEx/Il2CppInterop) | LGPL-3.0 | Comes with BepInEx. Lets the mods call the game's code; they link against `Il2CppInterop.Runtime` at runtime. |
| [xunit](https://github.com/xunit/xunit), [xunit.runner.visualstudio](https://github.com/xunit/visualstudio.xunit) | Apache-2.0 | Tests only. |
| [Microsoft.NET.Test.Sdk](https://github.com/microsoft/vstest) | MIT | Tests only. |

The games and Unity belong to their owners. The mods contain none of their code: the native DLL calls it at runtime through IL2CPP's API in the game's own `GameAssembly.dll`, and the C# mod through the assemblies BepInEx generates on each player's PC (`BepInEx\interop`), which this repository never holds.
