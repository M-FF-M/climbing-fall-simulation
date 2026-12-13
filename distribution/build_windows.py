"""Build the portable Windows x64 preview with the pinned Rust toolchain."""

import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import zipfile


ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "target/packages"
NAME = "fall-windows-x64"
TARGET = "x86_64-pc-windows-msvc"
MANIFEST = "crates/fall-cli/Cargo.toml"
CARGO = ["--manifest-path", MANIFEST, "--locked"]


def output(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True, encoding="utf-8").strip()


def build():
    # Keep the CRT choice local to this target. Development builds and the
    # Wasm workers should retain their normal flags and output directories.
    cache = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
    flags = ["-Ctarget-feature=+crt-static", f"--remap-path-prefix={cache}=/cargo",
             f"--remap-path-prefix={ROOT}=."]
    subprocess.run(["cargo", "build", *CARGO, "--bin", "fall", "--release",
                    "--target", TARGET, "--target-dir", "target"],
                   env={**os.environ, "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(flags)},
                   check=True, cwd=ROOT)
    exe = ROOT / "target" / TARGET / "release/fall.exe"
    audit_runtime(exe)
    # Share the exact Wasm build procedure with the website.
    subprocess.run(["node", "--preserve-symlinks", "--preserve-symlinks-main",
                    "crates/fall-cli/build-worker.mjs"], check=True, cwd=ROOT)
    return exe


def audit_runtime(exe):
    """Stop when a new native DLL dependency needs distribution review."""
    dumpbin = shutil.which("dumpbin")
    if not dumpbin:
        finder = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft Visual Studio/Installer/vswhere.exe"
        tools = output(finder, "-utf8", "-latest", "-products", "*", "-requires",
                       "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
                       "-find", r"VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe")
        if not tools:
            raise RuntimeError("Cannot find dumpbin in the Visual Studio x64 tools")
        dumpbin = tools.splitlines()[-1]
    result = subprocess.check_output([dumpbin, "/dependents", exe])
    imports = {s.decode("ascii").lower() for s in re.findall(rb"(?im)^\s*([^\s]+\.dll)\s*$", result)}
    allowed = {"kernel32.dll", "ntdll.dll", "ws2_32.dll", "bcryptprimitives.dll",
               "api-ms-win-core-synch-l1-2-0.dll"}
    if "kernel32.dll" not in imports or imports - allowed:
        raise RuntimeError(f"Review the executable imports before packaging: {sorted(imports)}")
    print("Native imports:", ", ".join(sorted(imports)), flush=True)


def notices():
    """Use the license files of the exact host and worker packages in the build."""
    packages = {}
    for platform in [TARGET, "wasm32-unknown-unknown"]:
        info = json.loads(output("cargo", "metadata", *CARGO, "--format-version", "1",
                                 "--filter-platform", platform))
        for package in info["packages"]:
            if package["source"]:
                packages[package["id"]] = package

    for key in sorted(packages):
        package = packages[key]
        root = Path(package["manifest_path"]).parent
        files = [p for p in root.iterdir() if p.is_file() and p.name.lower().startswith(
            ("license", "copying", "notice", "unlicense", "copyright"))]
        if not files:
            raise RuntimeError(f"Missing dependency notices for {key}")
        yield f"\n{'=' * 72}\n{package['name']} {package['version']}  ({package['license']})\n"
        for file in sorted(files):
            yield f"\n{file.name}\n\n{file.read_text(encoding='utf-8')}\n"


def release_label():
    """Keep the Windows guide, setup screen and native recordings in sync."""
    globals_js = (ROOT / "resources/globals.js").read_text(encoding="utf-8")
    ui = json.loads(output("node", "-e", globals_js + "\nconsole.log(JSON.stringify(GLOBALS))"))
    host = json.loads(output("cargo", "metadata", *CARGO, "--format-version", "1", "--no-deps"))
    version = next(p["version"] for p in host["packages"] if p["name"] == "fall-cli")
    if ui["version"] != version:
        raise RuntimeError("The UI and fall-cli must report the same version")
    return f'Version {version} ({ui["versionDate"]})'


def archive(exe, path):
    # Only public assets and the resolved examples go in the ZIP. Do not
    # copy the working tree, build logs, debug symbols or browser profiles.
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as package:
        def add(name, data):
            entry = zipfile.ZipInfo(NAME + "/" + name)
            entry.create_system = 0
            entry.external_attr = 0x20
            package.writestr(entry, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)

        add("fall.exe", exe.read_bytes())
        for name in ["README.txt", "Start Fall.cmd"]:
            text = (ROOT / "distribution/windows" / name).read_text(encoding="utf-8")
            if name == "README.txt":
                text = text.replace("\n\n", f"\n{release_label()}\n\n", 1)
            add(name, text.replace("\n", "\r\n").encode("utf-8"))
        for name in ["index.html", "main.js", "LICENSE.md"]:
            add(name, (ROOT / name).read_bytes())
        for file in sorted((ROOT / "resources").rglob("*")):
            if file.is_file() and file.suffix in {".js", ".mjs", ".wasm", ".css", ".svg", ".png", ".woff2", ".json"}:
                add(file.relative_to(ROOT).as_posix(), file.read_bytes())
        for file in sorted((ROOT / "scenarios").glob("*.v[0-9]*.json")):
            add(file.relative_to(ROOT).as_posix(), file.read_bytes())

        add("licenses/dependencies.txt", "".join(notices()).encode("utf-8"))
        icons = ROOT / "resources/material-symbols"
        for name in ("README.md", "LICENSE.txt"):
            add("licenses/material-symbols/" + name, (icons / name).read_bytes())
        rust = Path(output("rustc", "--print", "sysroot")) / "share/doc/rust"
        add("licenses/rust/COPYRIGHT-library.html", (rust / "COPYRIGHT-library.html").read_bytes())
        for file in sorted((rust / "licenses").glob("*.txt")):
            add("licenses/rust/licenses/" + file.name, file.read_bytes())


def main():
    if os.name != "nt":
        raise SystemExit("Run this build on Windows x64 with the MSVC tools installed.")
    exe = build()
    OUT.mkdir(parents=True, exist_ok=True)
    # A failed build never replaces the last working package.
    with tempfile.TemporaryDirectory(dir=OUT) as directory:
        path = Path(directory) / (NAME + ".zip")
        archive(exe, path)
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        checksum = path.with_suffix(".zip.sha256")
        checksum.write_text(f"{digest}  {path.name}\n", encoding="ascii", newline="\n")
        destination = path.replace(OUT / path.name)
        checksum.replace(OUT / checksum.name)
    print(f"Built {destination} ({destination.stat().st_size:,} bytes)")
    print(f"SHA-256 {digest}")


if __name__ == "__main__":
    main()
