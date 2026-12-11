#!/usr/bin/env python3
"""Watch Showdown's current checkout and run one owned Windows tour demo."""
import argparse
import ctypes as c
import hashlib
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager
from ctypes import wintypes as w
from dataclasses import dataclass, replace
from enum import Enum, auto
from pathlib import Path

POLL_SECONDS = 20
DEBOUNCE_SECONDS = 60
MAX_DEBOUNCE_SECONDS = 300
HELP_TIMEOUT_MS = 2000
GIB = 1024**3
MIN_FREE_RAM_BYTES = 10 * GIB
RAM_STATUS_SECONDS = 60
BUILD_HEARTBEAT_SECONDS = 60
BUILD_LOCK_STALE_SECONDS = 15 * 60


@dataclass(frozen=True)
class Snapshot:
    head: str
    spotlight: str | None


@dataclass(frozen=True)
class WatchState:
    snapshot: Snapshot | None = None
    stable_since: float = 0
    generation: int = 0
    attempted: bool = False
    pending_since: float = 0

    def build_deadline(self):
        return min(self.stable_since + DEBOUNCE_SECONDS, self.pending_since + MAX_DEBOUNCE_SECONDS)


class Action(Enum):
    WAIT = auto()
    BUILD = auto()
    RESTART = auto()


def observe(state, snapshot, now, *, busy=False, has_demo=False, retry_generation=None):
    """A failed read is not an observation; the caller can pass its last good state."""
    previous = state.snapshot
    initial = previous is None
    if initial or snapshot.head != previous.head:
        state = WatchState(
            snapshot=snapshot, stable_since=now, generation=state.generation + 1,
            pending_since=now if initial or state.attempted else state.pending_since,
        )
    else:
        state = replace(state, snapshot=snapshot)
    if busy:
        return state, Action.WAIT
    if not state.attempted:
        if ((initial and not has_demo) or state.generation == retry_generation
                or now >= state.build_deadline()):
            return replace(state, attempted=True), Action.BUILD
    elif has_demo and previous.spotlight != snapshot.spotlight:
        return state, Action.RESTART
    return state, Action.WAIT


class BuildAction(Enum):
    RELAUNCH = auto()
    KEEP_OLD = auto()
    DISCARD = auto()


def build_action(ok, built_generation, current_generation):
    if built_generation != current_generation:
        return BuildAction.DISCARD
    return BuildAction.RELAUNCH if ok else BuildAction.KEEP_OLD


def owns_window(owned_pid, still_running, window_pid):
    return bool(owned_pid and still_running and owned_pid == window_pid)


def spotlight_digest(path):
    try:
        return hashlib.sha256(path.read_bytes()).hexdigest()
    except FileNotFoundError:
        return None


def image_digest(path):
    digest = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


# Win32 structures must match the native layout on both 32- and 64-bit Python.
class StartupInfo(c.Structure):
    _fields_ = [
        ("cb", w.DWORD), ("reserved", w.LPWSTR), ("desktop", w.LPWSTR), ("title", w.LPWSTR),
        *((name, w.DWORD) for name in (
            "x", "y", "width", "height", "cols", "rows", "fill", "flags"
        )),
        ("show", w.WORD), ("reserved_count", w.WORD), ("reserved_data", w.LPVOID),
        ("stdin", w.HANDLE), ("stdout", w.HANDLE), ("stderr", w.HANDLE),
    ]


class ProcessInfo(c.Structure):
    _fields_ = [("process", w.HANDLE), ("thread", w.HANDLE), ("pid", w.DWORD), ("tid", w.DWORD)]


class BasicJobLimits(c.Structure):
    _fields_ = [
        ("process_time", c.c_int64), ("job_time", c.c_int64), ("flags", w.DWORD),
        ("min_working_set", c.c_size_t), ("max_working_set", c.c_size_t),
        ("active_processes", w.DWORD), ("affinity", c.c_size_t),
        ("priority", w.DWORD), ("scheduling", w.DWORD),
    ]


class JobLimits(c.Structure):
    _fields_ = [("basic", BasicJobLimits), ("io_counters", c.c_uint64 * 6),
                ("memory_counters", c.c_size_t * 4)]


class MemoryStatus(c.Structure):
    _fields_ = [("length", w.DWORD), ("load", w.DWORD),
                ("total_phys", c.c_uint64), ("avail_phys", c.c_uint64),
                ("other", c.c_uint64 * 5)]


