# mouse-debounce

[ภาษาไทย](README.th.md)

Fixes a mouse that double-clicks when you click once. It sits in the Windows system tray and drops the false second click of a worn switch. Each button has its own on/off setting and threshold in milliseconds.

## Usage

1. Download `mouse_debounce.exe` from the [latest release](https://github.com/vimutti77/mouse-debounce/releases/latest) and run it. There is nothing to install.
2. Click the mouse icon in the system tray, then pick a button and a threshold. By default, only Back and Forward are filtered, at 80 ms.
3. The `blocked` number in the menu is how many false clicks have been dropped since the program started.
4. To run it when you sign in, tick **Start with Windows**. This remembers where the .exe is, so tick it again if you move the file.

If deliberate double-clicks get dropped, lower the threshold. If false ones still get through, raise it.

Settings are kept in `%APPDATA%\mouse_debounce\settings.txt`. For a value the menu does not list (1-500), edit that file and restart the program.

Requires 64-bit Windows 10 version 1703 or later.

### Windows SmartScreen warning

The .exe is not code-signed, so Windows may show "Windows protected your PC" the first time you run it. Choose **More info**, then **Run anyway**, or build it yourself from the source.

## Build

Needs [Rust](https://rustup.rs). There are no other dependencies.

    cargo test
    cargo build --release

The program ends up in `target\release\mouse_debounce.exe`.

## Limitations

- Windows that run as administrator are not filtered unless this program also runs as administrator.
- If the switch bounces at the start of a press-and-hold, the target program sees a short click instead of a hold.

## License

Copyright 2026 vimutti77. Licensed under the [Apache License 2.0](LICENSE).
