#!/usr/bin/env python3
"""Add CSS properties that ship in two browser engines to css_properties.rs.

Only adds names, never removes them. Run sync_strict_props.py afterwards, or use `pnpm sync:css`.

Usage (from repo root):
  python3 crates/pandacss_codegen/scripts/sync_css_properties.py [--write]
"""

from __future__ import annotations

import argparse
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
BROWSER_DATA = ROOT / "node_modules/@mdn/browser-compat-data/data.json"
CSS_NAMES = ROOT / "crates/pandacss_shared/src/css_properties.rs"

ENGINES = ("chrome", "firefox", "safari")
MIN_ENGINES = 2
NAMES_BLOCK = re.compile(r"(CSS_PROPERTY_NAMES: &\[&str\] = &\[\n)(.*?)(\];)", re.S)
# Limits that mean a browser doesn't support the property as written.
SUPPORT_LIMITS = ("flags", "prefix", "alternative_name", "partial_implementation", "version_removed")


def camel_case(name: str) -> str:
    return re.sub(r"-(\w)", lambda match: match.group(1).upper(), name)


def ships_in(compat: dict, engine: str) -> bool:
    support = compat["support"].get(engine, [])
    entries = support if isinstance(support, list) else [support]
    return any(
        entry.get("version_added") not in (None, False, "preview")
        and not any(entry.get(limit) for limit in SUPPORT_LIMITS)
        for entry in entries
    )


def shipped_properties(data: dict) -> set[str]:
    names = set()
    for name, entry in data["css"]["properties"].items():
        compat = entry.get("__compat")
        # `custom-property` is MDN's entry for `--*`.
        if compat is None or name.startswith("-") or name == "custom-property":
            continue
        if compat["status"]["deprecated"]:
            continue
        if sum(ships_in(compat, engine) for engine in ENGINES) >= MIN_ENGINES:
            names.add(camel_case(name))
    return names


def element_attributes(data: dict) -> set[str]:
    groups = [
        group
        for language in ("html", "svg")
        for group in (data[language]["global_attributes"], *data[language]["elements"].values())
    ]
    return {camel_case(name).lower() for group in groups for name in group if name != "__compat"}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="update css_properties.rs")
    args = parser.parse_args()

    if not BROWSER_DATA.exists():
        raise SystemExit("missing @mdn/browser-compat-data: run `pnpm install` first")

    data = json.loads(BROWSER_DATA.read_text())
    source = CSS_NAMES.read_text()
    block = NAMES_BLOCK.search(source)
    if block is None:
        raise SystemExit(f"CSS_PROPERTY_NAMES not found in {CSS_NAMES}")

    current = set(re.findall(r'"(\w+)"', block.group(2)))
    attributes = element_attributes(data)
    missing = sorted(shipped_properties(data) - current)
    # A listed name becomes a JSX style prop, so it would stop reaching the element.
    conflicts = [name for name in missing if name.lower() in attributes]
    additions = [name for name in missing if name not in conflicts]

    print(f"current={len(current)} missing={len(additions)}")
    for name in additions:
        print(f"  + {name}")
    for name in conflicts:
        print(f"  ? {name} is also an element attribute, add it by hand if it should be a style prop")

    if not additions:
        return
    if not args.write:
        print("\n(dry run — pass --write to update css_properties.rs)")
        return

    rows = "".join(f'    "{name}",\n' for name in sorted(current | set(additions)))
    CSS_NAMES.write_text(source[: block.start(2)] + rows + source[block.end(2) :])
    print(f"\nwrote {CSS_NAMES.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
