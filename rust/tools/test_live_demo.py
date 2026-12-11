"""CPU-only policy tests; no child process launches or native windows."""
import io
import json
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import Mock

import live_demo as demo


class WatchPolicyTests(unittest.TestCase):
    def test_initial_head_waits_for_full_debounce_then_builds_once(self):
        state = demo.WatchState()
        snapshot = demo.Snapshot("a", "spotlight-1")
        for now in (0, 20, 40, 59.9):
            state, action = demo.observe(state, snapshot, now)
            self.assertIs(action, demo.Action.WAIT)
        state, action = demo.observe(state, snapshot, 60)
        self.assertIs(action, demo.Action.BUILD)
        _, action = demo.observe(state, snapshot, 80)
        self.assertIs(action, demo.Action.WAIT)

    def test_commit_burst_restarts_timer_even_when_sha_returns_to_original(self):
        state = demo.WatchState()
        for now, sha in ((0, "a"), (20, "b"), (40, "a"), (60, "c"), (100, "c")):
            state, action = demo.observe(state, demo.Snapshot(sha, None), now)
            self.assertIs(action, demo.Action.WAIT)
        final, action = demo.observe(state, demo.Snapshot("c", None), 120)
        self.assertIs(action, demo.Action.BUILD)
        self.assertEqual(final.generation, 4)

    def test_spotlight_only_restarts_last_good_without_build(self):
        state, _ = demo.observe(demo.WatchState(), demo.Snapshot("a", None), 0)
        state, _ = demo.observe(state, demo.Snapshot("a", None), 60)
        for now, digest in ((80, "new"), (100, "changed"), (120, None)):
            state, action = demo.observe(state, demo.Snapshot("a", digest), now, has_demo=True)
            self.assertIs(action, demo.Action.RESTART)
        _, action = demo.observe(state, demo.Snapshot("a", None), 140, has_demo=True)
        self.assertIs(action, demo.Action.WAIT)

    def test_spotlight_coalesces_with_pending_head_without_resetting_debounce(self):
        state, _ = demo.observe(demo.WatchState(), demo.Snapshot("a", None), 0)
        state, action = demo.observe(state, demo.Snapshot("a", "new"), 59, has_demo=True)
        self.assertIs(action, demo.Action.WAIT)
        _, action = demo.observe(state, demo.Snapshot("a", "newer"), 60, has_demo=True)
        self.assertIs(action, demo.Action.BUILD)

    def test_busy_poll_does_not_claim_ready_next_build_or_schedule_restart(self):
        state, _ = demo.observe(demo.WatchState(), demo.Snapshot("a", None), 0)
        state, _ = demo.observe(state, demo.Snapshot("a", None), 60)
        state, action = demo.observe(state, demo.Snapshot("a", "new"), 61, busy=True, has_demo=True)
        self.assertIs(action, demo.Action.WAIT)
        state, _ = demo.observe(state, demo.Snapshot("b", None), 80, busy=True)
        state, action = demo.observe(state, demo.Snapshot("b", None), 145, busy=True)
        self.assertIs(action, demo.Action.WAIT)
        _, action = demo.observe(state, demo.Snapshot("b", None), 146)
        self.assertIs(action, demo.Action.BUILD)

    def test_spotlight_without_known_good_executable_does_not_launch(self):
        state, _ = demo.observe(demo.WatchState(), demo.Snapshot("a", None), 0)
        state, _ = demo.observe(state, demo.Snapshot("a", None), 60)
        _, action = demo.observe(state, demo.Snapshot("a", "changed"), 80)
        self.assertIs(action, demo.Action.WAIT)


