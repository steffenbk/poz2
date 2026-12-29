# POZ2 offline custom armies · maintainer handoff

This integration targets platoon-of-zeroes/poz2 at `67304b138f138e567b9b706b6ff948df9dca7474` (0.96.1). The patch changes Cargo.lock and the simulation and renderer crates. It has no Italian faction IDs, game files, executable, updater settings, CI changes or networking changes. The separate sample supplies the models, roster and speech.

## Bring in the engine changes

Use a clean branch in your POZ2 checkout. Pick **one** of these options.

**Cherry-pick from the fork**

```sh
git fetch https://github.com/steffenbk/poz2.git refs/heads/poz2-custom-army-hooks
git cherry-pick FETCH_HEAD
```

**Apply the offline patch** from the developer ZIP extracted beside your checkout.

```sh
git apply --check ../POZ2-handoff/custom-army.patch
git apply --index ../POZ2-handoff/custom-army.patch
```

Review the staged changes and commit locally. Skip both options if already on the Regio Esercito release branch. If upstream has moved, check the diff against the pinned base before resolving conflicts. Keep your existing launchers and build settings.

## Run the sample outside the source tree

Extract the developer ZIP into `POZ2-handoff` beside your checkout. Keep its contents outside Git. Use your own game installation. The following commands run from the POZ2 repository root in PowerShell, using Cargo's default target directory.

```powershell
$kit = (Resolve-Path ../POZ2-handoff).Path
$env:POZ2_MODS_DIR = "$kit/mods"
$env:POZ2_DATA_DIR = "$kit/profile"
$env:POZ2_TEST_ARMY_DIR = "$kit/mods/regio-esercito"
if (!(Test-Path "$env:POZ2_TEST_ARMY_DIR/media/regio_esercito.json")) { throw 'Missing sample' }
cargo test --locked -p poz2-sim --lib custom_army
cargo test --locked -p poz2-render --bin poz2-client custom_army
cargo build --locked --release -p poz2-render --bin poz2-client
& ./target/release/poz2-client.exe --no-update
```

The supplied profile enables just the sample. In an offline skirmish choose the human slot and the mod button under the five stock armies. For normal play, leave capture mode unset. On Linux use the same environment variables, the extensionless executable and your normal POZ2 build prerequisites.

## Verify a whole match

Close the interactive client. Run this in the same shell. Python 3.11+ is needed only for the log check. Both paths must be writable. Captures and logs stay on your machine.

```powershell
python "$kit/check_custom_army.py" $env:POZ2_TEST_ARMY_DIR regio_esercito --client ./target/release/poz2-client.exe
```

The runner creates an isolated temporary profile and prints the results folder.
To check an existing exercise log instead, replace the final two arguments with the path to that log.

The sample should field all 17 listed squad types and complete five building types. The script compares IDs with the pack, rejects foreign units, and checks for hits, late combat and captured frames. Damage and victory vary. A unit with no recorded shot is advisory. Inspect the frames for bent knees, rolled sleeves, chest straps, deployed weapons and tank pivots. The exercise is accelerated and uses extra resources. Use ordinary matches to assess balance.

## Where to review

| Area | Files and contract |
| --- | --- |
| Selection | `poz2-render/src/lobby.rs` and `main.rs` select a supported custom roster for an offline local player before starting the world. |
| Simulation | `poz2-sim/src/custom_factions.rs`, `mod_overrides.rs` and `lib.rs` resolve the starter, queue and per-seat restrictions. Both retail and legacy commander dispatches are gated before payment. Other players keep their original abilities. |
| Recovery | `construction/construction_orders.rs` resolves emergency builders and their price from the selected starter. |
| Presentation | `mod_media.rs`, `mod_rig.rs`, `units.rs`, `anim.rs` and `audio.rs` handle optional, local presentation. Uniform skins use installed face and hand geometry. Missing sockets fall back to stock bodies. |
| QA | `mod_preview.rs` and `mod_exercise.rs` implement opt-in camera and roster runs. The regression cases are in `poz2-sim/src/mod_overrides/tests.rs`. |

The sample is a German-base offline roster. Base technology, carried weapons and some effects remain inherited. Custom AI armies, network synchronization and replay serialization of the selected army are outside this change. Use the original POZ2 project license for engine code. Italian artwork belongs to the Regio Esercito project. Fictional Italian voices were generated with OpenAI Sound and edited for this mod. Keep example media separate from the engine repository.
