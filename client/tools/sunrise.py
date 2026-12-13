#!/usr/bin/env python3
"""Generate a separate, source-only Sunset mod for the pinned Sunrise SDK."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import tomllib
import zipfile

CLIENT = Path(__file__).resolve().parents[1]
SOURCE = CLIENT / "sunset"
PORT = CLIENT / "sunrise"


def read(path):
    return path.read_text(encoding="utf-8")


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")


def rename(text):
    # Keep Sunset identifiers such as horizon_ticks and horizon_all intact.
    text = re.sub(r"\bhorizon_(?=\w+::|mod\b)", "sunrise_", text)
    return text.replace("crates/horizon-", "crates/sunrise-")


def unique(rows, kind):
    ids = {r["id"] for r in rows}
    if len(ids) != len(rows):
        raise ValueError(f"duplicate {kind} id")
    return ids


def manifest(text, pin):
    mod = tomllib.loads(rename(text))
    mod["description"] = mod["description"].replace("for Horizon", "for Sunrise")
    native = mod["native"]
    if native["game"] != pin["game"] or native["mixins"] != pin["mixins"]:
        raise ValueError("game or mixins pin changed, review the Sunrise port")
    del native["horizon"]
    native["sunrise"] = pin["sunrise"]

    modules = unique(native["module"], "module")
    hooks = unique(native["mixin"], "mixin")
    skipped = set(pin["skip_modules"])
    edits = [*pin["skip_mixins"], *pin["targets"], *pin["replace"]]
    if len(edits) != len(set(edits)):
        raise ValueError("conflicting Sunrise mixin rules")
    stale = (skipped - modules) | (set(edits) - hooks)
    if stale:
        raise ValueError(f"stale Sunrise rules: {sorted(stale)}")

    native["module"] = [row for row in native["module"] if row["id"] not in skipped]
    result = []
    for row in native["mixin"]:
        name = row["id"]
        if name in pin["skip_mixins"]:
            continue
        if name in pin["targets"]:
            row["target"] = pin["targets"][name]
        if name in pin["replace"]:
            row = {"id": name, "helper": row["helper"], **pin["replace"][name]}
        result.append(row)
    native["mixin"] = result + pin["extra"]
    unique(native["mixin"], "mixin")
    return mod


def value(item):
    # The native manifest uses strings, bools, integers, arrays and inline tables.
    if isinstance(item, dict):
        return "{ " + ", ".join(f"{key} = {value(v)}" for key, v in item.items()) + " }"
    if isinstance(item, list):
        return "[" + ", ".join(map(value, item)) + "]"
    if isinstance(item, (str, int)):
        return json.dumps(item, ensure_ascii=False)
    raise ValueError(f"unsupported manifest value {item!r}")


def encode(mod):
    def fields(table, exclude):
        return [f"{k} = {value(v)}" for k, v in table.items() if k not in exclude]

    native = mod["native"]
    lines = fields(mod, ("native",)) + ["", "[native]"] + fields(native, ("module", "mixin"))
    for kind in ("module", "mixin"):
        for row in native[kind]:
            lines.extend(["", f"[[native.{kind}]]", *fields(row, ())])
    text = "\n".join(lines) + "\n"
    if tomllib.loads(text) != mod:
        raise ValueError("manifest did not survive TOML round trip")
    return text


def check_sdk(sdk, pin, native):
    meta = json.loads(read(sdk / "sdk.json"))
    if (meta["build"]["commit"] != pin["sunrise"] or meta["build"]["game"] != pin["game"]
            or meta["mixins"]["rev"] != pin["mixins"] or meta["mixins"]["patch"] != pin["mixins_patch_sha256"]):
        raise ValueError("wrong Sunrise SDK, game or patched mixins tool")
    index = json.loads(read(sdk / "build-data/functions.json"))
    if index["build"]["commit"] != pin["sunrise"]:
        raise ValueError("function index belongs to another Sunrise build")
    missing = [row["id"] for row in native["mixin"]
               if re.sub(r"<[^>]+>", "", row["target"]) not in index["functions"]]
    if missing:
        raise ValueError(f"unresolved Sunrise mixins: {missing}")


def check_checkout(tree, pin, native):
    rev = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=tree, text=True).strip()
    patch = tree / "tools/mixins/narrow-reference-rule.patch"
    if rev != pin["sunrise"] or hashlib.sha256(patch.read_bytes()).hexdigest() != pin["mixins_patch_sha256"]:
        raise ValueError("wrong Sunrise source revision or mixins patch")
    for file in {row["file"] for row in native["module"]}:
        if not (tree / file).is_file():
            raise ValueError(f"missing Sunrise module target: {file}")


def check_plan(path, mod, folder):
    """Match the transformer's function replacement plan to the generated helpers."""
    plan = json.loads(read(path))
    native = mod["native"]
    revision = hashlib.sha256(native["sunrise"].encode()).hexdigest()
    if plan["inputs"].get(".horizon-revision") != revision:
        raise ValueError("plan belongs to another Sunrise revision")
    expected = {row["id"]: row for row in native["mixin"]}
    # The SDK rewrites the targets to generated traits in sunrise_patched.
    # The mod ID, injection ID, helper and call contract survive that rewrite.
    for entry in plan["injections"]:
        if entry["mod_id"] != mod["id"]:
            continue
        name = entry["injection_id"]
        row = expected.pop(name, None)
        if row is None:
            raise ValueError(f"unexpected or duplicate planned injection: {name}")
        if (entry["mod_version"] != mod["version"] or entry["kind"] != row["kind"]
                or entry["bindings"] != row.get("bindings", [])
                or entry["cancellable"] != row.get("cancellable", False)
                or entry["argument"] != row.get("argument")
                or entry["helper_source"].replace("\r\n", "\n") != read(folder / row["helper"])):
            raise ValueError(f"stale planned injection: {name}")
    if expected:
        raise ValueError(f"missing planned injections: {sorted(expected)}")
