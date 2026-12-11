"""CPU-only policy tests; no child process launches or native windows."""
import io
import json
import os
import tempfile
import unittest
from contextlib import nullcontext, redirect_stdout
from pathlib import Path
from unittest.mock import Mock, patch

import live_demo as demo


class WatchPolicyTests(unittest.TestCase):
    def test_startup_with_no_demo_builds_on_first_observation_only(self):
        snapshot = demo.Snapshot("a", "spotlight-1")
        state, action = demo.observe(demo.WatchState(), snapshot, 0)
        self.assertIs(action, demo.Action.BUILD)
        for now in (20, 40, 60, 80):
            state, action = demo.observe(state, snapshot, now)
            self.assertIs(action, demo.Action.WAIT)

    def test_existing_demo_waits_for_normal_settle_period(self):
        state = demo.WatchState()
        snapshot = demo.Snapshot("a", "spotlight-1")
        for now in (0, 20, 40, 59.9):
            state, action = demo.observe(state, snapshot, now, has_demo=True)
            self.assertIs(action, demo.Action.WAIT)
        _, action = demo.observe(state, snapshot, 60, has_demo=True)
        self.assertIs(action, demo.Action.BUILD)

    def test_commit_burst_restarts_timer_even_when_sha_returns_to_original(self):
        state = demo.WatchState()
        for now, sha in ((0, "a"), (20, "b"), (40, "a"), (60, "c"), (100, "c")):
            state, action = demo.observe(state, demo.Snapshot(sha, None), now, has_demo=True)
            self.assertIs(action, demo.Action.WAIT)
        final, action = demo.observe(state, demo.Snapshot("c", None), 120)
        self.assertIs(action, demo.Action.BUILD)
        self.assertEqual(final.generation, 4)

    def test_head_changing_at_299_and_300_seconds_cannot_extend_pending_cap(self):
        state, _ = demo.observe(demo.WatchState(), demo.Snapshot("startup", None), 0)
        first_pending = 20
        for elapsed in (0, 59, 118, 177, 236, 295, 299):
            state, action = demo.observe(state, demo.Snapshot(str(elapsed), None),
                                         first_pending + elapsed, has_demo=True)
            self.assertIs(action, demo.Action.WAIT, elapsed)
        state, action = demo.observe(state, demo.Snapshot("at-cap", None), 320, has_demo=True)
        self.assertIs(action, demo.Action.BUILD)
        self.assertEqual(state.snapshot.head, "at-cap")
        _, action = demo.observe(state, demo.Snapshot("next-burst", None), 321, has_demo=True)
        self.assertIs(action, demo.Action.WAIT)

    def test_spotlight_only_restarts_last_good_without_build(self):
        state, _ = demo.observe(demo.WatchState(), demo.Snapshot("a", None), 0)
        state, _ = demo.observe(state, demo.Snapshot("a", None), 60)
        for now, digest in ((80, "new"), (100, "changed"), (120, None)):
            state, action = demo.observe(state, demo.Snapshot("a", digest), now, has_demo=True)
            self.assertIs(action, demo.Action.RESTART)
        _, action = demo.observe(state, demo.Snapshot("a", None), 140, has_demo=True)
        self.assertIs(action, demo.Action.WAIT)

    def test_spotlight_coalesces_with_pending_head_without_resetting_debounce(self):
        state, _ = demo.observe(demo.WatchState(), demo.Snapshot("a", None), 0, has_demo=True)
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


class WatcherLoopTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.win = Mock()
        self.win.available_ram.return_value = 16 * 1024**3
        self.win.processes.return_value = []
        self.win.build_admission.side_effect = nullcontext
        self.watcher = demo.Watcher(Path(tmp.name), self.win)
        self.lock_path = self.watcher.rust / "target" / ".live_demo_build.lock"
        self.watcher.exe.parent.mkdir(parents=True)
        self.now = 0
        self.head = self.sha = "1234567890abcdef1234567890abcdef12345678"
        self.help = b""
        self.help_code = 0
        self.build_code = None
        self.build_log = b""
        self.launched_spotlights = []
        self.events = []
        self.win.spawn.side_effect = self.spawn
        self.win.request_close.side_effect = self.close_demo

    def spawn(self, argv, cwd, output, *, low_priority=False):
        if argv[1] == "build":
            self.assertTrue(low_priority)
            self.assertEqual(argv[argv.index("-j") + 1], "2")
            snapshot = self.watcher.state.snapshot
            assert snapshot is not None
            self.events.append(("build", self.now, snapshot.head))
            output.write(self.build_log)
            child = Mock()
            child.poll.side_effect = lambda: self.build_code
            return child
        self.assertEqual(argv[0], self.watcher.exe)
        self.assertFalse(low_priority)
        child = Mock(pid=99)
        if argv[1:] == ["--help"]:
            self.events.append(("help", self.now))
            output.write(self.help)
            output.flush()
            child.wait.return_value = self.help_code
            self.help_child = child
        else:
            self.assertEqual(argv[1:], ["--tour"])
            self.events.append(("tour", self.now))
            spotlight = self.watcher.spotlight
            self.launched_spotlights.append(spotlight.read_bytes() if spotlight.is_file() else None)
            child.poll.return_value = None
        return child

    def close_demo(self, child):
        self.events.append(("close", self.now, child))
        child.wait.return_value = child.poll.return_value = 0
        return True

    def run_until(self, end, update=lambda: None):
        def sleep(_):
            self.now += 1
            update()
            self.watcher.stopping = self.now >= end

        with (patch.object(demo.time, "monotonic", lambda: self.now),
              patch.object(demo.time, "sleep", sleep),
              patch.object(demo, "read_head", lambda _: self.head),
              patch.object(demo.shutil, "which", return_value="cargo.exe"),
              redirect_stdout(io.StringIO()) as out,
              patch.object(out, "flush", wraps=out.flush) as flush):
            self.watcher.run()
        lines = out.getvalue().splitlines()
        self.assertEqual(flush.call_count, len(lines))
        return lines

    def test_pending_churn_logs_waiting_once_and_polls_at_deadline_between_regular_polls(self):
        self.build_code = 101

        def churn():
            if self.now >= 2:
                self.head = f"{self.now:040x}"
                self.build_code = None

        with patch.object(demo, "POLL_SECONDS", 23):
            lines = self.run_until(326, churn)
        # The first post-build poll is at 24; the next build cannot wait until 346.
        self.assertEqual(self.events, [("build", 0, self.sha), ("build", 324, f"{324:040x}")])
        self.assertEqual(lines.count("waiting for commits to settle"), 1)

    def test_cold_startup_builds_at_first_poll_without_waiting(self):
        lines = self.run_until(1)
        self.assertEqual(self.events, [("build", 0, self.sha)])
        self.assertTrue(lines[0].startswith("watching"))
        self.assertTrue(lines[1].startswith(f"building {self.sha[:12]}"))

    def test_ram_gate_retries_next_poll_and_refreshes_status_at_most_once_per_minute(self):
        gib = 1024**3
        self.win.available_ram.side_effect = lambda: (5 if self.now < 60 else 7 if self.now < 80 else 8) * gib
        with patch.object(demo, "MIN_FREE_RAM_BYTES", 8 * gib):
            lines = self.run_until(81)
        self.assertEqual(self.events, [("build", 80, self.sha)])
        self.assertEqual(lines, ["watching Git HEAD and tour-spotlight.json",
                                "waiting for RAM: 5.0 GB free", "waiting for RAM: 7.0 GB free",
                                f"building {self.sha[:12]} (-j 2, below normal)"])

    def test_foreign_compilers_skip_each_cycle_but_own_tree_does_not(self):
        me = os.getpid()
        own = [(me + 2, me + 1, "rustc.exe"), (me + 1, me, "cargo.exe"), (me, 0, "rustc.exe")]

        def processes():
            foreign = ([(me + 3, 0, "RUSTC.EXE")] if self.now < 20 else
                       [(me + 4, 0, "CARGO.EXE")] if self.now < 40 else [])
            return own + foreign + [(me + 5, 0, "cargo-helper.exe")]

        self.win.processes.side_effect = processes
        lines = self.run_until(41)
        self.assertEqual(self.events, [("build", 40, self.sha)])
        self.assertEqual(self.win.processes.call_count, 3)
        self.assertEqual(lines, ["watching Git HEAD and tour-spotlight.json",
                                "skipping build: another cargo build is running",
                                f"building {self.sha[:12]} (-j 2, below normal)"])

    def test_failed_process_probe_does_not_start_cargo(self):
        self.win.processes.side_effect = OSError("snapshot failed")
        lines = self.run_until(41)
        self.assertEqual(self.events, [])
        self.assertEqual(self.win.processes.call_count, 3)
        self.assertEqual(lines, ["watching Git HEAD and tour-spotlight.json",
                                "skipping build: cannot list processes: snapshot failed"])

    def test_build_lock_serializes_two_watchers_through_build_completion(self):
        claim = demo.WatchState(snapshot=demo.Snapshot(self.sha, None), generation=1, attempted=True)
        self.watcher.state = claim
        other = demo.Watcher(self.watcher.root, self.win)
        other.state = demo.replace(claim, generation=2)
        pid = os.getpid()
        other_pid = pid + 1
        self.win.processes.return_value = [(pid, 0, "python.exe"), (other_pid, 0, "python.exe")]
        with redirect_stdout(io.StringIO()) as out:
            self.watcher.start_build()
            with patch.object(demo.os, "getpid", return_value=other_pid):
                other.start_build()
            self.assertEqual(len(self.events), 1)
            payload = json.loads(self.lock_path.read_bytes())
            self.assertEqual((payload["pid"], payload["generation"]), (pid, 1))
            self.build_code = 101
            with patch.object(self.watcher, "sample"):
                self.assertTrue(self.watcher.finish_build())
            self.assertFalse(self.lock_path.exists())
            with patch.object(demo.os, "getpid", return_value=other_pid):
                other.start_build()
            self.assertEqual(len(self.events), 2)
            payload = json.loads(self.lock_path.read_bytes())
            self.assertEqual((payload["pid"], payload["generation"]), (other_pid, 2))
            with patch.object(other, "sample"):
                self.assertTrue(other.finish_build())
        self.assertIn("skipping build: another watcher holds the build lock", out.getvalue().splitlines())
        self.assertFalse(self.lock_path.exists())

    def test_reclaims_dead_owner_and_expired_live_owner(self):
        pid = os.getpid() + 1
        for age, owners in ((0, []), (901, [(pid, 0, "python.exe")])):
            with self.subTest(age=age, owners=owners):
                epoch = 1_700_000_000
                self.lock_path.write_text(json.dumps({"pid": pid, "generation": 5}), encoding="utf-8")
                os.utime(self.lock_path, (epoch - age, epoch - age))
                self.win.processes.return_value = owners
                self.watcher = demo.Watcher(self.watcher.root, self.win)
                self.now = 0
                self.events.clear()
                with patch.object(demo.time, "time", lambda: epoch + self.now):
                    lines = self.run_until(1)
                self.assertEqual(self.events, [("build", 0, self.sha)])
                self.assertEqual(lines, ["watching Git HEAD and tour-spotlight.json",
                                         f"reclaimed stale build lock: PID {pid}",
                                         f"building {self.sha[:12]} (-j 2, below normal)"])
                self.assertFalse(self.lock_path.exists())

    def test_lock_heartbeat_refreshes_while_build_runs_and_cleanup_releases_it(self):
        epoch = 1_700_000_000
        observed = []

        def update():
            if self.now == 1 and self.lock_path.exists():
                os.utime(self.lock_path, (epoch, epoch))
            if self.now in (60, 61):
                observed.append(self.lock_path.stat().st_mtime if self.lock_path.exists() else None)

        with patch.object(demo.time, "time", lambda: epoch + self.now):
            self.run_until(62, update)
        self.assertEqual(observed, [epoch, epoch + 60])
        self.assertFalse(self.lock_path.exists())

    def test_lock_is_released_when_spawn_raises(self):
        observed = []

        def fail_spawn(*args, **kwargs):
            observed.append(self.lock_path.exists())
            raise OSError("cannot spawn")

        self.win.spawn.side_effect = fail_spawn
        lines = self.run_until(1)
        self.assertEqual(observed, [True])
        self.assertFalse(self.lock_path.exists())
        self.assertIn("build failed: cannot spawn", lines)

    def test_cleanup_cannot_remove_replacement_lease(self):
        replacement = b'{"pid": 2, "generation": 42, "token": "replacement"}'
        def replace_lease():
            self.assertTrue(self.lock_path.exists())
            self.lock_path.write_bytes(replacement)

        self.run_until(1, replace_lease)
        self.assertEqual(self.lock_path.read_bytes(), replacement)

    def test_old_exe_with_tour_related_help_but_no_tour_flag_is_not_launched(self):
        self.watcher.exe.write_bytes(b"pre-tour image")
        self.help = b"  --tour-audio  not the standalone flag\n"
        lines = self.run_until(1)
        self.assertEqual(self.events, [("help", 0), ("build", 0, self.sha)])
        self.help_child.dispose.assert_called_once_with()
        self.assertFalse(any(line.startswith("launched") for line in lines))

    def test_help_timeout_disposes_probe_and_does_not_launch(self):
        self.watcher.exe.write_bytes(b"unknown image")
        self.help = b"  --tour  start showcase\n"
        self.help_code = None
        self.run_until(1)
        self.assertEqual(self.events, [("help", 0), ("build", 0, self.sha)])
        self.help_child.wait.assert_called_once()
        self.assertLessEqual(self.help_child.wait.call_args.args[0], 5000)
        self.help_child.dispose.assert_called_once_with()

    def seed_published_image(self):
        prior = demo.Watcher(self.watcher.root, None)
        staged = prior.target / "release" / prior.exe.name
        staged.parent.mkdir(parents=True)
        staged.write_bytes(b"right tour")
        prior.launch = Mock()
        prior.publish(self.sha)
        self.help = b"  --tour  start showcase\n"

    def test_verified_current_cached_image_needs_no_rebuild(self):
        self.seed_published_image()
        lines = self.run_until(1)
        self.assertEqual([event[0] for event in self.events], ["help", "tour", "close"])
        self.assertIn(self.sha[:12], lines[1])

    def test_same_mtime_and_ok_status_do_not_relabel_a_replaced_image_as_current(self):
        self.seed_published_image()
        stat = self.watcher.exe.stat()
        self.watcher.exe.write_bytes(b"other tour")
        os.utime(self.watcher.exe, ns=(stat.st_atime_ns, stat.st_mtime_ns))
        self.assertEqual(self.watcher.exe.stat().st_mtime_ns, stat.st_mtime_ns)
        status_before = self.watcher.status.read_bytes()
        lines = self.run_until(1)
        self.assertEqual([event[0] for event in self.events], ["help", "tour", "build", "close"])
        self.assertIn("commit unverified", lines[1])
        self.assertEqual(self.watcher.status.read_bytes(), status_before)

    def test_tour_capable_cached_exe_launches_before_build_and_survives_failure(self):
        self.watcher.exe.write_bytes(b"older tour image")
        self.help = b"  --tour  start showcase\n"
        self.build_code = 101
        self.build_log = b"error[E0000]: example failure\n  unwanted second line\n"
        lines = self.run_until(101)
        self.assertEqual(self.events[:3], [("help", 0), ("tour", 0), ("build", 0, self.sha)])
        # The only close is teardown, never completion of the failed build.
        self.assertEqual([(event[0], event[1]) for event in self.events[3:]], [("close", 101)])
        self.assertEqual(self.watcher.exe.read_bytes(), b"older tour image")
        self.assertEqual(json.loads(self.watcher.status.read_bytes())["sha"], self.sha)
        self.assertEqual(json.loads(self.watcher.status.read_bytes())["status"], "failed")
        self.assertEqual(len(lines), 4)
        self.assertIn("cached", lines[1])
        self.assertNotIn(self.sha[:12], lines[1])
        self.assertEqual(lines[3], "build failed: cargo exit 101; error[E0000]: example failure")

    def test_head_change_during_build_discards_result_and_keeps_pending_deadline(self):
        self.watcher.exe.write_bytes(b"older tour image")
        self.help = b"  --tour  start showcase\n"
        newer_head = "a" * 40

        def update():
            if self.now == 20:
                self.head = newer_head
            elif self.now == 30:
                self.build_code = 0
            elif self.now == 31:
                self.build_code = None

        lines = self.run_until(81, update)
        self.assertEqual([event[:2] for event in self.events],
                         [("help", 0), ("tour", 0), ("build", 0), ("build", 80), ("close", 81)])
        self.assertEqual(self.events[3][2], newer_head)
        self.assertIn(f"Discarding build of {self.sha[:12]}", lines[3])
        self.assertEqual(self.watcher.exe.read_bytes(), b"older tour image")
        self.assertFalse(self.watcher.status.exists())

    def test_spotlight_updates_during_build_are_picked_up_without_an_extra_restart(self):
        self.watcher.spotlight.write_bytes(b"first")
        staged = self.watcher.target / "release" / self.watcher.exe.name
        staged.parent.mkdir(parents=True)
        staged.write_bytes(b"new image")

        def update():
            if self.now == 20:
                self.watcher.spotlight.write_bytes(b"mid-build")
            elif self.now == 21:
                self.watcher.spotlight.write_bytes(b"latest")
                self.build_code = 0

        self.run_until(65, update)
        self.assertEqual([event[:2] for event in self.events],
                         [("build", 0), ("tour", 21), ("close", 65)])
        self.assertEqual(self.launched_spotlights, [b"latest"])
        self.assertEqual(self.watcher.exe.read_bytes(), b"new image")

    def test_once_does_not_construct_a_watcher_or_modify_the_checkout(self):
        root = self.watcher.root
        (root / ".git").mkdir()
        before = set(root.rglob("*"))
        with (patch.object(demo, "__file__", str(root / "rust" / "tools" / "live_demo.py")),
              patch.object(demo, "read_head", return_value=self.sha),
              patch.object(demo, "Windows") as win,
              patch.object(demo, "Watcher") as watcher,
              redirect_stdout(io.StringIO()) as out):
            self.assertEqual(demo.main(["--once"]), 0)
        win.assert_not_called()
        watcher.assert_not_called()
        self.assertEqual(set(root.rglob("*")), before)
        self.assertIn(f"HEAD {self.sha}; spotlight missing; build", out.getvalue())
        self.assertIn("dry poll", out.getvalue())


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
        self.assertIn("build failed: cargo exit 101", out)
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