class ProcessEntry(c.Structure):
    _fields_ = [("size", w.DWORD), ("usage", w.DWORD), ("pid", w.DWORD),
                ("heap", c.c_size_t), ("module", w.DWORD), ("threads", w.DWORD),
                ("parent", w.DWORD), ("priority", w.LONG), ("flags", w.DWORD),
                ("name", w.WCHAR * w.MAX_PATH)]


class Windows:
    def __init__(self):
        kernel = c.WinDLL("kernel32", use_last_error=True)
        user = c.WinDLL("user32", use_last_error=True)
        self.callback = c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
        # ctypes defaults to C int; explicitly declare the pointer-sized APIs.
        def bind(dll, name, result, *args):
            api = getattr(dll, name)
            api.restype, api.argtypes = result, args
            setattr(self, name, api)

        bind(kernel, "CreateMutexW", w.HANDLE, w.LPVOID, w.BOOL, w.LPCWSTR)
        bind(kernel, "ReleaseMutex", w.BOOL, w.HANDLE)
        bind(kernel, "CreateJobObjectW", w.HANDLE, w.LPVOID, w.LPCWSTR)
        bind(kernel, "SetInformationJobObject", w.BOOL, w.HANDLE, c.c_int, w.LPVOID, w.DWORD)
        bind(kernel, "AssignProcessToJobObject", w.BOOL, w.HANDLE, w.HANDLE)
        bind(kernel, "CreateProcessW", w.BOOL, w.LPCWSTR, w.LPWSTR, w.LPVOID, w.LPVOID,
             w.BOOL, w.DWORD, w.LPVOID, w.LPCWSTR, c.POINTER(StartupInfo), c.POINTER(ProcessInfo))
        bind(kernel, "ResumeThread", w.DWORD, w.HANDLE)
        bind(kernel, "WaitForSingleObject", w.DWORD, w.HANDLE, w.DWORD)
        bind(kernel, "GetExitCodeProcess", w.BOOL, w.HANDLE, c.POINTER(w.DWORD))
        bind(kernel, "TerminateProcess", w.BOOL, w.HANDLE, w.UINT)
        bind(kernel, "CloseHandle", w.BOOL, w.HANDLE)
        bind(kernel, "GlobalMemoryStatusEx", w.BOOL, c.POINTER(MemoryStatus))
        bind(kernel, "CreateToolhelp32Snapshot", w.HANDLE, w.DWORD, w.DWORD)
        bind(kernel, "Process32FirstW", w.BOOL, w.HANDLE, c.POINTER(ProcessEntry))
        bind(kernel, "Process32NextW", w.BOOL, w.HANDLE, c.POINTER(ProcessEntry))
        bind(user, "EnumWindows", w.BOOL, self.callback, w.LPARAM)
        bind(user, "IsWindowVisible", w.BOOL, w.HWND)
        bind(user, "GetWindowThreadProcessId", w.DWORD, w.HWND, c.POINTER(w.DWORD))
        bind(user, "PostMessageW", w.BOOL, w.HWND, w.UINT, w.WPARAM, w.LPARAM)

    def available_ram(self):
        status = MemoryStatus(length=c.sizeof(MemoryStatus))
        if not self.GlobalMemoryStatusEx(c.byref(status)):
            raise c.WinError(c.get_last_error())
        return status.avail_phys

    def processes(self):
        snapshot = self.CreateToolhelp32Snapshot(0x2, 0)  # TH32CS_SNAPPROCESS
        if snapshot == c.c_void_p(-1).value:
            raise c.WinError(c.get_last_error())
        try:
            entry = ProcessEntry(size=c.sizeof(ProcessEntry))
            if not self.Process32FirstW(snapshot, c.byref(entry)):
                raise c.WinError(c.get_last_error())  # even we should be in the snapshot
            rows = [(entry.pid, entry.parent, entry.name)]
            while self.Process32NextW(snapshot, c.byref(entry)):
                rows.append((entry.pid, entry.parent, entry.name))
            if c.get_last_error() != 18:  # ERROR_NO_MORE_FILES
                raise c.WinError(c.get_last_error())
            return rows
        finally:
            self.CloseHandle(snapshot)

    @contextmanager
    def build_admission(self):
        # Serialize snapshot-to-spawn across watchers (even in different checkouts).
        # Also serialize the per-checkout lease's inspect/replace/delete operations.
        handle = self.CreateMutexW(None, False, "Global\\ShowdownLiveDemoBuildAdmission")
        if not handle:
            raise c.WinError(c.get_last_error())
        try:
            result = self.WaitForSingleObject(handle, 5000)
            if result == 0x102:  # WAIT_TIMEOUT
                raise OSError("build admission mutex is busy")
            if result not in (0, 0x80):  # WAIT_OBJECT_0 or WAIT_ABANDONED (we own it)
                raise c.WinError(c.get_last_error())
            try:
                yield
            finally:
                self.ReleaseMutex(handle)
        finally:
            self.CloseHandle(handle)

    def lock(self, root):
        key = hashlib.sha256(os.path.normcase(str(root)).encode()).hexdigest()
        c.set_last_error(0)
        handle = self.CreateMutexW(None, False, f"Local\\ShowdownLiveDemo-{key}")
        error = c.get_last_error()
        if not handle:
            raise c.WinError(error)
        if error == 183:  # ERROR_ALREADY_EXISTS
            self.CloseHandle(handle)
            raise OSError("another live-demo watcher already owns this checkout")
        return handle

    def spawn(self, argv, cwd, output, *, low_priority=False):
        import msvcrt

        info = ProcessInfo()
        job = self.CreateJobObjectW(None, None)
        if not job:
            raise c.WinError(c.get_last_error())
        success = False
        try:
            limits = JobLimits()
            limits.basic.flags = 0x2000  # JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            priority = subprocess.BELOW_NORMAL_PRIORITY_CLASS if low_priority else 0
            if priority:
                limits.basic.flags |= 0x20  # JOB_OBJECT_LIMIT_PRIORITY_CLASS, including descendants
                limits.basic.priority = priority
            if not self.SetInformationJobObject(job, 9, c.byref(limits), c.sizeof(limits)):
                raise c.WinError(c.get_last_error())  # JobObjectExtendedLimitInformation
            startup = StartupInfo(cb=c.sizeof(StartupInfo), flags=0x100)  # STARTF_USESTDHANDLES
            # Duplicate just the two redirected handles for inheritance, not the job/mutex.
            with open(os.devnull, "rb") as null, os.fdopen(os.dup(output.fileno()), "wb") as child_out:
                startup.stdin = msvcrt.get_osfhandle(null.fileno())
                startup.stdout = startup.stderr = msvcrt.get_osfhandle(child_out.fileno())
                os.set_handle_inheritable(startup.stdin, True)
                os.set_handle_inheritable(startup.stdout, True)
                flags = subprocess.CREATE_NO_WINDOW | 0x4 | priority  # CREATE_SUSPENDED
                args = [os.fspath(arg) for arg in argv]
                command = c.create_unicode_buffer(subprocess.list2cmdline(args))
                if not self.CreateProcessW(args[0], command, None, None, True, flags,
                                           None, str(cwd), c.byref(startup), c.byref(info)):
                    raise c.WinError(c.get_last_error())
            # Never let the child execute before its whole tree is in our job.
            if not self.AssignProcessToJobObject(job, info.process):
                raise c.WinError(c.get_last_error())
            if self.ResumeThread(info.thread) == 0xFFFFFFFF:
                raise c.WinError(c.get_last_error())
            success = True
            return Child(self, job, info.process, info.pid)
        finally:
            if info.thread:
                self.CloseHandle(info.thread)
            if not success:
                self.CloseHandle(job)
                if info.process:
                    self.TerminateProcess(info.process, 1)
                    self.WaitForSingleObject(info.process, 5000)
                    self.CloseHandle(info.process)

    def request_close(self, child):
        posted = False

        @self.callback
        def visit(hwnd, _):
            nonlocal posted
            pid = w.DWORD()
            self.GetWindowThreadProcessId(hwnd, c.byref(pid))
            if self.IsWindowVisible(hwnd) and pid.value == child.pid:
                if owns_window(child.pid, child.poll() is None, pid.value):
                    posted |= bool(self.PostMessageW(hwnd, 0x0010, 0, 0))  # WM_CLOSE
            return True

        self.EnumWindows(visit, 0)
        return posted


