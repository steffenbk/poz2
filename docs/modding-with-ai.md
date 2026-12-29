# Make a POZ2 mod with or without AI

[Play Regio Esercito](regio-esercito.md) · [Mod format](modding.md) · [Author skill](../.agents/skills/poz2-mod-author/SKILL.md) · [Media skill](../.agents/skills/poz2-mod-media/SKILL.md)

The skills teach a coding assistant how to edit local POZ2 files. They add no AI service to the game. You can run the same Python commands yourself. Start with **one** mod and a clean profile. These examples target the [Windows preview](https://github.com/steffenbk/poz2/releases/tag/regio-esercito-0.3.3).

## Set up a workspace

1. Extract the Windows ZIP and install Python 3.11 or newer for authoring. Open PowerShell **in the folder containing poz2-client.exe**. Check `python --version`. The scripts use the standard library.
2. For Codex, open that same folder as a project and start a new session. The ZIP includes both skills under `.agents/skills/`. Select them by name or type `$poz2-mod-author` and `$poz2-mod-media` in **chat**. If they are missing, check for an extra folder level and reopen the project. In a separate workspace extract the [skills ZIP](https://github.com/steffenbk/poz2/releases/download/regio-esercito-0.3.3/POZ2-Modding-Skills.zip) at the workspace root. Keep any existing edits and point the assistant to your checker.
3. For another assistant, give it the two linked SKILL.md files and the relevant parts of the mod reference. If it cannot run commands, ask for complete TOML files and run the checker yourself. Share your mod text and errors only. Keep installed game files and private recordings local.

### Prompts to paste into chat

> $poz2-mod-author Create a faction called Field Corps in mods/field-corps. Use the German base, new engineers at HQ and a new rifle squad at the barracks. Give the rifles 5% more speed. Use my chosen public credit. Run ./poz2-check.exe mod-check on the folder and show the two files, expected training order and any warnings. Keep my other packs and profile unchanged.

> $poz2-mod-media Inspect mods/field-corps and my original artwork in art/. Assign the engineer GLB, one portrait, two select takes and an HQ. Check named joints, UV0, the embedded PNG and all media limits. Keep missing items on default art. Report which checks need a live client.

> $poz2-mod-author Make a two-player scenario that shows a message after one second. Explain its scope and tell me how to restrict it to my map. Test it with the local checker. Wait for my review before distributing anything.

The next steps create the same example by hand. If an assistant already created `field-corps`, skip the `new` command and inspect its files. The helper refuses to overwrite a folder.

## Create and test a faction

Run each block in the same PowerShell session. In a source checkout build the checker as described in the [build guide](regio-esercito.md#build-the-same-source) and change `$check` to its full path.

```powershell
$check = (Resolve-Path .\poz2-check.exe).Path
$pack = '.\.agents\skills\poz2-mod-author\scripts\pack.py'
$media = '.\.agents\skills\poz2-mod-media\scripts\media.py'
$env:POZ2_DATA_DIR = "$PWD\profile"
$env:POZ2_MODS_DIR = "$PWD\mods"
python $pack new faction field-corps .\mods --name 'Field Corps' --author 'Your public name' --checker $check
Get-Content .\mods\field-corps\army.toml
```

The generated `poz2-mod.toml` registers pack ID `field-corps` and loads `army.toml`. The **faction key** uses underscores. Here is the complete playable override.

```toml
[squads.field_corps_crew_mp]
base = "pioneer_squad_mp"
display_name = "Field Corps Engineers"
build_time_secs = "-5%"

[squads.field_corps_line_mp]
base = "grenadier_squad_mp"
display_name = "Field Corps Rifles"
speed = "+5%"

[factions.field_corps]
display_name = "Field Corps"
side = "axis"
base_faction = "german"
starting_engineer = "field_corps_crew_mp"
roster = [
  { squad = "field_corps_crew_mp", building = "hq" },
  { squad = "field_corps_line_mp", building = "barracks" },
]
```

Change the speed, save the file as UTF-8 and run the checker again.

```powershell
& $check mod-check .\mods\field-corps
```

Look for `ok` and the final line saying which stats were used. A built-in-only result means game discovery failed. Fix the game path and recheck before release. Launch **Play Regio Esercito.cmd**, enable Field Corps in **Mods**, disable Regio Esercito and select Field Corps from your army picker. Verify that the starting engineers can place a barracks and train the new rifles. Each building takes up to four new squad IDs in roster order. A new squad outside a roster needs a way to spawn.

## Add art and voices

This local exercise uses bundled files so you can test the pipeline immediately. Use your own cleared assets and credits for anything you publish. Keep the training copy private. Replace each path with your own source file when ready.

```powershell
$art = '.\mods\regio-esercito\media'
python $media .\mods\field-corps field_corps --infantry "field_corps_crew_mp=$art\genieri_uniform.glb" --icon "field_corps_crew_mp.icon=$art\ital_genieri_icon.png" --building "Hq=$art\Comando.glb" --building-name 'Hq=Field HQ' --voice "field_corps_crew_mp.select=$art\sel_1.ogg" --voice "field_corps_crew_mp.select=$art\sel_2.ogg"
python $media .\mods\field-corps field_corps
```

The helper copies the referenced files and writes `media/field_corps.json`. Running it without bindings checks the references. Use unique filenames. To replace a binding, back up the pack and edit the JSON explicitly. For vehicles use `--model SQUAD=FILE.glb`. For winter portraits use `--icon SQUAD.portrait.winter=FILE.png`. A deployed weapon and its crew can share a squad ID.

| Content | Export requirements |
| --- | --- |
| Portraits and icons | RGB or RGBA PNG up to 512 × 512, 2 MiB each. |
| Voices | Ogg Vorbis, 8–48 kHz, mono or stereo, up to 12 seconds and 2 MiB per take. Use 1–12 takes per cue. |
| Rigid structures, vehicles and guns | Indexed GLB 2, metres, Y up, +Z forward, flat nodes, normals, UV0 and one embedded PNG up to 2048 × 2048. Maximum 12 MiB each. |
| Infantry and crews | One skinned mesh and primitive, 2–96 named joints, inverse binds, normalized weights, 8 MiB. Use vertex colours, an embedded base colour PNG with UV0 or both. Name the skin `POZ2_uniform` to keep local faces and hands. |

If the texture is too dark, check whether the GLB applies a dark vertex tint over painted pixels. Use white for neutral tint. Pad UV islands to prevent neighbouring colours bleeding when zoomed out. If the body stays stock, inspect the joint names and weights against the [rig requirements](../.agents/skills/poz2-mod-media/SKILL.md). Restart and test movement, firing, building placement, selection and speech. The table checker cannot prove that the client renders or plays media.

## More starting points

Replace the type and ID in the `new` command. Each row is a runnable template. The [format guide](modding.md) covers supported fields, dependencies, scenarios and load order.

| Type | Example ID | What you get |
| --- | --- | --- |
| `balance` | quick-training | Grenadier training time reduced 5% |
| `weapon` | fast-reload | Grenadier weapon reload reduced 5% |
| `ability` | artillery-delay | Sector Artillery recharge increased 5% |
| `tuning` | scout-kit | New engineers and a sight adjustment |
| `squad` | field-team | Derived pioneer squad requiring a production or spawn entry |
| `faction` | field-corps | The selectable army above |
| `scenario` | first-orders | A two-player banner on tick 8, one second into play |
| `map_pack` | valley-maps | Collection metadata only. Supply and test original terrain separately. |

## Package and verify

```powershell
python $pack zip .\mods\field-corps .\field-corps-test.zip --checker $check
Expand-Archive .\field-corps-test.zip .\review
& $check mod-check .\review\field-corps
```

Use a fresh output name each time. The script checks a staging copy and includes declared tables, scenarios and referenced media. Review licenses, credits and any separate map archives manually. Keep the engine EXE, profiles, captures and game data out of mod ZIPs. Re-test the extracted copy in isolation. Publish only after you have rights for every included asset.

For source-level checks set `$env:POZ2_TEST_ARMY_DIR` to the absolute folder containing the manifest, confirm `media` exists, then run `cargo test --locked -p poz2-render --bin poz2-client custom_army` from this fork. Without a fixture the optional media test skips. For a controlled combat exercise see the [preview commands](modding.md#offline-artwork-and-speech).
