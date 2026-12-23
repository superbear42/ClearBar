# ClearBar

[繁體中文](README.md) | **English**

Makes the Windows 11 taskbar fully transparent so your wallpaper shows through, then fades into blurred glass toward the notification area (clock, network, volume). There is no visible edge, and the text stays readable.
If you use [Argus](https://github.com/Ray-lea/Argus) to show CPU, memory and network speed on the taskbar, it is included in the blurred area.

The interface is in English or Chinese and follows your Windows display language.

- `ClearBar 1.3.exe` (about 42 KB) loads the dll into File Explorer, then waits without using the CPU. If File Explorer restarts, it attaches again.
- `ClearBar 1.3.dll` (about 72 KB) changes the taskbar from inside File Explorer. It is notified when the taskbar changes, and checks the position of Argus once a second.

Keep both files in the same folder with the same name, apart from the extension.

## Usage

1. Exit TranslucentTB and turn off its option to start with Windows. The two cannot be used together.
2. Open `ClearBar 1.3.exe`. If you were just using TranslucentTB or an older version, it may ask to restart File Explorer. Choose Yes.
3. **Open it again** to get the menu: glass strength, start with Windows, restore and quit.

To remove it, choose "Restore taskbar and quit" from the menu, restart the computer, then delete the folder.
Settings are stored under `HKEY_CURRENT_USER\Software\ClearBar` in the registry. Leaving them there does no harm.

## Safety

- If File Explorer restarts within a minute of the change, ClearBar stops itself instead of attaching again and again.
- It does not use the network, does not need administrator rights, and does not modify system files.

## How it works

The Windows 11 taskbar is drawn with XAML, which other programs cannot reach from outside, so:

1. `exe/src/main.rs` loads the dll into File Explorer with `SetWindowsHookEx`. It also holds the menu and the English and Chinese text.
2. `dll/src/tap.rs` gets the list of taskbar elements through the XAML diagnostics interface built into Windows (`InitializeXamlDiagnosticsEx`).
3. `dll/src/bar.rs` replaces `BackgroundFill` and `BackgroundStroke` with transparent brushes.
4. `dll/src/glass.rs` places a sheet of glass at the very back of the taskbar and keeps its width in step with `SystemTrayFrameGrid` and the Argus window.
5. `dll/src/fade.rs` defines how the glass looks: three blur layers from light to heavy, each with its own gradient mask, plus a faint tint with the same kind of gradient. To change the blur or how far it fades, edit the numbers at the top of the file.
   - `effect.rs` describes the "blur plus mask" effect.
   - `png.rs` generates the mask images in memory.

If the system does not support the gradient blur, it falls back to rounded glass, then to a plain color.

The element names are internal to Windows. An update from Microsoft may rename them, and the code would have to follow.

The approach was informed by the public source code of [TranslucentTB](https://github.com/TranslucentTB/TranslucentTB) and the [Windhawk Taskbar Styler](https://github.com/ramensoftware/windhawk-mods). The code here was written anew in Rust. Code comments are in Traditional Chinese.

## Building

It does not use the standard library, so you need nightly Rust and MinGW:

```
rustup toolchain install nightly --component rust-src
rustup target add x86_64-pc-windows-gnu --toolchain nightly
set RUSTFLAGS=-Zfunction-sections=yes
cargo +nightly build --release --target x86_64-pc-windows-gnu -Zbuild-std=core,alloc,panic_abort -Zbuild-std-features=compiler-builtins-mem
```

Both output files are named `ClearBar`. If you rename them, give both the same name.

`bindings.rs` is generated from the official Windows metadata. To add APIs, edit `tools/bindgen` and run `cargo run` there.

## Versions

- **1.3**: English added to the interface and documentation. Looks the same as 1.2.
- **1.2**: Edgeless glass that blurs gradually. Can be upgraded to directly from older versions.
- **1.1**: Glass panel on the right, including Argus.
- **1.0**: Transparent taskbar with a plain color behind the notification area.