@dataclass
class Child:
    win: Windows
    job: int
    handle: int
    pid: int

    def wait(self, milliseconds):
        result = self.win.WaitForSingleObject(self.handle, milliseconds)
        if result == 0x102:  # WAIT_TIMEOUT
            return None
        if result != 0:  # WAIT_OBJECT_0
            raise c.WinError(c.get_last_error())
        code = w.DWORD()
        if not self.win.GetExitCodeProcess(self.handle, c.byref(code)):
            raise c.WinError(c.get_last_error())
        return code.value

    def poll(self):
        return self.wait(0)

    def dispose(self):
        """Close the job (kills any survivors), and confirm the owned root exited."""
        self.win.CloseHandle(self.job)
        try:
            if self.wait(5000) is None:
                raise OSError(f"owned process {self.pid} did not exit after job close")
        finally:
            self.win.CloseHandle(self.handle)


def say(message):
    print(message, flush=True)


def foreign_build_running(processes, own_pid):
    children = {}
    for pid, parent, _ in processes:
        children.setdefault(parent, []).append(pid)
    owned = {own_pid}
    pending = [own_pid]
    while pending:
        for pid in children.get(pending.pop(), ()):
            if pid not in owned:
                owned.add(pid)
                pending.append(pid)
    return any(pid not in owned and name.lower() in {"cargo.exe", "rustc.exe", "cargo", "rustc"}
               for pid, _, name in processes)


