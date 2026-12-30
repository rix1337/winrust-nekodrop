<p align="center"><img src="media/icon.png" width="96" alt="NekoDrop Bar"></p>
<h1 align="center">NekoDrop Bar</h1>
<p align="center"><a href="https://github.com/zheznanohana/nekodrop">NekoDrop</a> on the <a href="https://github.com/HuhDept/WinRust">WinRust</a> bar: the devices around you, one click away.</p>

<p align="center"><img src="media/request.png" width="380" alt="An iPad wants to send photos, with Accept and Decline"> <img src="media/files.png" width="380" alt="Three files wait for a click on a device"></p>

NekoDrop brings AirDrop, Quick Share, LocalSend and more to Windows. This small panel puts its devices next to the tray, in the colors and font of your WinRust style. NekoDrop still does all the work and has to be installed. The panel is titled "AirDrop" because that is what most people look for.

## Features

- Click the tray icon to see the devices nearby.
- Click a device to pick files, or drop files on it. Drop them elsewhere on the panel to choose the device afterwards.
- Send the clipboard with one button.
- Alerts you like AirDrop does: a sound and a small card with **Accept** and **Decline**, then the progress, then a button that shows the file in its folder. Also for files NekoDrop accepts on its own. Alert and sound can be turned off, and neither interrupts a game or a presentation.
- The icon gets a red dot while somebody waits for an answer.
- One icon, not two: on the WinRust bar it takes the place of NekoDrop's own, which comes back when you close NekoDrop Bar. You can turn that off in the right-click menu. On the normal Windows taskbar, drag NekoDrop's icon behind the arrow.
- Progress of every transfer, with a cancel button.
- Arrow keys, Enter, Ctrl+V and Esc work too.
- Follows your WinRust style and language live. Also works on the normal Windows taskbar.
- English, German, French, Spanish and Russian.
- One portable exe. No admin rights, no network access of its own.

## Install

1. Install [NekoDrop](https://github.com/zheznanohana/nekodrop/releases/latest) 3.8.2 or later. Leave **AI assistant (MCP)** ticked in its setup.
2. In NekoDrop, open the lightning bolt (**AI assistant**) and set **Allow changes** to **Always**.
3. Download `nekodrop-bar-x64.zip` (or `nekodrop-bar-arm64.zip`) from the [latest release](https://github.com/rix1337/winrust-nekodrop/releases/latest), extract it to a folder you keep, and run `nekodrop-bar.exe`.

The exe is not signed, so SmartScreen may warn about it.

### Why the "AI assistant" switch?

It is the only door NekoDrop has for other programs. NekoDrop Bar uses it without any AI: it starts NekoDrop's own `nekodrop-mcp.exe` and asks it for the device list. Know what the switch does, though: while **Allow changes** is on, *any* program you run can use that door to read device names, the clipboard text and the transfer history, and to send files. Turn it off again and the panel stops showing devices.

## Limits

NekoDrop takes up to 16 files at once, from a local drive. Zip a folder before sending it.

## Commands

| Command | What it does |
|---|---|
| `nekodrop-bar.exe` | Starts it, or shows the panel when it runs |
| `nekodrop-bar.exe --show` | Starts it with the panel open |
| `nekodrop-bar.exe --send <files>` | Shows the panel with these files, ready for a click on a device |
| `nekodrop-bar.exe --check <file>` | Writes what it finds to a file, without device names. Useful in bug reports |
| `nekodrop-bar.exe --quit` | Closes it |
| `nekodrop-bar.exe --uninstall` | Closes it, brings back NekoDrop's icon, and removes the autostart entry and the search commands |

The settings file is `%APPDATA%\NekoDrop Bar\nekodrop-bar.ini`. Set `NekoDropFolder` there if NekoDrop is not where its setup puts it.

## Remove

Run `nekodrop-bar.exe --uninstall`, then delete its folder and `%APPDATA%\NekoDrop Bar`. Turn off **Allow changes** in NekoDrop if nothing else needs it.

## Build

`cargo build --release` on Windows with Rust 1.95 or later. `cargo test` also runs on other systems. `cargo run --example icons` redraws the icon.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. NekoDrop Bar is a separate program, not affiliated with NekoDrop or Apple, and contains none of their code or pictures. AirDrop is a trademark of Apple Inc.
