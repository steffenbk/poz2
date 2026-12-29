---
name: poz2-mod-media
description: Set up and verify POZ2 custom faction artwork, skinned infantry rigs, buildings, vehicle and crew weapon models, portraits, emblems and unit voice responses for the offline presentation extension.
---

# Set up POZ2 presentation files

Use this for a native faction with the custom media extension in `crates/poz2-render/src/mod_media.rs`. Stock POZ2 0.96.1 does not load these presentation files. If the user needs a new native army first, use the faction starter in `$poz2-mod-author` or their own compatible pack.

Read the pack's TOML manifest and its overrides. Use the faction table ID as FACTION, distinct from the pack ID. Map squad keys to the actual roster and starter blueprint IDs. Check rights at the source. Use the artist's original export, excluding game skeletons, extracted voices, effect data and other inherited content. Keep licenses and attribution with the project.

Run `python <skill>/scripts/media.py PACK FACTION` using Python 3.11+. With no options it checks existing bindings and headers. Add one or more options to copy supplied sources and merge bindings in `media/FACTION.json`. Choose unique simple filenames. The helper refuses conflicts. Preserve hand edits when replacing an existing binding.

| Option | Meaning |
| --- | --- |
| `--icon crest=army.png` | HUD watermark |
| `--icon SQUAD.icon=card.png` | Training card and roster |
| `--icon SQUAD.portrait=portrait.png` | Selected unit |
| `--icon Hq.portrait=base.png` | Also accepts Barracks, SupportDepot, MotorPool or TankDepot |
| `--icon SQUAD.portrait.winter=snow.png` | Optional seasonal replacement, requires the base binding |
| `--infantry SQUAD=uniform.glb` | Animated soldier or crew uniform |
| `--building Hq=camp.glb` | Rigid building placed on terrain |
| `--building-name Hq=Camp` | Display name on the selection card |
| `--model SQUAD=vehicle.glb` | Vehicle or deployed crew weapon for that squad |
| `--voice SQUAD.select=ready.ogg` | Repeat the same cue with different files for variation |
| `--voice army.built=finished.ogg` | Army event response |

Squad cues are `select`, `ack`, `move`, `attack`, `attack_move`, `capture`, `retreat`, `stop` and `build`. Army cues are `captured`, `built`, `repair`, `repaired`, `kill`, `damaged`, `hit` and `pinned`. Keep `ack` neutral for missing orders. Use spoken voice files, with one to twelve short takes per cue. Ogg Vorbis, mono or stereo, 8–48 kHz, at most twelve seconds and 2 MiB per clip.

Use RGB or RGBA PNGs up to 512 pixels per dimension and 2 MiB. Use indexed GLB 2 triangles in metres, Y up and +Z forward. For vehicles, guns and buildings include positions, normals and UV0. Embed one PNG atlas up to 2048 pixels per side. Use flat unskinned nodes with transforms. The `turret` or `mantlet` node origin supplies the pivot. Name recoil pieces `barrel` or `gun_*`. The engine batches hull, turret and barrel separately. Keep a model within 128 nodes, 150,000 vertices, 600,000 indices and 12 MiB. The loader supports up to 16 models, 180 image bindings, 64 voice groups and 192 MiB of media per pack.

Use the five building keys `Hq`, `Barracks`, `SupportDepot`, `MotorPool` and `TankDepot`. Place the base at Y=0 and centre the footprint. Export only the intact structure. Omit damage stages, detached rubble and duplicate team markers. Keep moving-part names off static meshes. Wrecks, building ruins and special animation scenes use the base renderer.

For `infantry` supply a GLB 2 with one embedded buffer, one skin attached to one mesh and a single indexed triangle primitive. Use POSITION, NORMAL, JOINTS_0, WEIGHTS_0 and inverse bind matrices. Supply linear COLOR_0, a base colour texture or both. For textured rigs embed one sRGB PNG up to 2048 pixels per side, set material.pbrMetallicRoughness.baseColorTexture to its texture and export TEXCOORD_0. Use white vertex colours on fully painted regions. The shader multiplies vertex colours, material base colour and the texture. Pad atlas islands to avoid bleeding at distant mip levels. Apply mesh transforms and use a neutral pose with translation-only joint frames, relaxed arms, Y up and +Z forward. Use 2–96 unique named joints matching installed animation sockets, up to 128 nodes, 60,000 vertices, 240,000 indices and 8 MiB per rig. Four joint slots per vertex must be in range and weights must sum to one. Use original geometry and weights. No extracted skeletons, textures or clips. Inspect `mod_rig.rs` for the runtime binding. For example use `metarig_pelvis`, `metarig_spine2`, `metarig_ribcage`, `metarig_head` and paired `metarig_larmupper1`, `metarig_larmlower1`, `metarig_larmpalm`, `metarig_lleg1`, `metarig_lleg2`, `metarig_llegankle` with right-side equivalents. Missing sockets fall back to the default body. Bind up to 32 squad IDs. A weapon crew may use both `infantry` and `models` on the same ID.

When a creator supplies fitted character models, inspect the original layers before replacing artwork. Import the creator's own meshes and colours directly. Exclude inherited geometry, donor weights and extracted texture regions. For uniform-only meshes, name the glTF skin `POZ2_uniform` to retain the player's locally installed face and hands. Any other skin name replaces the whole body. Verify the head, wrists, weapon grip, belt and boots while the unit moves.

For a repeatable offline smoke test enable the mod in an isolated profile and run `poz2-client --no-update --preview-army FACTION --team1-faction soviet`. Set `POZ2_CAPTURE_DIR` to a fresh directory outside the repo only for automation. The 95-second tour moves and selects a squad, orbits the HQ and soldiers, captures PNGs and exits. Review the frames, verify matched sockets and check audible responses. Remove the variable for manual play. Keep captures and recordings local.

Run the normal POZ2 mod checker for the tables. To check the media itself, set `POZ2_TEST_ARMY_DIR` to the absolute unpacked pack directory for the test process in the patched checkout. Run `cargo test --locked -p poz2-render --bin poz2-client custom_army`. Confirm the variable and manifest exist because optional tests skip fixtures when missing. Inspect the two seasons, speaker cues, turret alignment, firing and fallback in an offline skirmish when possible. Report headless tests separately from observed play. Verify the ZIP contains every referenced file with the correct case.

For a full local roster exercise, add `--exercise-army` to the preview command with an empty external `POZ2_CAPTURE_DIR`. Use one opponent. Both armies receive extra resources and a 400 population cap, with time accelerated to 6x. Review the QA log for actual production, completed buildings, combat, hits and the winner. Compare the deployed IDs against the entire roster. Check that all expected mesh types render and inspect every captured unit and structure. Distinguish an accelerated coverage run from normal economy and balance testing. Keep captures private.
