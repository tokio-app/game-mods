# Third-party notices

The mods are MIT ([`LICENSE`](LICENSE)). Each mod's DLL holds only this project's code: nothing below is bundled in it.

| What | License | How it's used |
| ---- | ------- | ------------- |
| [BepInEx](https://github.com/BepInEx/BepInEx) | LGPL-2.1 | Loads the mods. Players install it; the mods link against `BepInEx.Core` and `BepInEx.Unity.IL2CPP` at runtime. |
| [Il2CppInterop](https://github.com/BepInEx/Il2CppInterop) | LGPL-3.0 | Comes with BepInEx. Lets the mods call the game's code; they link against `Il2CppInterop.Runtime` at runtime. |
| [xunit](https://github.com/xunit/xunit), [xunit.runner.visualstudio](https://github.com/xunit/visualstudio.xunit) | Apache-2.0 | Tests only. |
| [Microsoft.NET.Test.Sdk](https://github.com/microsoft/vstest) | MIT | Tests only. |

The games and Unity belong to their owners. The mods contain none of their code: they call it at runtime through the assemblies BepInEx generates on each player's PC (`BepInEx\interop`), which this repository never holds.
