"""Build the unsigned Store package with Python 3.11+ and Microsoft SDK tools."""

import base64
import hashlib
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import tomllib
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
CONFIG = ROOT / "packaging/windows"
DIST = ROOT / "target/store"
PFN = "RoviumLabs.AxonIDE_nagnsjdg51w06"
PUBLISHER = "CN=31B309B6-7F88-4A87-A63D-1C1598947E17"
PYTHON = "https://api.nuget.org/v3-flatcontainer/python/3.13.17/python.3.13.17.nupkg"
HARPER = "https://github.com/Automattic/harper/releases/download/v3.4.0/harper-ls-x86_64-pc-windows-msvc.zip"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def store_version(version):
    # Identity requires a positive major. The Store owns the revision.
    require(
        re.fullmatch(r"(0|[1-9][0-9]*)(\.(0|[1-9][0-9]*)){2}", version),
        f"Expected stable Cargo version, got {version}",
    )
    major, minor, patch = map(int, version.split("."))
    require(max(major + 1, minor, patch) <= 65535, "MSIX version overflow")
    return f"{major + 1}.{minor}.{patch}.0"


def fetch(url, sha, cache):
    path = cache / url.rsplit("/", 1)[1]
    if not path.exists():
        with (
            urllib.request.urlopen(url, timeout=120) as response,
            path.open("xb") as out,
        ):
            shutil.copyfileobj(response, out)
    require(digest(path) == sha, f"Checksum mismatch: {path}")
    return path


def runtime(stage, cache):
    # A relocatable CPython distribution, without a venv pointing at the build PC.
    python = stage / "python"
    archive = fetch(
        PYTHON,
        "dce409744b088f94c6e37ba41f8100c384c27e029e843237364c602d30d475e5",
        cache,
    )
    with ZipFile(archive) as z:
        for name in z.namelist():
            if not name.startswith("tools/") or name.startswith(
                ("tools/include/", "tools/libs/", "tools/Lib/site-packages/pip")
            ):
                continue
            dest = python / name.removeprefix("tools/")
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(z.read(name))

    lock = CONFIG / "requirements.txt"
    wheels = cache / "wheels"
    hashes = {
        line.split("sha256:")[1]
        for line in lock.read_text().splitlines()
        if "sha256:" in line
    }
    if not wheels.exists():
        subprocess.run(
            [
                sys.executable,
                "-m",
                "pip",
                "download",
                "--only-binary=:all:",
                "--no-deps",
                "--require-hashes",
                "--platform",
                "win_amd64",
                "--python-version",
                "313",
                "--extra-index-url",
                "https://download.pytorch.org/whl/cpu",
                "-r",
                lock,
                "-d",
                wheels,
            ],
            check=True,
        )
    for wheel in sorted(wheels.glob("*.whl")):
        hashes.remove(digest(wheel))
        # Lay out the locked wheels directly. Generated console launchers would
        # contain absolute builder paths. AXON uses modules and native tools.
        with ZipFile(wheel) as z:
            for name in z.namelist():
                if name.endswith(("/", ".lib")) or name.startswith(
                    ("torch/include/", "torch/bin/")
                ):
                    continue
                if name.startswith("uv-"):
                    if name.endswith("/uv.exe"):
                        (stage / "lib/axon/uv.exe").write_bytes(z.read(name))
                    elif "/licenses/" in name:
                        (
                            stage / "share/licenses/axon" / ("uv-" + Path(name).name)
                        ).write_bytes(z.read(name))
                    continue
                if name.startswith("setuptools/") and name.endswith(".exe"):
                    continue
                if "/pydevd_attach_to_process/" in name and name.endswith(
                    (".dll", ".exe")
                ):
                    continue
                if ".data/" in name:
                    scheme, rel = name.split(".data/", 1)[1].split("/", 1)
                    dest = {"data": python, "scripts": python / "Scripts"}[scheme] / rel
                else:
                    dest = python / "Lib/site-packages" / name
                dest.parent.mkdir(parents=True, exist_ok=True)
                with z.open(name) as source, dest.open("xb") as out:
                    shutil.copyfileobj(source, out)
    require(not hashes, "Incomplete Windows wheel set")


