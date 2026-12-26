"""Run from the source root with Python 3.11+. Review stdout before replacing
THIRD-PARTY-NOTICES.txt. On a Rust upgrade, review the new library notice format,
self-contained target objects and their upstream licenses before updating pins.
"""

import hashlib
import html
import os
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tomllib


# The official Rust distribution includes notices for the standard library,
# but not a separate index of the objects in this target's self-contained dir.
TARGET = "x86_64-unknown-linux-musl"
RUST = "1.101.0"
LIBRARY_SHA256 = "6ff267b906703be75054cd9148037ad347f3afa78f189108e60bd9933a0e3766"
RUNTIME_SHA256 = "60c1e5d84ad5b1994bc67acd78701d45b5b971a3888aa473cfaa4717d189e048"


def crate_notices(reference):
    local = Path("target/cargo-home")
    home = Path(os.getenv("CARGO_HOME") or (local if local.is_dir() else Path.home() / ".cargo"))
    cache = home / "registry/cache"
    for package in tomllib.loads(Path("Cargo.lock").read_text("utf-8"))["package"]:
        name, version = package["name"], package["version"]
        if name == "nomi" and "source" not in package:
            continue
        if package.get("source") != "registry+https://github.com/rust-lang/crates.io-index":
            sys.exit(f"Review non-registry dependency: {name}")
        key = f"{name}-{version}"
        if not re.fullmatch(r"[A-Za-z0-9_+.-]+", key):
            sys.exit("Invalid crate name or version in Cargo.lock")
        paths = list(cache.glob(f"index.crates.io-*/{key}.crate"))
        if len(paths) != 1 or paths[0].is_symlink() or not paths[0].is_file():
            sys.exit(f"Expected one cached {key}.crate in CARGO_HOME")
        with paths[0].open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() != package["checksum"]:
                sys.exit(f"Cargo.lock checksum mismatch: {key}")
            stream.seek(0)
            with tarfile.open(fileobj=stream) as archive:
                manifest = tomllib.load(archive.extractfile(f"{key}/Cargo.toml"))["package"]
                print(f"\n{name} {version} | {manifest['license']}")
                if manifest.get("authors"):
                    print("Authors:", ", ".join(manifest["authors"]))
                notices = sorted(member.name for member in archive if member.isfile() and
                                 re.match(r"(?i)(unlicen[cs]e|licen[cs]e|notice|copying|copyright|authors|patents)",
                                          Path(member.name).name))
                if not notices:
                    sys.exit(f"No license files for {key}")
                for path in notices:
                    print(path.removeprefix(key + "/"), reference(archive.extractfile(path).read().decode()))


def rust_notices(reference):
    rustc = ["rustup", "run", "stable", "rustc"]
    if subprocess.check_output([*rustc, "--version"], text=True).split()[1] != RUST:
        sys.exit(f"Expected stable Rust {RUST}. Review runtime attributions before upgrading.")
    root = Path(subprocess.check_output([*rustc, "--print", "sysroot"], text=True).strip())
    docs = root / "share/doc/rust"
    library = (docs / "COPYRIGHT-library.html").read_bytes()
    objects = root / "lib/rustlib" / TARGET / "lib/self-contained"
    digest = hashlib.sha256()
    for path in sorted(objects.iterdir()):
        digest.update(path.read_bytes())
    if hashlib.sha256(library).hexdigest() != LIBRARY_SHA256 or digest.hexdigest() != RUNTIME_SHA256:
        sys.exit("Rust notices or target objects changed. Review packaging/notices.py.")

    print(f"""
Rust {RUST} | {TARGET}

musl libc 1.2.5 and startup code | MIT
Copyright © 2005-2020 Rich Felker, et al.
See also the musl math attributions in the libm notice below.

LLVM libunwind and compiler runtime portions | Apache-2.0 WITH LLVM-exception
Copyright The LLVM Project contributors
Copyright 2003-2019 University of Illinois at Urbana-Champaign

GCC 9.4.0 startup objects (crtbegin, crtend) | GPL-3.0-or-later WITH GCC-exception-3.1
Copyright Free Software Foundation, Inc.

Rust distribution license files:""")
    for license_id in ("MIT", "Apache-2.0", "LLVM-exception", "BSD-2-Clause", "Unicode-3.0",
                       "GPL-3.0-or-later", "GCC-exception-3.1"):
        path = docs / "licenses" / f"{license_id}.txt"
        print(path.name, reference(path.read_text("utf-8")))

    # Preserve upstream notices as plain text. Replace preformatted blocks
    # before stripping markup so escaped license text is never treated as HTML.
    source = library.decode().split("<body>", 1)[1]
    source = re.sub(r"<pre>(.*?)</pre>", lambda m: reference(html.unescape(m[1]).strip("\n ")),
                    source, flags=re.DOTALL)
    source = re.sub(r"<h3>\S+ ", "\n", source)
    lines = html.unescape(re.sub(r"<[^>]+>", "", source)).splitlines()
    print("\n" + "\n".join(line.strip() for line in lines if line.strip()))


def main():
    texts = {}

    def reference(text):
        if not text.strip():
            sys.exit("Empty license text")
        return texts.setdefault(text.rstrip("\n"), f"[{len(texts) + 1}]")

    print("""Nomi TerMan third-party notices

Names and contact details below belong to public upstream attributions.
The inventory includes build tools, dependencies for other targets and the
Rust standard library's upstream inventory. Not all are linked into Nomi TerMan.
Bracketed numbers refer to the full texts at the end of this file.

Cargo.lock dependencies""")
    crate_notices(reference)
    rust_notices(reference)
    print("\nLicense and notice texts")
    for text, number in texts.items():
        print(f"\n{number}\n{text}")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    try:
        main()
    except (OSError, subprocess.CalledProcessError) as error:
        sys.exit(f"Cannot load cached crates or installed Rust licenses: {error}")
