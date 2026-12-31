"""Plan or publish a stable GitHub release from the current Cargo manifest."""

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import time
import tomllib
from pathlib import Path

REPOSITORY = "karthik132007/AXON"
VERSION = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")
PACKAGES = {
    "axon-linux-x64": (
        "AXON-linux-x64.AppImage",
        "AXON-linux-x64.tar.gz",
        "AXON-linux-x64.pkg.tar.zst",
    ),
    "axon-macos-arm64": ("AXON-macos-arm64.dmg",),
    "axon-windows-x64": ("AXON-windows-x64-setup.exe", "AXON-windows-x64.zip"),
}


def cargo_version():
    with Path("Cargo.toml").open("rb") as manifest:
        version = tomllib.load(manifest)["package"]["version"]
    match = VERSION.fullmatch(version)
    if not match:
        raise ValueError(f"Cargo version {version!r} must be stable MAJOR.MINOR.PATCH.")
    number = tuple(map(int, match.groups()))
    if any(part > limit for part, limit in zip(number, (255, 255, 65535), strict=True)):
        raise ValueError(f"Cargo version {version!r} exceeds Windows Installer limits.")
    return version, number


def gh(*args):
    return subprocess.run(
        ["gh", *args], check=True, stdout=subprocess.PIPE, text=True
    ).stdout


def api(path, *args):
    return json.loads(gh("api", f"repos/{REPOSITORY}/{path}", *args))


def pages(path):
    return [
        item
        for page in api(f"{path}?per_page=100", "--paginate", "--slurp")
        for item in page
    ]


def release_state(version, number, sha):
    tag = f"v{version}"
    releases = pages("releases")
    tags = {item["name"] for item in pages("tags")}
    for name in tags | {
        release["tag_name"] for release in releases if not release["prerelease"]
    }:
        match = VERSION.fullmatch(name.removeprefix("v"))
        if match and tuple(map(int, match.groups())) > number:
            raise ValueError(
                f"{tag} would downgrade the existing stable version {name}."
            )

    existing = [
        release for release in releases if release["tag_name"] in {version, tag}
    ]
    if any(release["prerelease"] for release in existing):
        raise ValueError(f"A prerelease already uses {tag}. Use a new Cargo version.")
    if any(not release["draft"] for release in existing):
        print(f"{tag} is already published. Skipping release.")
        return False, None, False
    if version in tags or any(release["tag_name"] == version for release in existing):
        raise ValueError(
            f"Noncanonical {version} already exists. Use a new Cargo version."
        )

    # A prior attempt may have created a draft or tag. Resume only for this commit.
    draft = existing[0] if existing else None
    if len(existing) > 1 or (draft and draft["target_commitish"] != sha):
        raise ValueError(
            f"A draft for {tag} already exists for another release. Inspect it before retrying."
        )
    if tag in tags:
        ref = api(f"git/ref/tags/{tag}")["object"]
        if (ref["type"], ref["sha"]) != ("commit", sha):
            raise ValueError(
                f"{tag} already exists and is not a lightweight tag for {sha}."
            )
    return True, draft, tag in tags


def package_files(directory):
    if {item.name for item in directory.iterdir()} - {"SHA256SUMS"} != PACKAGES.keys():
        raise ValueError(
            "The downloaded release artifacts do not match the platform list."
        )
    files = []
    for artifact, names in PACKAGES.items():
        folder = directory / artifact
        if not folder.is_dir() or {item.name for item in folder.iterdir()} != set(
            names
        ):
            raise ValueError(f"Unexpected package files in {artifact}.")
        for name in names:
            path = folder / name
            if not path.is_file() or path.stat().st_size == 0:
                raise ValueError(f"Missing or empty release asset {name}.")
            files.append(path)
    return sorted(files, key=lambda file: file.name)


def sha256(path):
    with path.open("rb") as content:
        return hashlib.file_digest(content, "sha256").hexdigest()


def checksums(files):
    return "".join(f"{sha256(path)}  {path.name}\n" for path in files)


