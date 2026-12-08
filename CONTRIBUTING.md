# Contributing

Thanks for your interest! ClearBar does **one thing** and aims to stay tiny. Please keep these goals in mind:

- **No options.** Blur, colours and per-window looks are what TranslucentTB is for.
- **No third-party crates, no standard library.** Windows APIs are declared by hand.
- **Nothing busy in the background.** The resident program sleeps in `GetMessage`.
- **Be a polite guest in Explorer.** The DLL does its work once, then disconnects. It never panics and never returns an error to Explorer.

## Building and checking

```powershell
cargo build --release
cargo fmt --check
cargo clippy --release --all-targets --all-features -- -D warnings
```

CI runs the same checks on every push and pull request.

## When the effect stops working

A Windows update has probably renamed something in the taskbar. Build the diagnostic version, which lists every visual element of Explorer in `%TEMP%\clearbar-trace.txt`:

```powershell
cargo build --release --features clearbar-tap/trace
target\release\clearbar.exe --apply
```

Look for the element that paints the background (today `BackgroundFill`, inside `Taskbar.TaskbarBackground`) and update `on_tree` in `tap/src/lib.rs`. The list contains the names of Explorer's interface elements; read it before you share it.

## Pull requests

Keep each pull request focused, and say which Windows version you tested it on. By contributing, you agree that your contribution is licensed under the project's [GPL-3.0-or-later](LICENSE) licence.

Please follow the [code of conduct](CODE_OF_CONDUCT.md). Security problems go through private reporting, see [SECURITY.md](SECURITY.md).
