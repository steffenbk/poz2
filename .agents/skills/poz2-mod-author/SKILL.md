---
name: poz2-mod-author
description: Create, edit, validate and package native Platoon of Zeroes 2 (POZ2) mods. Use for unit balance, weapons, abilities, new squads, factions, map pack metadata, scenario rules and combinations of these.
---

# Author a POZ2 mod

Inspect the user's pack and intended client first. Preserve existing IDs, version conventions, hand edits and author credit. In a POZ2 checkout use `docs/modding.md`, `crates/poz2-vfs/src/mod_manifest.rs`, `crates/poz2-sim/src/mod_overrides.rs` and `scenario_script.rs` to check the installed schema. Prefer the executable paired with the client's version. The Windows modding preview includes `poz2-check.exe` for every mod-check command below. See `docs/modding-with-ai.md` for a complete walk-through. A checkout can build the full CLI with `cargo build --locked --release -p poz2-cli`.

For new work run `python <skill>/scripts/pack.py new TYPE ID PARENT --name NAME --author AUTHOR --checker POZ2_EXE` with Python 3.11+. The helper creates a fresh folder and a working starting example. Replace the example changes with the requested design. For an existing pack edit its own files instead. Omit author if unknown.

| TYPE | What to customize |
| --- | --- |
| balance | Change existing squads with relative prices, speed, population or sight |
| weapon | Edit the squad's main weapon under `[squads.ID.weapon]` |
| ability | Adjust an existing commander ability. Passive abilities only support command point requirements |
| tuning | Combine balance edits and derived units |
| squad | Create a new blueprint with a unique ID, base reference and original display text |
| faction | Build a separate starter, training roster and faction. Attach art and speech with `$poz2-mod-media` |
| scenario | Add offline events under `scenarios/*.toml`. Scope by map and player count. At eight ticks per second, check coordinates, triggers, rewards and victory conditions in a match |
| map_pack | Create metadata for a collection. The template contains no terrain. Inspect the client's community map tools and test the user's own maps separately |

Combine related tables in the same override. Use `kind = "faction"` when adding armies and `"tuning"` when adding squads. Keep scenario files out of the override array. Only the first matching scenario runs. A dependent mod can declare `dependencies` by ID and minimum version. Check dependencies together from a shared parent.

Stock 0.96.1 registers new squads and armies. To make them accessible on stock, adapt existing production slots or arrange scenario spawns. The custom picker preview accepts a German base, a new engineer and only new squad IDs in the roster. Up to four entries per building follow Q/W/E/R order across `hq`, `barracks`, `support_depot`, `motor_pool` and `tank_depot`. Verify that the starter can actually build and that prices and population allow progression. Commander metadata alone does not implement a new ability or UI. When a request needs engine code, identify the missing hook and separate it from the data pack.

Run `POZ2_EXE mod-check PACK_OR_PARENT`. Resolve errors, ineffective percentages and missing dependencies. Confirm the checker used the installed game's stats where available. Test the affected features in an isolated profile by setting `POZ2_DATA_DIR` and `POZ2_MODS_DIR` in the child process. Keep the user's existing profile and Steam files intact.

Use `$poz2-mod-media` to attach an original skinned infantry or crew rig, a rigid building, portraits, vehicle models or voices. The faction ID selects the media manifest. The squad blueprint ID selects the body and weapon. Match roster locations `hq`, `barracks`, `support_depot`, `motor_pool`, `tank_depot` to media keys `Hq`, `Barracks`, `SupportDepot`, `MotorPool`, `TankDepot` in that order. Validate the manifest, exercise `--preview-army` with the patched client and verify normal play separately.

For a standalone TOML pack, run `python <skill>/scripts/pack.py zip PACK NEW_ZIP --checker POZ2_EXE`. This checks a copy and includes declared overrides, scenarios and referenced presentation files. Review the contents and rights. It deliberately omits map archives, licenses and other loose files, so assemble and verify these separately when needed. Keep game data local and ship original work with appropriate licenses and credits. Report what was tested, what still needs playtesting and the output paths.

For a full local roster exercise, run `poz2-client --no-update --preview-army FACTION --exercise-army --team1-faction soviet` with an empty external `POZ2_CAPTURE_DIR`. Use one opponent. Both armies receive extra resources and a 400 population cap, with time accelerated to 6x. Review the QA log for actual production, completed buildings, combat, hits and the winner. Compare the deployed IDs against the entire roster. Check that all expected mesh types render and inspect every captured unit and structure. Distinguish an accelerated coverage run from normal economy and balance testing. Keep captures private.
