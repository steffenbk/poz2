"""Check an offline --exercise-army log against a standalone POZ2 faction."""
import argparse
import json
from pathlib import Path
import os
import re
import subprocess
import tempfile
import tomllib


def read_pack(pack, faction):
    manifest = tomllib.loads((pack / "poz2-mod.toml").read_text("utf-8"))
    for name in manifest["overrides"]:
        path = (pack / name).resolve(strict=True)
        if not path.is_relative_to(pack.resolve()):
            raise ValueError("override outside pack")
        parse = json.loads if path.suffix == ".json" else tomllib.loads
        data = parse(path.read_text("utf-8"))
        if faction in data.get("factions", {}):
            return data["factions"][faction]
    raise ValueError("missing faction in declared overrides")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pack", type=Path)
    parser.add_argument("faction")
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("log", type=Path, nargs="?")
    source.add_argument("--client", type=Path, help="run an isolated exercise, then check its log")
    args = parser.parse_args()
    army = read_pack(args.pack, args.faction)
    units = {army["starting_engineer"]} | {row["squad"] for row in army["roster"]}
    buildings = {"Hq"} | {
        "".join(word.capitalize() for word in row["building"].split("_"))
        for row in army["roster"]
    }
    if args.client:
        run = Path(tempfile.mkdtemp(prefix="poz2-exercise-"))
        profile = run / "profile"
        profile.mkdir()
        manifest = tomllib.loads((args.pack / "poz2-mod.toml").read_text("utf-8"))
        (profile / "mods_enabled.json").write_text(
            json.dumps({"version": 1, "enabled": [manifest["id"]]}), encoding="utf-8"
        )
        env = dict(os.environ, POZ2_DATA_DIR=str(profile), POZ2_MODS_DIR=str(args.pack.resolve().parent),
                   POZ2_CAPTURE_DIR=str(run / "frames"), POZ2_LAST_LOBBY_PATH="")
        args.log = run / "exercise.log"
        print("Local results", run, flush=True)
        with args.log.open("wb") as out:
            subprocess.run([args.client.resolve(strict=True), "--no-update", "--exercise-army",
                            "--preview-army", args.faction, "--team1-faction", "soviet",
                            "--width", "1280", "--height", "780"], cwd=run,
                           env=env, stdout=out, stderr=subprocess.STDOUT, check=True)
    text = args.log.read_text("utf-8", errors="replace")
    deployed = set(re.findall(r"QA t=\d+ deployed (\S+) id=", text))
    built = set(re.findall(r"QA t=\d+ completed (\w+)", text))
    fired = set(re.findall(r"QA t=\d+ firing (\S+)", text))
    results = re.findall(r"QA result tick=(\d+) winner=(\S+) .*? hits=(\d+) late=(\d+) frames=(\d+)", text)
    print(f"{len(units & deployed)}/{len(units)} types, {len(buildings & built)}/{len(buildings)} buildings")
    print("Missing units", sorted(units - deployed))
    print("Unexpected units", sorted(deployed - units))
    print("Missing buildings", sorted(buildings - built))
    print("No recorded shots (advisory)", sorted(units - fired))
    if len(results) != 1:
        raise SystemExit("Expected one completed exercise")
    tick, winner, hits, late, frames = results[0]
    print(f"tick={tick} winner={winner} hits={hits} late={late} frames={frames}")
    if deployed != units or not buildings <= built or not int(late) or not int(hits) or not int(frames):
        raise SystemExit("Exercise failed coverage or roster isolation")


if __name__ == "__main__":
    main()
