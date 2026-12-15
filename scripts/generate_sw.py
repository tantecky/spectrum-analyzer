#!/usr/bin/env python3
"""Writes dist/sw.js with a precache list generated from the actual Trunk output.

Usage: python3 scripts/generate_sw.py [dist-dir]
"""

import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def main():
    dist = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "dist"
    dist = dist.resolve()
    index = dist / "index.html"
    if not index.is_file():
        raise SystemExit(f"error: {index} not found; run `trunk build --release` first")

    files = sorted(
        path
        for path in dist.rglob("*")
        if path.is_file()
        and path.name != "sw.js"
        and not any(part.startswith(".") for part in path.relative_to(dist).parts)
    )

    digest = hashlib.sha256()
    urls = []
    for path in files:
        relative = "/" + path.relative_to(dist).as_posix()
        data = path.read_bytes()
        digest.update(relative.encode("utf-8"))
        digest.update(b"\0")
        digest.update(hashlib.sha256(data).digest())
        urls.append(relative)

    # "/" serves the same shell as "/index.html" and makes offline launches at
    # the scope root hit the cache directly.
    precache = ["/"] + urls
    version = digest.hexdigest()[:12]

    template = (ROOT / "scripts" / "sw.template.js").read_text(encoding="utf-8")
    output = template.replace("__CACHE_VERSION__", version).replace(
        "__PRECACHE_URLS__", json.dumps(precache, indent=2)
    )
    (dist / "sw.js").write_text(output, encoding="utf-8")

    print(f"Generated {dist / 'sw.js'} (version {version}, {len(precache)} precached URLs)")


if __name__ == "__main__":
    main()