def build(work):
    source = work / "source"
    source.mkdir()
    subprocess.run(
        [
            "git",
            "-c",
            "core.autocrlf=false",
            "archive",
            "--format=zip",
            "-o",
            work / "examples.zip",
            "HEAD",
            "--",
            "examples",
        ],
        check=True,
    )
    with ZipFile(work / "examples.zip") as z:
        z.extractall(source)
    # include_bytes! reads relative to the source tree. Isolate both the
    # embedded notebooks and the on-disk lessons from working copy edits.
    for name in ("src", "assets", "crates"):
        shutil.copytree(ROOT / name, source / name)
    for name in ("Cargo.toml", "Cargo.lock", "build.rs", "axon.rc"):
        shutil.copyfile(ROOT / name, source / name)
    (source / "python").mkdir()
    for path in (ROOT / "python").glob("*.py"):
        shutil.copyfile(path, source / "python" / path.name)
    target = "x86_64-pc-windows-msvc" if os.name == "nt" else "x86_64-pc-windows-gnu"
    output = ROOT / "target/store-build"
    subprocess.run(
        [
            "cargo",
            "rustc",
            "--locked",
            "--release",
            "--bin",
            "axon",
            "--features",
            "microsoft-store",
            "--target",
            target,
            "--target-dir",
            output,
            "--manifest-path",
            source / "Cargo.toml",
            "--",
            f"--remap-path-prefix={source}=.",
        ],
        check=True,
        env=dict(os.environ, AXON_EXAMPLES_DIR=str(source / "examples")),
    )
    return output / target / "release/axon.exe", source / "examples"


def stage_app(stage, exe, examples, cache, version):
    for name in ("bin", "lib/axon", "share/licenses/axon", "share/axon/examples"):
        (stage / name).mkdir(parents=True)
    shutil.copyfile(exe, stage / "bin/axon.exe")
    harper = fetch(
        HARPER,
        "07b1eed553827cc98483b7fc15da018ee76bd357b977ab04f3c07d9de820ede9",
        cache,
    )
    with ZipFile(harper) as z:
        z.extract("harper-ls.exe", stage / "lib/axon")
    for path in examples.glob("*.ipynb"):
        shutil.copyfile(path, stage / "share/axon/examples" / path.name)
    for path in [
        ROOT / "LICENSE",
        ROOT / "assets/fonts/OFL.txt",
        ROOT / "assets/fonts/AUTHORS.txt",
        *(ROOT / "assets/licenses").glob("*.txt"),
    ]:
        shutil.copyfile(path, stage / "share/licenses/axon" / path.name)
    shutil.copyfile(ROOT / "python/pyproject.toml", stage / "share/axon/pyproject.toml")
    shutil.copytree(CONFIG / "Assets", stage / "Assets")
    xml = (CONFIG / "AppxManifest.xml.in").read_text(encoding="utf-8")
    (stage / "AppxManifest.xml").write_text(
        xml.replace("@VERSION@", version), encoding="utf-8"
    )
    runtime(stage, cache)


def validate(stage, version):
    manifest = ET.parse(stage / "AppxManifest.xml")
    identity = manifest.find("{*}Identity")
    require(
        identity is not None
        and identity.attrib
        == {
            "Name": PFN.split("_")[0],
            "Publisher": PUBLISHER,
            "ProcessorArchitecture": "x64",
            "Version": version,
        },
        "Unexpected Partner Center identity",
    )
    require(
        manifest.findtext("{*}Properties/{*}PublisherDisplayName") == "Rovium Labs",
        "Publisher mismatch",
    )
    app = manifest.find("{*}Applications/{*}Application")
    require(
        app is not None
        and app.get("EntryPoint") == "Windows.FullTrustApplication"
        and app.get("Executable") == r"bin\axon.exe",
        "Wrong desktop entry point",
    )
    capabilities = manifest.findall("{*}Capabilities/*")
    require(
        len(capabilities) == 1 and capabilities[0].get("Name") == "runFullTrust",
        "Check capabilities",
    )
    require(
        app.findtext(".//{*}FileType") == ".ipynb"
        and manifest.find("{*}Dependencies/{*}PackageDependency").get("Name")
        == "Microsoft.VCLibs.140.00.UWPDesktop",
        "Missing notebook association or desktop runtime",
    )
    for size in (44, 50, 150):
        logo = (stage / f"Assets/Logo{size}.png").read_bytes()
        require(
            logo.startswith(b"\x89PNG\r\n\x1a\n")
            and struct.unpack(">II", logo[16:24]) == (size, size),
            f"Invalid {size}px logo",
        )
    for path in (
        "python/python.exe",
        "python/python313.dll",
        "python/Scripts/ruff.exe",
        "python/Scripts/pyrefly.exe",
        "lib/axon/uv.exe",
        "lib/axon/harper-ls.exe",
        "python/share/jupyter/kernels/python3/kernel.json",
        "python/Lib/site-packages/ipykernel_launcher.py",
        "python/Lib/site-packages/jupyter_client/__init__.py",
        "python/Lib/site-packages/torch/lib/torch_cpu.dll",
    ):
        require((stage / path).is_file(), f"Missing runtime file {path}")
    require(
        len(list((stage / "share/axon/examples").glob("*.ipynb"))) == 8,
        "Incomplete examples",
    )
    binary = (stage / "bin/axon.exe").read_bytes()
    require(
        b"Repair Axon IDE" in binary
        and b"AXON-Updater" not in binary
        and b"Check for updates" not in binary,
        "Expected an updater-free Store build",
    )
    for path in stage.rglob("*"):
        if path.suffix.lower() in {".exe", ".dll", ".pyd"}:
            with path.open("rb") as pe:
                pe.seek(60)
                pe.seek(int.from_bytes(pe.read(4), "little"))
                require(pe.read(6) == b"PE\0\0\x64\x86", f"Not x64: {path}")


