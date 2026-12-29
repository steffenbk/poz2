"""Create POZ2 native packs, run POZ2's checker and archive only declared content."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile
import tomllib
import zipfile

TYPES = {"balance": "balance", "weapon": "balance", "ability": "balance", "tuning": "tuning",
         "squad": "tuning", "faction": "faction", "scenario": "map_pack", "map_pack": "map_pack"}


def create(args):
    if not re.fullmatch("[a-z][a-z0-9_-]{1,47}", args.id):
        raise ValueError("use a short lowercase pack ID")
    stem = args.id.replace("-", "_")
    title = args.name or stem.replace("_", " ").title()
    q = lambda s: json.dumps(s, ensure_ascii=False)
    new = f"{stem}_crew_mp"
    squad = f'[squads.{new}]\nbase = "pioneer_squad_mp"\ndisplay_name = {q(title + " Engineers")}\nbuild_time_secs = "-5%"\n'
    lines = {
        "balance": '[squads.german_grenadier]\nbuild_time_secs = "-5%"\n',
        "weapon": '[squads.german_grenadier.weapon]\nreload_secs = "-5%"\n',
        "ability": '[commander_abilities.SectorArtillery]\nrecharge_secs = "+5%"\n',
        "tuning": squad + '\n[squads.german_grenadier]\nsight = "+5%"\n',
        "squad": squad,
        "faction": squad + f'''
[squads.{stem}_line_mp]
base = "grenadier_squad_mp"
display_name = {q(title + " Rifles")}
speed = "+5%"

[factions.{stem}]
display_name = {q(title)}
side = "axis"
base_faction = "german"
starting_engineer = "{new}"
roster = [
  {{ squad = "{new}", building = "hq" }},
  {{ squad = "{stem}_line_mp", building = "barracks" }},
]
''',
    }.get(args.type)
    files = {"poz2-mod.toml": f'''format = 1
id = "{args.id}"
name = {q(title)}
version = "0.1.0"
kind = "{TYPES[args.type]}"
overrides = {q(["army.toml"] if lines else [])}
'''}
    if args.author:
        files["poz2-mod.toml"] += f"author = {q(args.author)}\n"
    if lines:
        files["army.toml"] = lines
    if args.type == "scenario":
        files["scenarios/start.toml"] = f'''format = 1
id = "{args.id}"
name = {q(title)}
players = 2
[[rules]]
id = "opening"
when = {{ on_tick = {{ tick = 8 }} }}
then = [{{ show_banner = {{ text = {q(title)} }} }}]
'''
    pack = args.directory / args.id
    pack.mkdir(exist_ok=False, parents=True)
    for filename, source in files.items():
        tomllib.loads(source)
        path = pack / filename
        path.parent.mkdir(exist_ok=True)
        path.write_bytes(source.encode())
    print(pack)
    if args.checker:
        check(args.checker, pack)


def check(checker, folder):
    subprocess.run([checker, "mod-check", folder], check=True)


def archive(args):
    pack = args.directory.resolve(strict=True)
    manifest = tomllib.loads((pack / "poz2-mod.toml").read_text("utf-8"))
    identity = manifest["id"]
    if not re.fullmatch("[a-z0-9_-]+", identity):
        raise ValueError("bad pack ID")
    names = {"poz2-mod.toml", *manifest.get("overrides", [])}
    names.update(p.relative_to(pack).as_posix() for p in (pack / "scenarios").glob("*")
                 if p.suffix in {".json", ".toml"})
    for path in (pack / "media").glob("*.json"):
        spec = json.loads(path.read_text("utf-8"))
        names.add("media/" + path.name)
        refs = [f for k in ("icons", "models", "buildings", "infantry") for f in spec.get(k, {}).values()]
        refs.extend(f for cues in spec.get("voices", {}).values() for pool in cues.values() for f in pool)
        for f in refs:
            if not re.fullmatch(r"[a-zA-Z0-9_-][a-zA-Z0-9_.-]*\.(png|ogg|glb)", f):
                raise ValueError(f"unsafe media filename {f}")
            names.add("media/" + f)
    with tempfile.TemporaryDirectory() as t:
        built = Path(t) / identity
        for name in sorted(names):
            f = pack / name
            if not re.fullmatch(r"[a-zA-Z0-9_./-]+", name) or name.startswith("/") or ".." in name.split("/") or f.suffix not in {".json", ".toml", ".ogg", ".glb", ".png"}:
                raise ValueError(f"bad member {name}")
            if f.resolve(strict=True) != f or f.stat().st_size > 12 << 20:
                raise ValueError(f"unsafe member {name}")
            (built / name).parent.mkdir(parents=True, exist_ok=True)
            (built / name).write_bytes(f.read_bytes())
        check(args.checker, built)
        with zipfile.ZipFile(args.output, "x") as z:
            for name in sorted(names):
                z.writestr(zipfile.ZipInfo(identity + "/" + name), (built / name).read_bytes(),
                           compress_type=zipfile.ZIP_DEFLATED)
    print(args.output, hashlib.sha256(args.output.read_bytes()).hexdigest())


def main():
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(required=True)
    new = sub.add_parser("new")
    new.add_argument("type", choices=TYPES)
    new.add_argument("id")
    new.add_argument("directory", type=Path)
    new.add_argument("--name")
    new.add_argument("--author")
    new.add_argument("--checker")
    new.set_defaults(run=create)
    zip_cmd = sub.add_parser("zip")
    zip_cmd.add_argument("directory", type=Path)
    zip_cmd.add_argument("output", type=Path)
    zip_cmd.add_argument("--checker", required=True)
    zip_cmd.set_defaults(run=archive)
    args = p.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
