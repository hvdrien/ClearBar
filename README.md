<img src="docs/images/icon.png" width="96" alt="">

# ClearBar

**Makes the Windows 11 taskbar background invisible. Nothing else.**

The icons and the clock stay, the bar behind them disappears. ClearBar is two small files (about 33 KB in total) that use 1 MB of memory and no CPU at idle. It has no tray icon, no dependencies, and makes no network connections: open `clearbar.exe` to see a small window, then close it.

[Version française](README.fr.md)

> **Status:** early (0.x). Tested on one PC: Windows 11 26H2, 64-bit, one screen.

## Why not TranslucentTB?

[TranslucentTB](https://github.com/TranslucentTB/TranslucentTB) does much more: blur, acrylic, colours, different looks for maximised windows or the Start menu. If you only use its *Clear* mode, ClearBar gives the same result for less:

| | TranslucentTB 2026.4 | ClearBar 0.2.0 |
|---|---|---|
| Size on disk | 3.6 MB | 33 KB |
| Private memory | 66 MB | 1 MB |
| CPU at idle | about 1 % of a core | 0 |
| Threads | 25 | 1 |

Measured on the same PC, so take the figures as an order of magnitude.

## Install

1. Quit TranslucentTB or any similar tool.
2. Download the zip from the [latest release](../../releases/latest) and extract it into a folder of your own, for example `%LOCALAPPDATA%\Programs\ClearBar\`. Keep the two files together.
3. Open `clearbar.exe`, then click *Turn on* and *Start with Windows*.

ClearBar then appears in the Start menu, so you can find it with Windows search. Open it again at any time to turn it off, apply it again or uninstall it. The window shows whether ClearBar is on, whether it starts with Windows, and how much memory it uses. Once closed, it leaves nothing behind.

The same actions exist on the command line:

| Command | What it does |
|---|---|
| `clearbar` | Opens the window |
| `clearbar --install` | Starts ClearBar, now and with Windows |
| `clearbar --quit` | Stops it and gives the normal taskbar back |
| `clearbar --uninstall` | Same, and it no longer starts with Windows |

ClearBar starts with Windows through a task of the Task Scheduler, run at sign-in, which needs no administrator rights.

To remove it completely, click *Uninstall* (or run `clearbar --uninstall`), then delete the folder. Explorer keeps the DLL open: if Windows refuses to delete it, sign out and back in first.

> **Windows SmartScreen.** The program is not code-signed, so the first launch may show *Windows protected your PC*. Click *More info* → *Run anyway*. Each release lists the SHA-256 of the zip so you can check it (`Get-FileHash`).

## Limits

- The taskbar belongs to Explorer, so ClearBar has to load a small DLL into it. It does its work in a fraction of a second, then disconnects: see [docs/architecture.md](docs/architecture.md).
- A Windows update that rebuilds the taskbar can make the effect stop working until ClearBar is adapted.

## Build

You need Windows 11 and the [Rust toolchain](https://rustup.rs) (MSVC). There are **no third-party crates**.

```powershell
cargo build --release
# -> target\release\clearbar.exe and target\release\clearbar_tap.dll
```

If the linker reports `LNK1104`, the folder's path is too long: set `CARGO_TARGET_DIR` to a shorter one.

## Licence

[GPL-3.0 or later](LICENSE). Copyright © 2026 ClearBar contributors. ClearBar is independent from Microsoft and TranslucentTB, and contains no TranslucentTB code.