def verify_contents(package, stage, unpacked):
    with ZipFile(package) as z:
        require("AppxSignature.p7x" not in z.namelist(), "Unexpected package signature")
        blockmap = ET.fromstring(z.read("AppxBlockMap.xml"))
        require(blockmap.get("HashMethod", "").endswith("#sha256"), "Expected SHA-256")
        names = {item.attrib["Name"].replace("\\", "/") for item in blockmap}
    expected = {
        path.relative_to(stage).as_posix()
        for path in stage.rglob("*")
        if path.is_file()
    }
    require(names == expected, f"Unexpected package contents: {names ^ expected}")
    require(len(names) == len(blockmap), "Duplicate block map entry")
    blocks = 0
    for item in blockmap:
        name = item.attrib["Name"].replace("\\", "/")
        original = stage / name
        require(
            original.stat().st_size == int(item.attrib["Size"]), f"Wrong size: {name}"
        )
        with original.open("rb") as source, (unpacked / name).open("rb") as output:
            for block in item.findall("{*}Block"):
                data = source.read(65536)
                require(data == output.read(65536), f"Round trip failed: {name}")
                require(
                    hashlib.sha256(data).digest()
                    == base64.b64decode(block.attrib["Hash"]),
                    f"Bad block hash: {name}",
                )
                blocks += 1
            require(
                not source.read(1) and not output.read(1),
                f"Incomplete block map: {name}",
            )
    print(f"Validated {len(names)} payload files and {blocks} blocks", flush=True)


def pack(stage, work, version, sdk):
    validate(stage, version)
    package = work / f"RoviumLabs.AxonIDE_{version}_x64.msix"
    unpacked = work / "unpacked"
    if os.name == "nt":
        subprocess.run(
            [sdk, "pack", "/d", stage, "/p", package, "/h", "SHA256"], check=True
        )
        subprocess.run([sdk, "unpack", "/p", package, "/d", unpacked], check=True)
    else:
        subprocess.run([sdk, "pack", "-d", stage, "-p", package], check=True)
        subprocess.run(
            [sdk, "unpack", "-p", package, "-d", unpacked, "-ss", "-pfn"], check=True
        )
        unpacked /= f"RoviumLabs.AxonIDE_{version}_x64__{PFN.split('_')[1]}"
    verify_contents(package, stage, unpacked)
    if os.name == "nt":
        subprocess.run(
            [
                sys.executable,
                Path(__file__).with_name("test_msix_runtime.py"),
                unpacked,
            ],
            check=True,
            timeout=600,
        )
    DIST.mkdir(parents=True, exist_ok=True)
    dest = DIST / package.name
    package.replace(dest)
    shutil.copyfile(unpacked / "AppxManifest.xml", DIST / "AppxManifest.xml")
    checksum = f"{digest(dest)}  {dest.name}\n"
    dest.with_suffix(".msix.sha256").write_text(checksum, encoding="ascii")
    print(checksum)


def main():
    os.chdir(ROOT)
    (ROOT / "target").mkdir(exist_ok=True)
    version = store_version(
        tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    )
    if os.name == "nt":
        kits = Path(os.environ["ProgramFiles(x86)"]) / "Windows Kits/10/bin"
        sdk = max(
            kits.glob("10.0.*/x64/makeappx.exe"),
            key=lambda p: tuple(map(int, p.parents[1].name.split("."))),
        )
    else:
        sdk = shutil.which("makemsix")
        require(
            sdk,
            "Install Microsoft's MSIX SDK with packing and schema validation enabled",
        )
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="msix-") as folder:
        work = Path(folder)
        exe, examples = build(work)
        stage = work / "stage"
        stage_app(stage, exe, examples, work, version)
        pack(stage, work, version, sdk)


if __name__ == "__main__":
    main()