class BuildAndOwnershipTests(unittest.TestCase):
    def test_success_relaunches_failure_keeps_old_and_stale_build_is_discarded(self):
        self.assertIs(demo.build_action(True, 3, 3), demo.BuildAction.RELAUNCH)
        self.assertIs(demo.build_action(False, 3, 3), demo.BuildAction.KEEP_OLD)
        for ok in (True, False):
            self.assertIs(demo.build_action(ok, 3, 4), demo.BuildAction.DISCARD)
            self.assertIs(demo.build_action(ok, 3, None), demo.BuildAction.DISCARD)

    def test_only_the_live_owned_pid_is_eligible_for_window_close(self):
        self.assertTrue(demo.owns_window(123, True, 123))
        self.assertFalse(demo.owns_window(123, True, 456))
        self.assertFalse(demo.owns_window(123, False, 123))
        self.assertFalse(demo.owns_window(None, False, 123))
        self.assertFalse(demo.owns_window(0, True, 0))

    def test_spotlight_compares_bytes_not_timestamps_and_handles_delete(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "spotlight.json"
            self.assertIsNone(demo.spotlight_digest(path))
            path.write_bytes(b'{"note":"one"}')
            first = demo.spotlight_digest(path)
            self.assertEqual(demo.spotlight_digest(path), first)
            path.write_bytes(b'{"note":"two"}')
            self.assertNotEqual(demo.spotlight_digest(path), first)
            path.unlink()
            self.assertIsNone(demo.spotlight_digest(path))


class WatcherRoutingTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.watcher = demo.Watcher(Path(tmp.name), None)
        self.watcher.rust.mkdir()
        self.watcher.exe.parent.mkdir(parents=True)
        self.watcher.exe.write_bytes(b"old image")
        self.watcher.stop_demo = Mock()
        self.watcher.launch = Mock()
        self.watcher.sample = Mock()
        self.watcher.state = demo.WatchState(generation=1)
        self.sha = "1234567890abcdef1234567890abcdef12345678"

    def complete(self, code):
        build = Mock()
        build.poll.return_value = code
        self.watcher.running_build = (build, self.sha, 1)
        with redirect_stdout(io.StringIO()) as out:
            self.assertTrue(self.watcher.finish_build())
        build.dispose.assert_called_once_with()
        return out.getvalue()

    def test_failed_build_preserves_image_and_owned_demo_and_writes_failed_status(self):
        self.watcher.demo = object()
        old_demo = self.watcher.demo
        out = self.complete(101)
        self.assertIn("build failed at 1234567890ab", out)
        self.assertIs(self.watcher.demo, old_demo)
        self.watcher.stop_demo.assert_not_called()
        self.watcher.launch.assert_not_called()
        self.assertEqual(self.watcher.exe.read_bytes(), b"old image")
        self.assertEqual(json.loads(self.watcher.status.read_bytes()), {
            "schema_version": 1, "status": "failed", "sha": self.sha,
            "message": "build failed at 1234567890ab",
        })

    def test_success_promotes_only_after_stop_then_clears_failed_status(self):
        staged_exe = self.watcher.target / "release" / self.watcher.exe.name
        staged_exe.parent.mkdir(parents=True)
        staged_exe.write_bytes(b"new image")
        self.complete(101)
        self.watcher.stop_demo.side_effect = lambda: self.assertEqual(self.watcher.exe.read_bytes(), b"old image")
        self.watcher.launch.side_effect = lambda _: self.assertEqual(self.watcher.exe.read_bytes(), b"new image")
        self.complete(0)
        self.watcher.stop_demo.assert_called_once_with()
        self.watcher.launch.assert_called_once_with(self.sha)
        self.assertEqual(json.loads(self.watcher.status.read_bytes()), {
            "schema_version": 1, "status": "ok", "sha": self.sha, "message": "",
        })

    def test_success_without_staged_image_leaves_old_demo_alone(self):
        self.assertIn("Cannot stage", self.complete(0))
        self.watcher.stop_demo.assert_not_called()
        self.watcher.launch.assert_not_called()
        self.assertEqual(self.watcher.exe.read_bytes(), b"old image")


if __name__ == "__main__":
    unittest.main()