def verify_uploaded(draft_id, files):
    uploaded = {asset["name"]: asset for asset in pages(f"releases/{draft_id}/assets")}
    if set(uploaded) != {path.name for path in files}:
        raise ValueError(
            "The draft release asset list does not match the verified packages."
        )
    for path in files:
        asset = uploaded[path.name]
        if (asset["state"], asset["size"], asset.get("digest")) != (
            "uploaded",
            path.stat().st_size,
            f"sha256:{sha256(path)}",
        ):
            raise ValueError(
                f"GitHub did not confirm the size and SHA-256 for {path.name}."
            )


def publish(directory, version, number, sha):
    files = package_files(directory)
    manifest = directory / "SHA256SUMS"
    if manifest.read_text(encoding="ascii") != checksums(files):
        raise ValueError("Package checksums changed after verification.")
    files.append(manifest)

    eligible, draft, _ = release_state(version, number, sha)
    if not eligible:
        return
    tag = f"v{version}"
    if draft is None:
        gh(
            "release",
            "create",
            tag,
            "--repo",
            REPOSITORY,
            "--draft",
            "--target",
            sha,
            "--title",
            f"AXON {tag}",
            "--generate-notes",
            "--notes",
            "[Installation and updates](https://www.roviumlabs.me/axon/download) · "
            "[Code signing policy](https://www.roviumlabs.me/axon/code-signing-policy)\n\n"
            "Windows Setup is unsigned. The Apple Silicon DMG uses ad-hoc signing without notarization.",
        )
        # The release list may briefly lag behind a successful draft creation.
        for delay in (0, 2, 5, 10):
            if delay:
                time.sleep(delay)
            eligible, draft, _ = release_state(version, number, sha)
            if not eligible:
                raise ValueError(f"{tag} changed during draft creation.")
            if draft is not None:
                break
        else:
            raise ValueError(f"Could not verify the new draft for {tag}.")
    gh("release", "upload", tag, "--repo", REPOSITORY, "--clobber", *map(str, files))
    verify_uploaded(draft["id"], files)

    eligible, current_draft, tagged = release_state(version, number, sha)
    if not eligible or current_draft is None or current_draft["id"] != draft["id"]:
        raise ValueError(f"The draft for {tag} changed during publication.")
    if not tagged:
        api("git/refs", "-X", "POST", "-f", f"ref=refs/tags/{tag}", "-f", f"sha={sha}")
    result = api(
        f"releases/{draft['id']}",
        "-X",
        "PATCH",
        "-F",
        "draft=false",
        "-f",
        "make_latest=true",
    )
    if result["draft"] or result["tag_name"] != tag:
        raise ValueError(f"GitHub did not confirm publication of {tag}.")
    print(result["html_url"])


def is_promotion(event, sha):
    pr = event["pull_request"]
    return (
        event["action"] == "closed"
        and pr["merged"] is True
        and pr["base"]["ref"] == "main"
        and pr["head"]["ref"] == "dev"
        and pr["head"]["repo"]["full_name"] == REPOSITORY
        and pr["merge_commit_sha"] == sha
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("plan")
    for name in ("prepare", "publish"):
        commands.add_parser(name).add_argument("directory", type=Path)
    args = parser.parse_args()
    if args.command == "prepare":
        manifest = checksums(package_files(args.directory))
        (args.directory / "SHA256SUMS").write_text(manifest, encoding="ascii")
        print(manifest, end="")
        return

    if (
        os.getenv("GITHUB_REPOSITORY"),
        os.getenv("GITHUB_REF"),
        os.getenv("GITHUB_EVENT_NAME"),
    ) != (REPOSITORY, "refs/heads/main", "pull_request"):
        raise ValueError(
            "Release decisions require a merged pull request to upstream main."
        )
    sha = os.environ["GITHUB_SHA"]
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_bytes())
    if not is_promotion(event, sha):
        raise ValueError("Expected the exact upstream dev to main merge commit.")
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    if head != sha or not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise ValueError("The release checkout does not match the workflow commit.")
    version, number = cargo_version()
    if args.command == "plan":
        eligible, _, _ = release_state(version, number, sha)
        with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="ascii") as output:
            output.write(f"publish={str(eligible).lower()}\n")
    else:
        publish(args.directory, version, number, sha)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"Release error: {error}")
