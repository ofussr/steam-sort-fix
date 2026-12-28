"""Build, unpack and smoke-test a native desktop package. Python 3.12+."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import plistlib
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
SYSTEM = {"win32": "windows", "darwin": "macos", "linux": "linux"}[sys.platform]
ARCH = {"amd64": "x64", "x86_64": "x64", "aarch64": "arm64", "arm64": "arm64"}[
    platform.machine().lower()]
DOCS = ["LICENSE", "SLINT-LICENSE.md", "THIRD_PARTY_NOTICES.txt", "README.md",
        "README.ru.md", "CHANGELOG.md", "USER_GUIDE.md", "VALIDATION.md",
        "ARCHITECTURE.md", "SORTING_SPEC.md", "STORAGE_FORMAT.md", "ROADMAP.md"]
APP = "Steam Sort Fix.app"


def run(*args):
    subprocess.run(args, check=True)


def output(*args):
    return subprocess.check_output(args, text=True, encoding="utf-8").strip()


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def check_binary(path, gui):
    """Check the machine field in the binary itself, independent of its filename."""
    with path.open("rb") as f:
        if SYSTEM == "windows":
            require(f.read(2) == b"MZ", "Missing DOS header")
            f.seek(60)
            f.seek(int.from_bytes(f.read(4), "little"))
            header = f.read(96)
            require(header[:4] == b"PE\0\0", "Missing PE signature")
            machine = struct.unpack_from("<H", header, 4)[0]
            expected = {"x64": 0x8664, "arm64": 0xAA64}[ARCH]
            require(machine == expected, "Wrong Windows architecture")
            require(struct.unpack_from("<H", header, 92)[0] == (2 if gui else 3),
                    "Wrong GUI/console subsystem")
        elif SYSTEM == "linux":
            header = f.read(20)
            require(header[:6] == b"\x7fELF\x02\x01", "Expected 64-bit ELF")
            machine = struct.unpack_from("<H", header, 18)[0]
            require(machine == {"x64": 62, "arm64": 183}[ARCH], "Wrong ELF architecture")
        else:
            run("lipo", path, "-verify_arch", "arm64" if ARCH == "arm64" else "x86_64")


def build(folder, target, version):
    meta = json.loads(output("cargo", "metadata", "--format-version", "1", "--locked",
                             "--filter-platform", target))
    native = output("rustc", "-vV").split("host: ")[1].splitlines()[0]
    explicit = ["--target", target] if target != native or os.getenv("GITHUB_ACTIONS") else []
    dest = Path(meta["target_directory"])
    if explicit:
        dest /= target
    binary = "steam-sort-fix.exe" if SYSTEM == "windows" else "steam-sort-fix"
    built = dest / "release" / binary
    command = ["cargo", "build", "--locked", "--release", *explicit]
    cli = gui = Path(binary)
    if SYSTEM == "windows":
        cli, gui = Path("SteamSortFix-CLI.exe"), Path("SteamSortFix.exe")
        run(*command, "--no-default-features")
        shutil.copy2(built, folder / cli)
        for file in ("Demo.cmd", "README.ru.txt"):
            shutil.copy2(ROOT / "packaging/windows" / file, folder)
    elif SYSTEM == "macos":
        gui = cli = Path(APP) / "Contents/MacOS" / binary
        (folder / gui).parent.mkdir(parents=True)
        plist = dict(CFBundleName="Steam Sort Fix", CFBundleDisplayName="Steam Sort Fix",
                     CFBundleExecutable=binary, CFBundleIdentifier="org.steamsortfix.desktop",
                     CFBundlePackageType="APPL", CFBundleShortVersionString=version,
                     CFBundleVersion=version, NSHighResolutionCapable=True)
        (folder / APP / "Contents/Info.plist").write_bytes(plistlib.dumps(plist))
    run(*command)
    shutil.copy2(built, folder / gui)
    if SYSTEM == "macos":
        run("codesign", "--force", "--sign", "-", folder / APP)
    for filename in [*DOCS, f"RELEASE_NOTES_{version}.md"]:
        shutil.copy2(ROOT / filename, folder)
    run(sys.executable, "tests/fixtures.py", folder / "SampleSteam", "42", "16")
    with (folder / "THIRD_PARTY.md").open("w", encoding="utf-8") as notices:
        print(f"# Dependencies for {target}\n\nIncludes build dependencies.\n", file=notices)
        for pkg in sorted(meta["packages"], key=lambda x: (x["name"], x["version"])):
            if pkg["source"]:
                name, ver = pkg["name"], pkg["version"]
                license_id = pkg["license"] or pkg["license_file"] or "see source"
                print(f"- [{name} {ver}](https://crates.io/crates/{name}/{ver}) — {license_id}",
                      file=notices)
    return gui, cli


def archive_and_check(folder, dest, gui, cli, version):
    if SYSTEM == "linux":
        with tarfile.open(dest, "w:gz") as archive:
            archive.add(folder, arcname=folder.name)
    elif SYSTEM == "macos":
        run("ditto", "-c", "-k", "--keepParent", folder, dest)
    else:
        with zipfile.ZipFile(dest, "w", compression=zipfile.ZIP_DEFLATED) as archive:
            for path in folder.rglob("*"):
                archive.write(path, path.relative_to(folder.parent))
    with tempfile.TemporaryDirectory() as unpack:
        if SYSTEM == "linux":
            with tarfile.open(dest) as archive:
                archive.extractall(unpack, filter="data")
        elif SYSTEM == "macos":
            run("ditto", "-x", "-k", dest, unpack)
        else:
            with zipfile.ZipFile(dest) as archive:
                archive.extractall(unpack)
        root = Path(unpack) / folder.name
        for original in folder.rglob("*"):
            if original.is_file():
                recovered = root / original.relative_to(folder)
                require(recovered.read_bytes() == original.read_bytes(), f"Mismatch: {original}")
        check_binary(root / gui, True)
        if gui != cli:
            check_binary(root / cli, False)
        if SYSTEM == "macos":
            run("codesign", "--verify", "--strict", root / APP)
        require(output(root / cli, "--version") == "steam-sort-fix " + version, "Wrong version")
        for account in ("101", "202"):
            rows = output(root / cli, "scan", root / "SampleSteam", account).splitlines()[2:]
            states = [row.split("\t")[-1] for row in rows]
            require(len(rows) == 13 and states.count("selected") == 8
                    and states.count("review") == 4 and states.count("custom") == 1,
                    f"Unexpected preview: {states}")


def main():
    os.chdir(ROOT)
    args = argparse.ArgumentParser()
    args.add_argument("--target", default=output("rustc", "-vV").split("host: ")[1].splitlines()[0])
    target = args.parse_args().target
    cpu = "x86_64" if ARCH == "x64" else "aarch64"
    suffix = {"linux": "unknown-linux-gnu", "windows": "pc-windows-msvc", "macos": "apple-darwin"}
    require(target == f"{cpu}-{suffix[SYSTEM]}", f"Expected native build for {SYSTEM}/{ARCH}")
    version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
    name = f"SteamSortFix-{version}-{SYSTEM}-{ARCH}"
    dist = ROOT / "dist"
    dist.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=dist) as temp:
        folder = Path(temp) / "SteamSortFix"
        folder.mkdir()
        gui, cli = build(folder, target, version)
        package = Path(temp) / (name + (".tar.gz" if SYSTEM == "linux" else ".zip"))
        archive_and_check(folder, package, gui, cli, version)
        filename = package.replace(dist / package.name)
    digest = hashlib.sha256(filename.read_bytes()).hexdigest()
    print(digest, filename)
    if os.getenv("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
            print("archive=" + filename.relative_to(ROOT).as_posix(), file=out)
    if os.getenv("GITHUB_STEP_SUMMARY"):
        sha = output("git", "rev-parse", "HEAD")
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as out:
            print(f"### {name}\n\nSource `{sha}`\n\nSHA-256 `{digest}`", file=out)


if __name__ == "__main__":
    main()
