# Regio Esercito for POZ2

[Windows x64 download](https://github.com/steffenbk/poz2/releases/download/regio-esercito-0.3.2/Regio-Esercito-0.3.2-Windows-x64.zip) · [All downloads and checksums](https://github.com/steffenbk/poz2/releases/tag/regio-esercito-0.3.2) · [Create a mod with AI](modding-with-ai.md) · [File reference](modding.md)

This community preview by steffenbk adds an Italian army to offline skirmish. It runs as a separate POZ2 client using the game files from your own installed copy of **Company of Heroes 2**. The Windows ZIP includes the client, a pre-enabled mod, a mod checker, two authoring skills and these guides. You can play without Rust, Python or an AI account.

## First match

1. Download the **Windows x64 ZIP** from the link above. The GitHub source archives contain the engine code and require a build. If checking your download, compare the result of `Get-FileHash .\Regio-Esercito-0.3.2-Windows-x64.zip -Algorithm SHA256` in PowerShell with the matching row in `SHA256SUMS.txt`. This is an unsigned community build.
2. Choose **Extract All** into a new writable folder outside Steam. Keep the folder structure intact. Open **Play Regio Esercito.cmd**. This launcher points the game at the adjacent `profile` and `mods` folders and disables updates.
3. In the lobby, open **Mods**. Confirm **Regio Esercito - Faction** is on. In an offline skirmish, open **your own army picker**, then click the mod button beneath the five regular armies until Regio Esercito is selected. Give the CPU a standard opposing army such as Soviets. Choose a two-player map and start.
4. Select the Genieri, issue a move order, then place your first production building. Check that you hear Italian speech and see the custom uniform and Italian production cards. Select buildings and train units in Q/W/E/R order. Use the usual German tech progression to unlock vehicles and heavy guns.

**Want a quick look?** Run **Preview army.cmd** for an automated camera tour lasting about 95 seconds after loading. **Full roster test.cmd** runs an accelerated combat exercise with extra resources and 400 population on each side. It logs production and combat under `captures`. Both tools save screenshots locally and close automatically. Keep captures private. The exercise tests coverage and cannot establish normal match balance.

## Pick one installation

| Download | When to use it |
| --- | --- |
| `Regio-Esercito-0.3.2-Windows-x64.zip` | Start here on Windows. Contains the full 17-entry army, all five buildings and presentation files. |
| `regio-esercito-0.3.2.zip` | Already running the matching fork? Extract the pack under its mods directory. You should see `mods/regio-esercito/poz2-mod.toml` directly. |
| `regio-esercito-compat-0.3.2.zip` | Stock POZ2 0.96.1. Choose Wehrmacht for a 15-entry balance conversion with stock visuals. Disable the separate faction pack. |
| `POZ2-Modding-Skills.zip` | Install the authoring helpers in a different workspace. Bring a compatible checker. |
| `custom-army.patch` | For engine developers working from the specific upstream base below. Already included in this fork. |

Only the local human slot can select a custom faction. CPU slots use stock armies. Custom selection does not persist in replays. Restart after changing the roster or its assets. Intact structures, uniforms, rigid models, icons and mapped voice cues are replaceable. The installed game still supplies motion, faces and hands for uniform rigs, some sounds, wrecks, ruins and special effects. There is no multiplayer support for this custom army.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| Cannot find the game | In Steam use **Browse local files** for Company of Heroes 2. In PowerShell inside the extracted client folder run the commands below and paste the folder path without quotes. |
| Only regular armies | Start via the launcher. Check **Mods → Rescan folders**, the enabled pack, your own slot and the manifest location. Selecting a stock army clears the mod choice. |
| Uniform or voice falls back | Check the client version, the exact squad ID and filename case in `media/regio_esercito.json`. A missing animation socket falls back to the original body. Some events have no custom voice. See the [media checks](modding-with-ai.md#add-art-and-voices). |
| App closes at launch | Open PowerShell in the extracted folder and run `& '.\Play Regio Esercito.cmd' *> launch.log`. Check the first error. Remove personal paths and keep game data out of reports. |
| Settings or other mods look different | The launcher uses a local profile. Check `profile/mods_enabled.json` and `mods` in this folder. Starting the EXE directly can use your global POZ2 profile. |
| Upgrade or remove | Extract each version into a fresh folder. Copy only your own work after testing. To remove, close POZ2, back up your work and delete the extracted folder. |

```powershell
$env:COH2_DIR = Read-Host 'Paste the game installation directory'
& '.\Play Regio Esercito.cmd'
```

## Build the same source

The engine is distributed under the [repository license](../LICENSE). [Tagged source](https://github.com/steffenbk/poz2/tree/regio-esercito-0.3.2) and [upstream base](https://github.com/platoon-of-zeroes/poz2/commit/67304b138f138e567b9b706b6ff948df9dca7474) are available on GitHub. Follow the repository's [build prerequisites](../README.md), then run these commands from the tagged checkout. On Windows use a stable Rust MSVC toolchain and Visual Studio C++ build tools.

```powershell
git clone --branch regio-esercito-0.3.2 --single-branch https://github.com/steffenbk/poz2.git
Set-Location poz2
$env:POZ2_GITHUB_REPO = 'steffenbk/poz2'
cargo build --locked --release -p poz2-render --bin poz2-client
cargo build --locked --release -p poz2-cli --example poz2-check
```

Use `target/release/poz2-client.exe` and `target/release/examples/poz2-check.exe` in the extracted folder, or install the full faction ZIP in your own mods folder. The developer CLI is available via `cargo build --locked --release -p poz2-cli`. The patch is an alternative for a clean checkout at the upstream base. Check it with `git apply --check custom-army.patch` before applying. The engine repository contains no game assets. Keep your own content and all necessary permissions and credits separate from the engine license.
