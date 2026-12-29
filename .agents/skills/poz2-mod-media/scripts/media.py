"""Attach or check native presentation media in a POZ2 custom faction pack."""
import argparse
import json
from pathlib import Path
import re
import struct
import tomllib

CUES = {"select", "ack", "move", "attack", "attack_move", "capture", "retreat", "stop", "build"}
ARMY = {"captured", "built", "repair", "repaired", "kill", "damaged", "hit", "pinned"}
BUILDINGS = {"Hq", "Barracks", "SupportDepot", "MotorPool", "TankDepot"}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def png(data, limit):
    require(data.startswith(b"\x89PNG\r\n\x1a\n") and len(data) >= 33, "expected PNG")
    w, h, bits, kind = struct.unpack_from(">IIBB", data, 16)
    require(0 < w <= limit and 0 < h <= limit and kind in (2, 3, 6) and bits <= 16, "PNG dimensions or colour")


def validate(path, ext, rig=False):
    require(path.is_file() and not path.is_symlink(), str(path))
    require(re.fullmatch(r"[A-Za-z0-9_-][A-Za-z0-9_.-]{0,127}", path.name) and path.suffix == ext, path.name)
    require(path.stat().st_size <= (12 if ext == ".glb" else 2) << 20, "file too large")
    data = path.read_bytes()
    if ext == ".png":
        png(data, 512)
    elif ext == ".ogg":
        require(data.startswith(b"OggS") and b"\x01vorbis" in data[:128], "expected Vorbis")
    else:
        magic, version, size, length, tag = struct.unpack_from("<4sIII4s", data)
        require((magic, version, size, tag) == (b"glTF", 2, len(data), b"JSON"), "expected GLB 2")
        doc = json.loads(data[20:20+length])
        require(all("nodes" in scene for scene in doc.get("scenes", [])), "include nodes=[] for empty GLB scenes")
        if rig:
            require(len(data) <= 8 << 20 and len(doc["buffers"]) == 1 and "uri" not in doc["buffers"][0], "embed one buffer up to 8 MiB")
            require(sum("skin" in n and "mesh" in n for n in doc["nodes"]) == 1, "attach the skin to the mesh")
            require(len(doc["nodes"]) <= 128 and len(doc.get("skins", [])) == len(doc["meshes"]) == 1, "use one mesh and one skin")
            skin = doc["skins"][0]
            names = [doc["nodes"][i]["name"].lower() for i in skin["joints"]]
            require(2 <= len(set(names)) == len(names) <= 96 and all(names), "use unique named bones")
            require(doc["accessors"][skin["inverseBindMatrices"]]["count"] == len(names), "incomplete bind pose")
            primitives = doc["meshes"][0]["primitives"]
            require(len(primitives) == 1 and primitives[0].get("mode", 4) == 4, "one triangle primitive")
            prim = primitives[0]
            attrs = prim["attributes"]
            require({"POSITION", "NORMAL", "JOINTS_0", "WEIGHTS_0"} <= attrs.keys(), "missing skin attributes")
            n = doc["accessors"][attrs["POSITION"]]["count"]
            indices = doc["accessors"][prim["indices"]]["count"]
            require(3 <= n <= 60000 and 3 <= indices <= 240000 and indices % 3 == 0, "skin mesh limits")
            require(all(doc["accessors"][i]["count"] == n for i in attrs.values()), "attribute counts differ")
            material = doc["materials"][prim["material"]] if "material" in prim else {}
            base = material.get("pbrMetallicRoughness", {}).get("baseColorTexture")
            require(len(doc.get("images", [])) == int(base is not None), "embed only a referenced base colour image")
            if base is None:
                require("COLOR_0" in attrs, "provide COLOR_0 or a base colour texture")
                return data
            require(base.get("texCoord", 0) == 0 and "TEXCOORD_0" in attrs, "base colour requires UV0")
            require(doc["textures"][base["index"]]["source"] == 0, "use embedded image 0")
        require(len(doc["buffers"]) == len(doc["images"]) == 1 and "uri" not in doc["buffers"][0], "embed one buffer and texture")
        require(rig or len(doc["nodes"]) <= 128 and all("skin" not in n and not n.get("children") for n in doc["nodes"]), "use flat rigid nodes")
        image = doc["images"][0]
        require(image.get("mimeType") == "image/png" and "uri" not in image, "embed a PNG")
        view = doc["bufferViews"][image["bufferView"]]
        start = 28 + length + view.get("byteOffset", 0)
        png(data[start:start+view["byteLength"]], 2048)
        for mesh in doc["meshes"]:
            for p in mesh["primitives"]:
                require(p.get("mode", 4) == 4 and "indices" in p and
                        {"POSITION", "NORMAL", "TEXCOORD_0"} <= p["attributes"].keys(), "indexed triangles, normals and UVs required")
    return data


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("pack", type=Path)
    p.add_argument("faction")
    p.add_argument("--icon", action="append", default=[], metavar="KEY=PNG")
    p.add_argument("--model", action="append", default=[], metavar="SQUAD=GLB")
    p.add_argument("--infantry", action="append", default=[], metavar="SQUAD=GLB")
    p.add_argument("--building-name", action="append", default=[], metavar="KIND=NAME")
    p.add_argument("--building", action="append", default=[], metavar="KIND=GLB")
    p.add_argument("--voice", action="append", default=[], metavar="SQUAD.CUE=OGG")
    args = p.parse_args()
    root = args.pack.resolve(strict=True)
    require(re.fullmatch("[a-z0-9_-]+", args.faction), "bad faction ID")
    manifest = tomllib.loads((root / "poz2-mod.toml").read_text("utf-8"))
    armies = {}
    for relative in manifest.get("overrides", []):
        path = (root / relative).resolve(strict=True)
        require(path.is_relative_to(root), "override outside pack")
        text = path.read_text("utf-8")
        data = json.loads(text) if path.suffix == ".json" else tomllib.loads(text)
        armies.update(data.get("factions", {}))
    army = armies[args.faction]
    units = {row["squad"] for row in army["roster"]} | {army["starting_engineer"]}
    keys = {"crest"} | {u + ".icon" for u in units} | {u + ".portrait" for u in units | BUILDINGS}
    keys |= {key + ".winter" for key in keys}
    folder = root / "media"
    require(not folder.is_symlink() and folder.resolve().parent == root, "unsafe media directory")
    spec = folder / (args.faction + ".json")
    require(not spec.is_symlink(), "unsafe manifest")
    doc = json.loads(spec.read_text("utf-8")) if spec.exists() else {"format": 1}
    require(doc.get("format") == 1 and doc.keys() <= {"format", "icons", "voices", "models", "buildings", "building_names", "infantry"}, "unknown format")
    labels = doc.setdefault("building_names", {})
    for pair in args.building_name:
        key, value = pair.split("=", 1)
        require(labels.setdefault(key, value) == value, "edit existing label explicitly")
    require(labels.keys() <= BUILDINGS and all(isinstance(v, str) and v.strip() and v.isprintable()
            and len(v.encode()) <= 64 for v in labels.values()), "invalid building label")
    sources = {}
    for group, items, ext in [("icons", args.icon, ".png"), ("models", args.model, ".glb"), ("voices", args.voice, ".ogg"),
                              ("infantry", args.infantry, ".glb"), ("buildings", args.building, ".glb")]:
        table = doc.setdefault(group, {})
        for pair in items:
            key, file = pair.split("=", 1)
            path = Path(file)
            require(path.suffix == ext, pair)
            require(sources.setdefault(path.name, path) == path, "duplicate basename")
            if group == "voices":
                unit, cue = key.rsplit(".", 1)
                pool = table.setdefault(unit, {}).setdefault(cue, [])
                if path.name not in pool:
                    pool.append(path.name)
            else:
                require(table.setdefault(key, path.name) == path.name, "edit existing binding explicitly")
    require(doc["icons"].keys() <= keys and doc["models"].keys() <= units, "unknown art target")
    require(all(key[:-7] in doc["icons"] for key in doc["icons"] if key.endswith(".winter")), "provide summer fallback")
    require(len(doc["models"]) <= 16 and len(doc["icons"]) <= 180 and len(doc["voices"]) <= 64, "media entry limit")
    require(doc["buildings"].keys() <= BUILDINGS and doc["infantry"].keys() <= units and len(doc["infantry"]) <= 32, "unknown structure or soldier target")
    rigs = set(doc["infantry"].values())
    require(rigs.isdisjoint(set(doc["models"].values()) | set(doc["buildings"].values())), "rig used as rigid mesh")
    entries = [(f, ".png") for f in doc["icons"].values()] + [(f, ".glb") for k in ("models", "buildings", "infantry") for f in doc[k].values()]
    for unit, cues in doc["voices"].items():
        require(unit in units or unit == "army", unit)
        require(cues.keys() <= (ARMY if unit == "army" else CUES), "unknown cue")
        for pool in cues.values():
            require(isinstance(pool, list) and 1 <= len(pool) <= 12, "voice pool size")
            entries.extend((f, ".ogg") for f in pool)
    output = json.dumps(doc, sort_keys=True, indent=2).encode()
    require(len(output) <= 256 << 10, "manifest too large")
    total = len(output)
    new = {}
    for name, ext in sorted(set(entries)):
        require(Path(name).name == name and ":" not in name and "\\" not in name, "unsafe media reference")
        target = folder / name
        data = validate(sources.get(name, target), ext, name in rigs)
        total += len(data)
        require(total <= 192 << 20, "pack media budget")
        if not target.exists():
            new[target] = data
        else:
            require(not target.is_symlink() and target.read_bytes() == data, "conflicting file")
    require(spec.exists() or sources or labels, "no media bindings yet")
    if sources or args.building_name:
        folder.mkdir(exist_ok=True)
        for path, data in new.items():
            with path.open("xb") as f:
                f.write(data)
        tmp = spec.with_suffix(".json.new")
        with tmp.open("xb") as f:
            f.write(output)
        tmp.replace(spec)
    print(f"{len(set(entries))} unique assets, {total} bytes. Run the client decoder test for playback and rendering.")


if __name__ == "__main__":
    main()