def read_head(root):
    git = shutil.which("git.exe" if os.name == "nt" else "git")
    if not git:
        raise OSError("Git is not on PATH")
    result = subprocess.run(
        [git, "-C", str(root), "rev-parse", "--verify", "HEAD"],
        stdin=subprocess.DEVNULL, capture_output=True, encoding="utf-8", errors="replace", timeout=5,
        creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0,
    )
    if result.returncode:
        raise OSError(result.stderr.strip() or "unable to read Git HEAD")
    return result.stdout.strip()


def write_status(path, sha, failed):
    status = {
        "schema_version": 1,
        "status": "failed" if failed else "ok",
        "sha": sha,
        "message": f"build failed at {sha[:12]}" if failed else "",
    }
    write_json(path, status)


def write_json(path, payload):
    with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent,
                                     prefix=path.name + ".", suffix=".tmp", delete=False) as f:
        temporary = Path(f.name)
        try:
            json.dump(payload, f)
            f.write("\n")
            f.close()
            for attempt in range(4):
                try:
                    temporary.replace(path)
                    return
                except PermissionError:
                    if attempt == 3:
                        raise
                    time.sleep(0.05)
        finally:
            temporary.unlink(missing_ok=True)


def read_build_owner(path):
    try:
        owner = json.loads(path.read_text(encoding="utf-8"))
    except (FileNotFoundError, ValueError):
        return {}
    return owner if isinstance(owner, dict) else {}


def error_summary(path):
    with path.open("rb") as f:
        f.seek(max(0, f.seek(0, os.SEEK_END) - 32768))
        lines = [line.strip()[:350] for line in f.read().decode("utf-8", "replace").splitlines()
                 if line.strip()]
    errors = [line for line in lines if line.startswith(("error:", "error["))]
    return errors[-4:] or lines[-4:]


