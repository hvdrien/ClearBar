# Architecture

Two files, both without the standard library or the C runtime.

| File | Source | Role |
|---|---|---|
| `clearbar.exe` | `app/src/main.rs` | Waits in the background and asks for the effect when it is needed |
| `clearbar_tap.dll` | `tap/src/lib.rs` | Loaded into Explorer, changes the taskbar |

```
 clearbar.exe (resident)             clearbar.exe --apply (short-lived)      explorer.exe
 sleeps in GetMessage    ──starts──► loads Windows.UI.Xaml.dll
                                     InitializeXamlDiagnosticsEx ──────────► loads clearbar_tap.dll
                                     waits for the event                     lists the visual tree
                                                                             sets the opacity to 0
                                     exits ◄──────── Local\ClearBar.Done ─── disconnects
```

## How the bar disappears

Since Windows 11 22H2, the taskbar background is drawn with XAML, by two rectangles called `BackgroundFill` and `BackgroundStroke` inside a `Taskbar.TaskbarBackground`. Only code running inside Explorer can change them. Windows provides a way in for developer tools, XAML diagnostics, and ClearBar uses it:

1. `InitializeXamlDiagnosticsEx` makes Explorer load the DLL.
2. The DLL subscribes to the visual tree. Windows lists every existing element.
3. The opacity of the two rectangles is set to 0 (or to 1, to give the bar back).
4. The DLL unsubscribes. It stays loaded, because unloading code from a running Explorer is risky, but nothing in it runs any more.

The opacity is changed rather than the colour, so the bar stays invisible even if Windows repaints the rectangles.

## Why a short-lived copy

`Windows.UI.Xaml.dll` takes a lot of memory and is only needed for a moment. The resident program therefore starts a copy of itself (`--apply` or `--restore`), which exits once done.

## When the effect is applied again

| Event | Why |
|---|---|
| `TaskbarCreated` | Explorer restarted |
| `WM_DISPLAYCHANGE` | A screen was added, removed or resized |
| `WM_SETTINGCHANGE` (`ImmersiveColorSet`) | The Windows theme or colours changed |

If Explorer restarts three times within a minute, ClearBar leaves it alone until its next launch: whoever is to blame, it should not be part of a crash loop.
