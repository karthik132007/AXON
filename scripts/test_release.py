"""Exercise release decisions and publication ordering without GitHub access."""

import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import release


class StableReleaseTest(unittest.TestCase):
    sha = "a" * 40
    version = "0.2.0"
    number = (0, 2, 0)

    def draft(self, **fields):
        return {
            "id": 123,
            "tag_name": "v0.2.0",
            "target_commitish": self.sha,
            "draft": True,
            "prerelease": False,
            **fields,
        }

    def check_release_state(self, releases, tags):
        with patch.object(release, "pages", side_effect=[releases, tags]):
            return release.release_state(self.version, self.number, self.sha)

    def test_only_upstream_dev_merge_can_publish(self):
        head = {"ref": "dev", "repo": {"full_name": release.REPOSITORY}}
        pr = {
            "merged": True,
            "merge_commit_sha": self.sha,
            "head": head,
            "base": {"ref": "main"},
        }
        event = {"action": "closed", "pull_request": pr}
        self.assertTrue(release.is_promotion(event, self.sha))
        for change in (
            {"merged": False},
            {"merge_commit_sha": "b" * 40},
            {"head": dict(head, ref="feature")},
            {"head": dict(head, repo={"full_name": "fork/AXON"})},
            {"base": {"ref": "dev"}},
        ):
            with self.subTest(change=change):
                other = dict(event, pull_request=pr | change)
                self.assertFalse(release.is_promotion(other, self.sha))

    def test_new_version_can_publish(self):
        self.assertEqual(
            self.check_release_state([], [{"name": "v0.1.25"}]), (True, None, False)
        )

    def test_published_version_is_skipped(self):
        self.assertEqual(
            self.check_release_state([self.draft(draft=False)], []),
            (False, None, False),
        )

    def test_prerelease_cannot_claim_the_stable_tag(self):
        with self.assertRaisesRegex(ValueError, "prerelease already uses"):
            self.check_release_state([self.draft(prerelease=True)], [])

    def test_newer_git_tag_blocks_downgrade(self):
        with self.assertRaisesRegex(ValueError, "downgrade"):
            self.check_release_state([], [{"name": "v0.10.0"}])

    def test_newer_github_release_blocks_downgrade(self):
        with self.assertRaisesRegex(ValueError, "downgrade"):
            self.check_release_state([self.draft(tag_name="v0.10.0", draft=False)], [])

    def test_resume_only_the_same_commit(self):
        draft = self.draft()
        tags = [{"name": "v0.2.0"}]
        with patch.object(
            release, "api", return_value={"object": {"type": "commit", "sha": self.sha}}
        ):
            self.assertEqual(
                self.check_release_state([draft], tags), (True, draft, True)
            )
        with (
            patch.object(
                release,
                "api",
                return_value={"object": {"type": "commit", "sha": "b" * 40}},
            ),
            self.assertRaisesRegex(ValueError, "lightweight tag"),
        ):
            self.check_release_state([draft], tags)
        with self.assertRaisesRegex(ValueError, "another release"):
            self.check_release_state([self.draft(target_commitish="b" * 40)], [])

    def make_assets(self, directory):
        for artifact, names in release.PACKAGES.items():
            folder = directory / artifact
            folder.mkdir()
            for name in names:
                (folder / name).write_bytes(name.encode())
        files = release.package_files(directory)
        manifest = directory / "SHA256SUMS"
        manifest.write_text(release.checksums(files), encoding="ascii")
        return [*files, manifest]

    def test_missing_package_blocks_preparation(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            self.make_assets(directory)
            (directory / "axon-linux-x64" / "AXON-linux-x64.AppImage").unlink()
            with self.assertRaisesRegex(ValueError, "Unexpected package files"):
                release.package_files(directory)

    def test_remote_digest_failure_keeps_release_draft(self):
        self.check_publication(invalid_digest=True)

    def test_delayed_draft_visibility_does_not_create_twice(self):
        with patch.object(release.time, "sleep") as sleep:
            self.check_publication(invalid_digest=False, delayed=True)
            sleep.assert_called_once_with(2)

    def test_publication_requires_verified_remote_assets(self):
        self.check_publication(invalid_digest=False)

    def check_publication(self, *, invalid_digest, delayed=False):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            files = self.make_assets(directory)
            assets = [
                {
                    "name": file.name,
                    "state": "uploaded",
                    "size": file.stat().st_size,
                    "digest": f"sha256:{release.sha256(file)}",
                }
                for file in files
            ]
            if invalid_digest:
                assets[0]["digest"] = "sha256:wrong"
            draft = self.draft()
            state = (True, draft, False)
            states = (
                [state, state]
                if invalid_digest
                else [(True, None, False)] * (2 if delayed else 1) + [state, state]
            )
            with (
                patch.object(release, "release_state", side_effect=states),
                patch.object(release, "pages", return_value=assets),
                patch.object(release, "gh") as cli,
                patch.object(
                    release,
                    "api",
                    side_effect=[{}, self.draft(draft=False, html_url="fixture")],
                ) as api,
            ):
                if invalid_digest:
                    with self.assertRaisesRegex(ValueError, "SHA-256"):
                        release.publish(directory, self.version, self.number, self.sha)
                    api.assert_not_called()
                else:
                    release.publish(directory, self.version, self.number, self.sha)
                    create = cli.call_args_list[0].args
                    self.assertEqual(create[:3], ("release", "create", "v0.2.0"))
                    self.assertIn("--draft", create)
                    self.assertEqual(
                        [call.args[0] for call in api.call_args_list],
                        ["git/refs", "releases/123"],
                    )
                self.assertEqual(
                    cli.call_args.args[:3], ("release", "upload", "v0.2.0")
                )


if __name__ == "__main__":
    unittest.main()