class Watcher:
    def __init__(self, root, win):
        self.root = root
        self.rust = root / "rust"
        self.exe = self.rust / "target" / "release" / "rokugan-app.exe"
        self.cache = self.rust / "target" / "live-demo"
        self.build_lock_path = self.cache.parent / ".live_demo_build.lock"
        self.build_lock_owner = None
        self.next_heartbeat = 0
        self.target = self.cache / "cargo"
        self.log = self.cache / "build.log"
        self.published = self.cache / "published-image.json"
        self.spotlight = self.rust / "tour-spotlight.json"
        self.status = self.rust / "tour-build-status.json"
        self.win = win
        self.state = WatchState()
        self.stopping = False
        self.demo = None
        self.running_build = None
        self.good_sha = None
        self.head_error = False
        self.spotlight_error = False
        self.deferred_generation = None
        self.deferred_reason = None
        self.last_deferred_notice = 0

    def sample(self, *, busy):
        try:
            head = read_head(self.root)
        except (OSError, subprocess.TimeoutExpired) as exc:
            if not self.head_error:
                say(f"HEAD unavailable; waiting: {exc}")
            self.head_error = True
            return Action.WAIT
        self.head_error = False
        try:
            digest = spotlight_digest(self.spotlight)
        except OSError as exc:
            if not self.spotlight_error:
                say(f"Cannot read spotlight; retaining previous observation: {exc}")
            self.spotlight_error = True
            digest = self.state.snapshot.spotlight if self.state.snapshot else None
        else:
            self.spotlight_error = False
        has_demo = self.demo is not None or self.good_sha is not None
        self.state, action = observe(self.state, Snapshot(head, digest), time.monotonic(),
                                     busy=busy, has_demo=has_demo,
                                     retry_generation=self.deferred_generation)
        return action

    def supports_cached_tour(self):
        # Showdown handles --help before initializing a window. Never probe
        # with --tour, and dispose only the bounded help child's own job.
        try:
            if self.stopping or not self.exe.is_file():
                return False
            with tempfile.TemporaryFile(mode="w+b") as output:
                child = self.win.spawn([self.exe, "--help"], self.root, output)
                try:
                    if child.wait(HELP_TIMEOUT_MS) != 0:
                        return False
                    output.seek(0)
                    return any(line.split()[:1] == [b"--tour"]
                               for line in output.read(16384).splitlines())
                finally:
                    child.dispose()
        except OSError:
            return False

    def launch_cached_demo(self, head):
        """Start an eligible fallback; return True only if it covers HEAD."""
        if not self.supports_cached_tour():
            return False
        # Overlay status describes the last attempt, not the executable on disk.
        # Only a watcher publication bound to these bytes can identify this image.
        try:
            record = json.loads(self.published.read_text(encoding="utf-8"))
            current = (isinstance(record, dict) and record.get("sha") == head
                       and record.get("sha256") == image_digest(self.exe))
        except (OSError, ValueError):
            current = False
        self.good_sha = head if current else None
        self.launch(self.good_sha)
        return current and self.demo is not None

    def set_status(self, sha, *, failed):
        try:
            write_status(self.status, sha, failed)
        except OSError as exc:
            say(f"Cannot update {self.status.name}: {exc}")

    def defer_build(self, reason, message, *, refresh=None):
        now = time.monotonic()
        if (self.deferred_generation != self.state.generation or self.deferred_reason != reason
                or (refresh is not None and now >= self.last_deferred_notice + refresh)):
            say(message)
            self.last_deferred_notice = now
        self.deferred_generation = self.state.generation
        self.deferred_reason = reason
        self.state = replace(self.state, attempted=False)

    def claim_build_lock(self, processes):
        # Caller holds the admission mutex, so another watcher cannot replace
        # a stale lease between inspection and removal.
        path = self.build_lock_path
        path.parent.mkdir(parents=True, exist_ok=True)
        owner = {"pid": os.getpid(), "generation": self.state.generation,
                 "token": os.urandom(16).hex()}
        for _ in range(2):
            try:
                fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
            except FileExistsError:
                try:
                    age = time.time() - path.stat().st_mtime
                except FileNotFoundError:
                    continue
                pid = read_build_owner(path).get("pid")
                known = type(pid) is int and pid > 0
                dead = known and not any(row[0] == pid for row in processes)
                if not dead and age < BUILD_LOCK_STALE_SECONDS:
                    return False
                path.unlink(missing_ok=True)
                label = f"PID {pid}" if known else "owner unknown"
                say(f"reclaimed stale build lock: {label}")
                continue
            try:
                with os.fdopen(fd, "w", encoding="utf-8") as file:
                    json.dump(owner, file)
            except BaseException:
                path.unlink(missing_ok=True)
                raise
            self.build_lock_owner = owner
            self.next_heartbeat = time.monotonic() + BUILD_HEARTBEAT_SECONDS
            return True
        return False

    def maintain_build_lock(self, *, release=False):
        if self.build_lock_owner is None:
            return
        now = time.monotonic()
        if not release and now < self.next_heartbeat:
            return
        self.next_heartbeat = now + BUILD_HEARTBEAT_SECONDS
        try:
            with self.win.build_admission():
                if read_build_owner(self.build_lock_path) != self.build_lock_owner:
                    # An expired/replaced lease belongs to someone else now.
                    self.build_lock_owner = None
                elif release:
                    self.build_lock_path.unlink(missing_ok=True)
                else:
                    stamp = time.time()
                    os.utime(self.build_lock_path, (stamp, stamp))
        except OSError as exc:
            operation = "release" if release else "refresh"
            say(f"cannot {operation} build lock: {exc}")
        finally:
            if release:
                self.build_lock_owner = None

    def start_build(self):
        snapshot = self.state.snapshot
        assert snapshot is not None
        try:
            with self.win.build_admission():
                self.admit_build(snapshot.head)
        except OSError as exc:
            self.defer_build("build-admission", f"skipping build: cannot secure build admission: {exc}")
        finally:
            if self.running_build is None:
                self.maintain_build_lock(release=True)

    def admit_build(self, sha):
        try:
            processes = self.win.processes()
        except OSError as exc:
            self.defer_build("process-probe", f"skipping build: cannot list processes: {exc}")
            return
        if foreign_build_running(processes, os.getpid()):
            self.defer_build("foreign-cargo", "skipping build: another cargo build is running")
            return
        try:
            available = self.win.available_ram()
        except OSError as exc:
            self.defer_build("ram-probe", f"skipping build: cannot check RAM: {exc}")
            return
        if available < MIN_FREE_RAM_BYTES:
            self.defer_build("ram", f"waiting for RAM: {available / GIB:.1f} GB free",
                             refresh=RAM_STATUS_SECONDS)
            return
        if self.stopping:
            return
        if not self.claim_build_lock(processes):
            self.defer_build("build-lock", "skipping build: another watcher holds the build lock")
            return
        self.deferred_generation = None
        say(f"building {sha[:12]} (-j 2, below normal)")
        try:
            cargo = Path.home() / ".cargo" / "bin" / "cargo.exe"
            if not cargo.is_file():
                cargo = shutil.which("cargo.exe")
            if not cargo:
                raise OSError("cargo.exe not found in ~/.cargo/bin or on PATH")
            self.cache.mkdir(parents=True, exist_ok=True)
            with self.log.open("wb") as output:
                build = self.win.spawn(
                    [cargo, "build", "--release", "-p", "rokugan-app", "--locked", "--offline",
                     "-j", "2", "--target-dir", self.target],
                    self.rust, output, low_priority=True,
                )
            self.running_build = (build, sha, self.state.generation)
        except OSError as exc:
            self.report_build_failure(sha, str(exc))

    def report_build_failure(self, sha, reason, summary=()):
        detail = next(iter(summary), "")
        line = f"build failed: {reason}; {detail}" if detail else f"build failed: {reason}"
        say(line.splitlines()[0][:240])
        self.set_status(sha, failed=True)

    def stop_demo(self):
        child, self.demo = self.demo, None
        if child is None:
            return
        try:
            deadline = time.monotonic() + 8
            posted = False
            while child.poll() is None and time.monotonic() < deadline:
                if not posted:
                    posted = self.win.request_close(child)
                if child.wait(200) is not None:
                    break
            if child.poll() is None:
                say(f"Demo PID {child.pid} did not close in time; terminating its job")
        finally:
            child.dispose()

    def launch(self, sha):
        if self.stopping:
            return
        try:
            with open(os.devnull, "wb") as output:
                self.demo = self.win.spawn([self.exe, "--tour"], self.root, output)
        except OSError as exc:
            say(f"Cannot launch demo: {exc}")
            return
        identity = sha[:12] if sha else "cached image, commit unverified"
        say(f"launched tour ({identity}) as PID {self.demo.pid}")

    def publish(self, sha):
        # Windows locks the loaded image. Cargo builds elsewhere; stage a complete
        # replacement before asking the current demo to close, then switch paths.
        staged = None
        try:
            try:
                self.exe.parent.mkdir(parents=True, exist_ok=True)
                with tempfile.NamedTemporaryFile(dir=self.exe.parent, prefix=".live-demo-",
                                                 suffix=".tmp", delete=False) as f:
                    staged = Path(f.name)
                shutil.copyfile(self.target / "release" / self.exe.name, staged)
                fingerprint = image_digest(staged)
            except OSError as exc:
                say(f"Cannot stage {sha[:12]}; leaving the current demo alone: {exc}")
                return
            if self.stopping:
                return
            self.stop_demo()  # on an unconfirmed exit, propagate the error instead of launching
            if self.stopping:
                return
            try:
                staged.replace(self.exe)
            except OSError as exc:
                # For example, a manually launched tour may hold the image open.
                # Do not adopt it, kill it, or start a second copy of its image.
                self.good_sha = None
                say(f"Cannot publish {sha[:12]} as {self.exe.name}: {exc}")
                return
            self.good_sha = sha
            try:
                write_json(self.published, {"sha": sha, "sha256": fingerprint})
            except OSError as exc:
                say(f"Cannot record published image: {exc}")
            self.set_status(sha, failed=False)
            self.launch(sha)
        finally:
            if staged is not None:
                try:
                    staged.unlink(missing_ok=True)
                except OSError as exc:
                    say(f"Cannot remove staged temporary image {staged.name}: {exc}")

    def finish_build(self):
        child, sha, generation = self.running_build
        code = child.poll()
        if code is None:
            self.maintain_build_lock()
            return False
        self.running_build = None
        try:
            self.complete_build(child, sha, generation, code)
        finally:
            self.maintain_build_lock(release=True)
        return True

    def complete_build(self, child, sha, generation, code):
        child.dispose()
        self.sample(busy=True)  # verify again before attributing/promoting a result
        if self.stopping:
            return
        current = None if self.head_error else self.state.generation
        action = build_action(code == 0, generation, current)
        if action is BuildAction.DISCARD:
            say(f"Discarding build of {sha[:12]}: HEAD changed or could not be verified")
            if self.head_error and generation == self.state.generation:
                now = time.monotonic()
                self.state = replace(self.state, stable_since=now, pending_since=now, attempted=False)
        elif action is BuildAction.KEEP_OLD:
            try:
                summary = error_summary(self.log)
            except OSError:
                summary = []
            self.report_build_failure(sha, f"cargo exit {code}", summary)
        else:
            self.publish(sha)

    def run(self):
        next_poll = 0
        waiting = False
        say("watching Git HEAD and tour-spotlight.json")
        try:
            while not self.stopping:
                if self.running_build and self.finish_build():
                    next_poll = time.monotonic() + POLL_SECONDS
                now = time.monotonic()
                if now >= next_poll and not self.stopping:
                    initial = self.state.snapshot is None
                    action = self.sample(busy=self.running_build is not None)
                    next_poll = time.monotonic() + POLL_SECONDS
                    if self.stopping:
                        break
                    if action is Action.BUILD:
                        snapshot = self.state.snapshot
                        assert snapshot is not None
                        current = initial and self.launch_cached_demo(snapshot.head)
                        if not current and not self.stopping:
                            self.start_build()
                    elif action is Action.RESTART:
                        self.stop_demo()
                        self.launch(self.good_sha)
                settling = (self.state.snapshot is not None and not self.state.attempted
                            and self.deferred_generation != self.state.generation
                            and not self.head_error and self.running_build is None)
                if settling:
                    next_poll = min(next_poll, self.state.build_deadline())
                    if not waiting:
                        say("waiting for commits to settle")
                waiting = settling
                time.sleep(0.2)
        finally:
            try:
                if self.running_build:
                    self.running_build[0].dispose()
            finally:
                try:
                    self.maintain_build_lock(release=True)
                finally:
                    self.stop_demo()


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--once", action="store_true", help="sample once, print plan, do not build or launch")
    args = parser.parse_args(argv)
    root = Path(__file__).resolve().parents[2]
    if not (root / ".git").exists():
        parser.error(f"expected a Git checkout at {root}")
    try:
        if args.once:
            head = read_head(root)
            digest = spotlight_digest(root / "rust" / "tour-spotlight.json")
            _, action = observe(WatchState(), Snapshot(head, digest), time.monotonic())
            say(f"HEAD {head}; spotlight {digest or 'missing'}; {action.name.lower()} "
                "(startup plan; dry poll, no cache probe)")
            return 0
        if os.name != "nt":
            parser.error("the live watcher requires Windows; --once is read-only and portable")
        win = Windows()
        lock = win.lock(root)
        watcher = Watcher(root, win)
        previous = signal.signal(signal.SIGINT, lambda *_: setattr(watcher, "stopping", True))
        try:
            watcher.run()
        finally:
            signal.signal(signal.SIGINT, previous)
            win.CloseHandle(lock)
        return 0
    except (OSError, subprocess.TimeoutExpired) as exc:
        print(f"live_demo: {exc}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        return 130


if __name__ == "__main__":
    sys.exit(main())
