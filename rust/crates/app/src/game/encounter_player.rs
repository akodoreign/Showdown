//! In-process Windows playback for a local, optional pre-bout MP4. No player
//! executable, file association, URL handler, game renderer or sim dependency.
use std::path::{Component, Path, PathBuf};
use winit::window::Window;

fn movie_path(root: &Path, relative: &str) -> Option<PathBuf> {
    let rel = Path::new(relative);
    if rel.extension()?.to_str()? != "mp4"
        || !rel.components().all(|c| matches!(c, Component::Normal(_)))
        || relative.contains([':', '\\', '\0'])
    {
        return None;
    }
    let root = root.canonicalize().ok()?;
    #[cfg(windows)]
    if !matches!(root.components().next(), Some(Component::Prefix(p))
        if matches!(p.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)))
    {
        return None;
    }
    let path = root.join(rel).canonicalize().ok()?;
    (path.starts_with(root) && path.is_file()).then_some(path)
}

pub(super) struct EncounterPlayer {
    #[cfg(windows)]
    native: windows::Player,
}

impl EncounterPlayer {
    pub(super) fn open(window: &Window, root: &Path, relative: &str, volume: f32) -> Option<Self> {
        let path = movie_path(root, relative)?;
        #[cfg(windows)]
        {
            match windows::Player::open(window, &path, volume) {
                Ok(native) => Some(Self { native }),
                Err(reason) => {
                    eprintln!("app: encounter movie {relative} skipped ({reason})");
                    None
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (window, path, volume);
            None
        }
    }

    /// True means the host should keep withholding simulation and presentation.
    pub(super) fn update(&mut self) -> bool {
        #[cfg(windows)]
        return self.native.update();
        #[cfg(not(windows))]
        false
    }
}

#[cfg(windows)]
mod windows {
    // Narrow FFI from the Windows SDK mfplay.h, combaseapi.h and winuser.h.
    // The module, COM initialization and child HWND outlive the player. MFPlay
    // owns the codecs, audio clock and video rendering, not the wgpu game loop.
    use std::{
        ffi::c_void,
        os::windows::ffi::OsStrExt,
        path::{Component, Path, Prefix},
        ptr::{self, NonNull},
        sync::{
            OnceLock,
            atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering},
        },
        time::{Duration, Instant},
    };
    use winit::{
        raw_window_handle::{HasWindowHandle, RawWindowHandle},
        window::Window,
    };

    type Handle = *mut c_void;
    type Hr = i32;
    type Method = unsafe extern "system" fn(*mut MediaPlayer) -> Hr;
    type CreatePlayer = unsafe extern "system" fn(
        *const u16,
        i32,
        u32,
        *mut Callback,
        Handle,
        *mut *mut MediaPlayer,
    ) -> Hr;
    const MF_PLAY: u32 = 0;
    const MF_ITEM_CREATED: u32 = 5;
    const MF_ITEM_SET: u32 = 6;
    const MF_ERROR: u32 = 10;
    const MF_ENDED: u32 = 11;
    const FREE_THREADED_CALLBACK: u32 = 1;
    const START_LIMIT: Duration = Duration::from_secs(5);
    const STALL_LIMIT: Duration = Duration::from_secs(3);
    const PLAY_LIMIT: Duration = Duration::from_secs(600);
    const E_NOINTERFACE: Hr = 0x80004002_u32 as Hr;
    const RPC_E_CHANGED_MODE: Hr = 0x80010106_u32 as Hr;
    const CALLBACK_IID: Guid = Guid(
        0x766c8ffb,
        0x5fdb,
        0x4fea,
        [0xa2, 0x8d, 0xb9, 0x12, 0x99, 0x6f, 0x51, 0xbd],
    );
    const IUNKNOWN_IID: Guid = Guid(0, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);

    #[repr(C)]
    #[derive(PartialEq, Eq)]
    struct Guid(u32, u16, u16, [u8; 8]);

    #[repr(C)]
    struct CallbackVtable {
        query: unsafe extern "system" fn(*mut Callback, *const Guid, *mut Handle) -> Hr,
        add_ref: unsafe extern "system" fn(*mut Callback) -> u32,
        release: unsafe extern "system" fn(*mut Callback) -> u32,
        event: unsafe extern "system" fn(*mut Callback, *const EventHeader),
    }

    #[repr(C)]
    struct EventHeader {
        kind: u32,
        hr: Hr,
        player: *mut MediaPlayer,
        state: u32,
        properties: Handle,
    }

    #[repr(C)]
    struct CreatedEvent {
        header: EventHeader,
        item: Handle,
        user_data: usize,
    }

    #[repr(C)]
    struct Callback {
        vt: &'static CallbackVtable,
        refs: AtomicU32,
        closing: AtomicBool,
        item_set: AtomicBool,
        played_at: OnceLock<Instant>,
        ended: AtomicU32,
        failure: AtomicI32,
    }

    static VTABLE: CallbackVtable = CallbackVtable {
        query,
        add_ref,
        release,
        event,
    };

    unsafe extern "system" fn query(this: *mut Callback, iid: *const Guid, out: *mut Handle) -> Hr {
        // SAFETY: these are COM-supplied, valid pointers for this invocation.
        unsafe {
            *out = ptr::null_mut();
            if *iid != CALLBACK_IID && *iid != IUNKNOWN_IID {
                return E_NOINTERFACE;
            }
            add_ref(this);
            *out = this.cast();
            0
        }
    }

    unsafe extern "system" fn add_ref(this: *mut Callback) -> u32 {
        // SAFETY: the COM caller holds a live reference.
        unsafe { (*this).refs.fetch_add(1, Ordering::Relaxed) + 1 }
    }

    unsafe extern "system" fn release(this: *mut Callback) -> u32 {
        // SAFETY: exactly one Box owns the allocation when the last ref drops.
        unsafe {
            let n = (*this).refs.fetch_sub(1, Ordering::AcqRel) - 1;
            if n == 0 {
                drop(Box::from_raw(this));
            }
            n
        }
    }

    unsafe extern "system" fn event(this: *mut Callback, event: *const EventHeader) {
        // MFPlay owns both COM arguments for the duration of this notification.
        // Queue the borrowed item here; never send an interface or HWND across
        // apartments. Only the UI owner can authorize Play, including on skip.
        unsafe {
            let (this, hdr) = (&*this, &*event);
            if this.closing.load(Ordering::Acquire) {
                return;
            } else if hdr.hr < 0 || hdr.kind == MF_ERROR {
                this.failure
                    .store(if hdr.hr < 0 { hdr.hr } else { -1 }, Ordering::Release);
            } else if hdr.kind == MF_ITEM_CREATED {
                let item = (*event.cast::<CreatedEvent>()).item;
                let hr = if item.is_null() || hdr.player.is_null() {
                    -1
                } else {
                    ((*(*hdr.player).vt).set_media_item)(hdr.player, item)
                };
                if hr < 0 {
                    this.failure.store(hr, Ordering::Release);
                }
            } else if hdr.kind == MF_ITEM_SET {
                this.item_set.store(true, Ordering::Release);
            } else if hdr.kind == MF_PLAY {
                let _ = this.played_at.set(Instant::now());
            } else if hdr.kind == MF_ENDED {
                this.ended.store(1, Ordering::Release);
            }
        }
    }

    #[repr(C)]
    struct MediaPlayer {
        vt: *const MediaPlayerVtable,
    }

    #[repr(C)]
    struct MediaPlayerVtable {
        // The gaps are unused SDK ABI slots, never invoked.
        unused_query_addref: [usize; 2],
        release: unsafe extern "system" fn(*mut MediaPlayer) -> u32,
        play: Method,
        unused_pause_to_set_position: [usize; 4],
        get_position:
            unsafe extern "system" fn(*mut MediaPlayer, *const Guid, *mut PropVariant) -> Hr,
        unused_get_duration_to_get_state: [usize; 5],
        create_media_item_from_url:
            unsafe extern "system" fn(*mut MediaPlayer, *const u16, i32, usize, *mut Handle) -> Hr,
        unused_create_media_item_from_object: usize,
        set_media_item: unsafe extern "system" fn(*mut MediaPlayer, Handle) -> Hr,
        unused_clear_and_get_media_item: [usize; 2],
        get_volume: unsafe extern "system" fn(*mut MediaPlayer, *mut f32) -> Hr,
        set_volume: unsafe extern "system" fn(*mut MediaPlayer, f32) -> Hr,
        unused_get_and_set_balance: [usize; 2],
        get_mute: unsafe extern "system" fn(*mut MediaPlayer, *mut i32) -> Hr,
        set_mute: unsafe extern "system" fn(*mut MediaPlayer, i32) -> Hr,
        get_native_video_size:
            unsafe extern "system" fn(*mut MediaPlayer, *mut Size, *mut Size) -> Hr,
        unused_get_ideal_size_to_get_video_window: [usize; 6],
        update_video: Method,
        unused_set_border_to_remove_effects: [usize; 5],
        shutdown: Method,
    }

    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct Size {
        width: i32,
        height: i32,
    }

    // PROPVARIANT's largest value is a count/pointer pair (16 bytes on x64,
    // 8 on x86). Its scalar LARGE_INTEGER member starts at offset 8.
    #[repr(C)]
    union PropValue {
        ticks: i64,
        storage: [usize; 2],
    }

    #[repr(C)]
    struct PropVariant {
        vt: u16,
        reserved: [u16; 3],
        value: PropValue,
    }

    unsafe fn position(player: *mut MediaPlayer, vt: &MediaPlayerVtable) -> Option<i64> {
        let mut value = PropVariant {
            vt: 0,
            reserved: [0; 3],
            value: PropValue { storage: [0; 2] },
        };
        const POSITION_100NS: Guid = Guid(0, 0, 0, [0; 8]);
        unsafe {
            let hr = (vt.get_position)(player, &POSITION_100NS, &mut value);
            // VT_I8 / VT_UI8: reject negative or unrepresentably large positions.
            let ticks = (hr >= 0 && matches!(value.vt, 20 | 21))
                .then(|| value.value.ticks)
                .filter(|v| *v >= 0);
            PropVariantClear(&mut value);
            ticks
        }
    }

    struct Progress {
        highest: i64,
        advanced: Instant,
    }

    impl Progress {
        fn new(now: Instant) -> Self {
            Self {
                highest: 0,
                advanced: now,
            }
        }

        fn after_ack(slot: &mut Option<Self>, ack: Option<Instant>) -> Option<&mut Self> {
            let ack = ack?;
            Some(slot.get_or_insert_with(|| Self::new(ack)))
        }

        fn observe(&mut self, now: Instant, position: Option<i64>) {
            if let Some(p) = position
                && p > self.highest
            {
                self.highest = p;
                self.advanced = now;
            }
        }

        fn stalled(&self, now: Instant) -> bool {
            now - self.advanced >= STALL_LIMIT
        }
    }

    fn movie_gain(volume: f32) -> f32 {
        if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    fn start_muted(
        gain: f32,
        set_volume: impl FnOnce(f32) -> Hr,
        set_mute: impl FnOnce(bool) -> Hr,
        play: impl FnOnce() -> Hr,
    ) -> Result<(), (&'static str, Hr)> {
        let check = |stage, hr| if hr != 0 { Err((stage, hr)) } else { Ok(()) };
        check("volume", set_volume(gain))?;
        check("mute", set_mute(true))?;
        check("play", play())
    }

    fn refresh_video(
        ready: bool,
        gain: f32,
        prepare: impl FnOnce() -> bool,
        repaint: impl FnOnce() -> Hr,
        unmute: impl FnOnce() -> Hr,
    ) -> Result<bool, Hr> {
        if !ready && !prepare() {
            return Ok(false);
        }
        let hr = repaint();
        if hr != 0 {
            return Err(hr);
        }
        // Until the first successful repaint even a valid audio stream is silent.
        // A zero (or invalid) requested gain stays muted for the entire movie.
        if !ready && gain > 0.0 {
            let hr = unmute();
            if hr != 0 {
                return Err(hr);
            }
        }
        Ok(true)
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryExW(name: *const u16, file: Handle, flags: u32) -> Handle;
        fn GetProcAddress(module: Handle, name: *const u8) -> Option<CreatePlayer>;
        fn FreeLibrary(module: Handle) -> i32;
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: Handle, flags: u32) -> Hr;
        fn CoUninitialize();
        fn PropVariantClear(value: *mut PropVariant) -> Hr;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateWindowExW(
            ex: u32,
            class: *const u16,
            title: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: Handle,
            menu: Handle,
            instance: Handle,
            args: Handle,
        ) -> Handle;
        fn DestroyWindow(hwnd: Handle) -> i32;
        fn GetClientRect(hwnd: Handle, rect: *mut Rect) -> i32;
        fn MoveWindow(hwnd: Handle, x: i32, y: i32, w: i32, h: i32, repaint: i32) -> i32;
        fn ShowWindow(hwnd: Handle, cmd: i32) -> i32;
    }

    enum Viewport {
        Window(std::num::NonZeroIsize),
        // Only the fixture bypasses video. It never takes the unmute path.
        #[cfg(test)]
        MutedAudioFixture,
    }

    pub(super) struct Player {
        player: Option<NonNull<MediaPlayer>>,
        callback: NonNull<Callback>,

        child: Handle,
        parent: Handle,
        size: (i32, i32),
        com_initialized: bool,
        visual_ready: bool,
        gain: f32,
        play_requested: bool,
        progress: Option<Progress>, // Starts at the first successful MF_PLAY callback.
        start: Instant,
        last_update: Instant,
    }

    impl Player {
        pub(super) fn open(window: &Window, file: &Path, volume: f32) -> Result<Self, String> {
            let handle = window.window_handle().map_err(|e| e.to_string())?;
            let RawWindowHandle::Win32(handle) = handle.as_raw() else {
                return Err("not a Win32 window".into());
            };
            Self::open_on(Viewport::Window(handle.hwnd), file, volume)
        }

        fn open_on(viewport: Viewport, file: &Path, volume: f32) -> Result<Self, String> {
            let parent = match viewport {
                Viewport::Window(hwnd) => ptr::with_exposed_provenance_mut(hwnd.get() as usize),
                #[cfg(test)]
                Viewport::MutedAudioFixture => ptr::null_mut(),
            };
            let mut p = Self {
                player: None,

                child: ptr::null_mut(),
                parent,
                size: (0, 0),
                com_initialized: false,
                visual_ready: false,
                gain: movie_gain(volume),
                play_requested: false,
                progress: None,
                start: Instant::now(),
                last_update: Instant::now(),
                callback: NonNull::from(Box::leak(Box::new(Callback {
                    vt: &VTABLE,
                    refs: 1.into(),
                    closing: false.into(),
                    item_set: false.into(),
                    played_at: OnceLock::new(),
                    ended: 0.into(),
                    failure: 0.into(),
                }))),
            };
            // Windows canonicalize returns a verbatim disk path. Present a
            // conventional local filename to MFPlay, never a file/HTTP URL.
            let path: Vec<u16> = match file.components().next() {
                Some(Component::Prefix(x)) if matches!(x.kind(), Prefix::VerbatimDisk(_)) => {
                    file.as_os_str().encode_wide().skip(4).chain([0]).collect()
                }
                _ => file.as_os_str().encode_wide().chain([0]).collect(),
            };
            // SAFETY: invoked on the window thread, with a current Win32 HWND;
            // RAII owns every acquired resource including partial failures.
            unsafe {
                let com = CoInitializeEx(ptr::null_mut(), 2 | 4);
                if com < 0 && com != RPC_E_CHANGED_MODE {
                    return Err(format!("COM {com:#010x}"));
                }
                p.com_initialized = com >= 0;
                // Hold a single DLL reference for the process, not one per
                // movie. A late free-threaded callback may still be unwinding.
                static CREATE: OnceLock<Option<CreatePlayer>> = OnceLock::new();
                let create = CREATE
                    .get_or_init(|| {
                        let dll: Vec<u16> = "mfplay.dll\0".encode_utf16().collect();
                        let module = LoadLibraryExW(dll.as_ptr(), ptr::null_mut(), 0x800); // SYSTEM32 only
                        if module.is_null() {
                            return None;
                        }
                        let entry = GetProcAddress(module, c"MFPCreateMediaPlayer".as_ptr().cast());
                        if entry.is_none() {
                            FreeLibrary(module);
                        }
                        entry
                    })
                    .ok_or("Windows MFPlay unavailable")?;
                if !parent.is_null() {
                    let mut r = Rect::default();
                    if GetClientRect(parent, &mut r) == 0 || r.right < 1 || r.bottom < 1 {
                        return Err("movie window has no drawable area".into());
                    }
                    p.size = (r.right, r.bottom);
                    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
                    // Child, disabled (do not steal focus), clips siblings, black, initially hidden.
                    p.child = CreateWindowExW(
                        0,
                        class.as_ptr(),
                        ptr::null(),
                        0x4c000004,
                        0,
                        0,
                        r.right,
                        r.bottom,
                        parent,
                        ptr::null_mut(),
                        ptr::null_mut(),
                        ptr::null_mut(),
                    );
                    if p.child.is_null() {
                        return Err("could not create movie viewport".into());
                    }
                }
                let mut player = ptr::null_mut();
                let hr = create(
                    ptr::null(), // Empty player: no synchronous source open or autoplay.
                    0,
                    FREE_THREADED_CALLBACK,
                    p.callback.as_ptr(),
                    p.child,
                    &mut player,
                );
                p.player = NonNull::new(player);
                if hr < 0 || p.player.is_none() {
                    return Err(format!("open failed {hr:#010x}"));
                }
                let vt = &*(*player).vt;
                let hr =
                    (vt.create_media_item_from_url)(player, path.as_ptr(), 0, 0, ptr::null_mut());
                if hr < 0 {
                    return Err(format!("queue source failed {hr:#010x}"));
                }
            }
            Ok(p)
        }

        pub(super) fn update(&mut self) -> bool {
            // SAFETY: this object owns a live callback reference until drop.
            let callback = unsafe { self.callback.as_ref() };
            let failure = callback.failure.load(Ordering::Acquire);
            if failure < 0 {
                eprintln!("app: encounter movie decoder failed ({failure:#010x}); starting match");
                return false;
            }
            if callback.ended.load(Ordering::Acquire) != 0 {
                return false;
            }
            let played_at = callback.played_at.get().copied();
            let ready = played_at.is_some() && (self.child.is_null() || self.visual_ready);
            if self.start.elapsed() >= if ready { PLAY_LIMIT } else { START_LIMIT } {
                eprintln!("app: encounter movie timed out; starting match");
                return false;
            }
            let Some(player) = self.player else {
                return false;
            };
            let player = player.as_ptr();
            // Only this window-thread owner starts, updates or shuts down playback.
            let vt = unsafe { &*(*player).vt };
            let now = Instant::now();
            if !self.play_requested && callback.item_set.load(Ordering::Acquire) {
                let result = unsafe {
                    start_muted(
                        self.gain,
                        |gain| (vt.set_volume)(player, gain),
                        |mute| (vt.set_mute)(player, i32::from(mute)),
                        || (vt.play)(player),
                    )
                };
                if let Err((stage, hr)) = result {
                    eprintln!("app: encounter movie {stage} failed ({hr:#010x}); starting match");
                    return false;
                }
                self.play_requested = true;
            }
            if let Some(progress) = Progress::after_ack(&mut self.progress, played_at)
                && now - self.last_update >= Duration::from_millis(33)
            {
                self.last_update = now;
                progress.observe(now, unsafe { position(player, vt) });
                if progress.stalled(now) {
                    eprintln!("app: encounter movie clock stalled; starting match");
                    return false;
                }
                if self.child.is_null() {
                    return true;
                }
                let mut rect = Rect::default();
                // SAFETY: only the owning window thread touches these handles.
                unsafe {
                    if GetClientRect(self.parent, &mut rect) == 0
                        || rect.right <= 0
                        || rect.bottom <= 0
                    {
                        return false;
                    }
                    if (rect.right, rect.bottom) != self.size {
                        if MoveWindow(self.child, 0, 0, rect.right, rect.bottom, 1) == 0 {
                            return false;
                        }
                        self.size = (rect.right, rect.bottom);
                    }
                    let refreshed = refresh_video(
                        self.visual_ready,
                        self.gain,
                        || {
                            let mut size = Size::default();
                            if (vt.get_native_video_size)(player, &mut size, ptr::null_mut()) != 0
                                || size.width <= 0
                                || size.height <= 0
                            {
                                return false; // START_LIMIT bounds waiting for video dimensions.
                            }
                            ShowWindow(self.child, 4); // SW_SHOWNOACTIVATE
                            true
                        },
                        || (vt.update_video)(player),
                        || (vt.set_mute)(player, 0),
                    );
                    match refreshed {
                        Ok(ready) => self.visual_ready = ready,
                        Err(hr) => {
                            eprintln!(
                                "app: encounter movie presentation failed ({hr:#010x}); starting match"
                            );
                            return false;
                        }
                    }
                }
            }
            true
        }
    }

    impl Drop for Player {
        fn drop(&mut self) {
            // Do not wait on a callback, join another apartment, or let a
            // detached worker outlive the viewport. A callback already inside
            // SetMediaItem holds its own event references and cannot call Play.
            unsafe {
                self.callback
                    .as_ref()
                    .closing
                    .store(true, Ordering::Release);
                if let Some(player) = self.player {
                    let vt = &*(*player.as_ptr()).vt;
                    (vt.shutdown)(player.as_ptr());
                    (vt.release)(player.as_ptr());
                }
                if !self.child.is_null() {
                    DestroyWindow(self.child);
                }
                release(self.callback.as_ptr());

                if self.com_initialized {
                    CoUninitialize();
                }
            }
        }
    }

    #[cfg(test)]
    mod policy_tests {
        use super::*;
        use std::cell::RefCell;

        #[test]
        fn unmute_requires_a_first_drawable_frame_and_positive_gain() {
            let no_unmute = || panic!("must remain muted or keep current gain");
            assert_eq!(
                refresh_video(
                    false,
                    0.5,
                    || false,
                    || panic!("no drawable video"),
                    no_unmute
                ),
                Ok(false)
            );
            assert_eq!(
                refresh_video(false, 0.5, || true, || -1, no_unmute),
                Err(-1)
            );
            assert_eq!(
                refresh_video(false, 0.0, || true, || 0, no_unmute),
                Ok(true)
            );
            assert_eq!(refresh_video(false, 0.5, || true, || 0, || -2), Err(-2));
            assert_eq!(refresh_video(false, 0.5, || true, || 0, || 0), Ok(true));
            assert_eq!(
                refresh_video(true, 0.5, || panic!("already sized"), || 0, no_unmute),
                Ok(true)
            );
            assert_eq!(
                refresh_video(true, 0.5, || panic!("already sized"), || -1, no_unmute),
                Err(-1)
            );
        }

        #[test]
        fn play_requires_successful_muted_preroll_for_every_gain() {
            for volume in [0.0, -1.0, f32::NAN, f32::INFINITY, 0.35, 2.0] {
                let expected = if volume.is_finite() {
                    volume.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                for fail in [None, Some("volume"), Some("mute"), Some("play")] {
                    let calls = RefCell::new(Vec::new());
                    let call = |name| {
                        calls.borrow_mut().push(name);
                        if fail == Some(name) { -1 } else { 0 }
                    };
                    let result = start_muted(
                        movie_gain(volume),
                        |v| {
                            assert_eq!(v, expected);
                            call("volume")
                        },
                        |m| {
                            assert!(m, "even positive gain must start muted");
                            call("mute")
                        },
                        || call("play"),
                    );
                    assert_eq!(result.is_ok(), fail.is_none());
                    let sequence: &[&str] = match fail {
                        Some("volume") => &["volume"],
                        Some("mute") => &["volume", "mute"],
                        _ => &["volume", "mute", "play"],
                    };
                    assert_eq!(calls.into_inner().as_slice(), sequence);
                }
            }
        }

        #[test]
        fn delayed_play_ack_gets_a_full_stall_interval_only_once() {
            let request = Instant::now();
            let ack = request + STALL_LIMIT + Duration::from_millis(50);
            let mut clock = None;
            assert!(Progress::after_ack(&mut clock, None).is_none());
            let clock_at_ack = Progress::after_ack(&mut clock, Some(ack)).unwrap();
            clock_at_ack.observe(ack, Some(0));
            assert!(!clock_at_ack.stalled(ack + STALL_LIMIT - Duration::from_millis(1)));
            let deadline = ack + STALL_LIMIT;
            assert!(
                Progress::after_ack(&mut clock, Some(ack))
                    .unwrap()
                    .stalled(deadline)
            );
            clock.as_mut().unwrap().observe(deadline, Some(10));
            assert!(
                !Progress::after_ack(&mut clock, Some(ack))
                    .unwrap()
                    .stalled(deadline)
            );
        }

        #[test]
        fn repeated_missing_or_backward_positions_cannot_extend_stall_deadline() {
            let start = Instant::now();
            let mut clock = Progress::new(start);
            clock.observe(start, Some(100));
            let advanced = start + Duration::from_secs(1);
            clock.observe(advanced, Some(101));
            assert!(!clock.stalled(start + STALL_LIMIT));
            for sample in [Some(101), None, Some(50), Some(100)] {
                clock.observe(advanced + STALL_LIMIT, sample);
            }
            assert!(clock.stalled(advanced + STALL_LIMIT));
            let mut stationary = Progress::new(start);
            stationary.observe(start + STALL_LIMIT, Some(0));
            assert!(stationary.stalled(start + STALL_LIMIT));
        }
    }

    #[cfg(test)]
    #[test]
    #[ignore = "requires ROKUGAN_ENCOUNTER_AUDIO_TEST pointing to a scratch-only audio fixture"]
    fn native_fixture_audio_clock_and_eos() {
        // Opt-in external non-character audio MP4; null HWND means no video
        // renderer; both gain values must stay muted throughout playback.
        let path =
            std::env::var_os("ROKUGAN_ENCOUNTER_AUDIO_TEST").expect("set the audio fixture path");
        let path = std::path::PathBuf::from(path).canonicalize().unwrap();
        assert_eq!(
            super::movie_path(
                path.parent().unwrap(),
                path.file_name().unwrap().to_str().unwrap()
            ),
            Some(path.clone())
        );
        for gain in [0.0, 0.375] {
            let mut p = Player::open_on(Viewport::MutedAudioFixture, &path, gain).unwrap();
            let start = Instant::now();
            // Wait for actual async item readiness without authorizing playback.
            // A silent file cannot by itself establish that autoplay was disabled.
            let events = unsafe { p.callback.as_ref() };
            while !events.item_set.load(Ordering::Acquire) {
                assert_eq!(events.failure.load(Ordering::Acquire), 0);
                assert!(start.elapsed() < START_LIMIT);
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(events.played_at.get().is_none());
            assert_eq!(events.ended.load(Ordering::Acquire), 0);
            assert!(p.update()); // request Play; clock must not start at request time
            assert!(p.play_requested && p.progress.is_none());
            let read_gain = |p: &Player| unsafe {
                let player = p.player.unwrap().as_ptr();
                let vt = &*(*player).vt;
                let (mut actual_gain, mut muted) = (f32::NAN, 0);
                assert_eq!((vt.get_volume)(player, &mut actual_gain), 0);
                assert_eq!((vt.get_mute)(player, &mut muted), 0);
                assert!(
                    (actual_gain - gain).abs() < 0.0001,
                    "requested {gain}, got {actual_gain}"
                );
                assert_ne!(
                    muted, 0,
                    "audio fixture must remain muted even at nonzero gain"
                );
            };
            read_gain(&p);
            let mut sampled_playing = false;
            while p.update() {
                if p.progress.is_some() && !sampled_playing {
                    read_gain(&p);
                    sampled_playing = true;
                }
                assert!(start.elapsed() < Duration::from_secs(8));
                std::thread::sleep(Duration::from_millis(10));
            }
            let events = unsafe { p.callback.as_ref() };
            assert_eq!(events.failure.load(Ordering::Acquire), 0);
            assert!(events.played_at.get().is_some());
            assert_eq!(events.ended.load(Ordering::Acquire), 1);
            assert!(sampled_playing && p.progress.as_ref().is_some_and(|clock| clock.highest > 0));
        }
    }

    #[cfg(test)]
    #[test]
    #[ignore = "requires ROKUGAN_ENCOUNTER_AUDIO_TEST pointing to a scratch-only audio fixture"]
    fn native_drop_during_open_and_stalled_play_preserves_apartment() {
        let path =
            std::path::PathBuf::from(std::env::var_os("ROKUGAN_ENCOUNTER_AUDIO_TEST").unwrap())
                .canonicalize()
                .unwrap();
        for (apartment, opposite) in [(2, 0), (0, 2)] {
            assert!(unsafe { CoInitializeEx(ptr::null_mut(), apartment) } >= 0);
            // Drop immediately while source resolution may still be in flight.
            drop(Player::open_on(Viewport::MutedAudioFixture, &path, 0.0).unwrap());
            let mut p = Player::open_on(Viewport::MutedAudioFixture, &path, 0.0).unwrap();
            let start = Instant::now();
            while p.progress.is_none() {
                assert!(p.update());
                assert!(start.elapsed() < START_LIMIT);
                std::thread::sleep(Duration::from_millis(2));
            }
            // No future sample can advance this high-water mark. Exercise the
            // actual update fallback without sleeping until the movie ends.
            let now = Instant::now();
            let clock = p.progress.as_mut().unwrap();
            clock.highest = i64::MAX;
            clock.advanced = now - STALL_LIMIT;
            p.last_update = now - Duration::from_secs(1);
            assert!(!p.update());
            assert_eq!(
                unsafe { p.callback.as_ref() }.ended.load(Ordering::Acquire),
                0
            );
            drop(p);
            assert_eq!(
                unsafe { CoInitializeEx(ptr::null_mut(), opposite) },
                RPC_E_CHANGED_MODE
            );
            unsafe {
                CoUninitialize();
            }
        }
    }

    #[cfg(test)]
    #[test]
    #[ignore = "requires ROKUGAN_ENCOUNTER_CORRUPT_TEST pointing to a scratch-only invalid MP4"]
    fn native_corrupt_fixture_rejects_or_terminates_without_play() {
        let path = std::env::var_os("ROKUGAN_ENCOUNTER_CORRUPT_TEST")
            .expect("set the corrupt fixture path");
        let path = std::path::PathBuf::from(path).canonicalize().unwrap();
        assert!(path.is_file(), "expected an existing corrupt fixture file");
        let mut p = Player::open_on(Viewport::MutedAudioFixture, &path, 0.0)
            .expect("requires operational MFPlay and an asynchronously queued corrupt fixture");
        while p.update() {
            std::thread::sleep(Duration::from_millis(10));
        }
        let events = unsafe { p.callback.as_ref() };
        assert!(events.played_at.get().is_none());
        assert!(events.failure.load(Ordering::Acquire) < 0);
    }
}

#[cfg(test)]
mod tests {
    use super::movie_path;
    use std::path::Path;

    #[test]
    fn movie_paths_refuse_missing_assets_non_files_and_url_inputs() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        for relative in [
            "not-present.mp4",
            "../outside.mp4",
            "file:///C:/video.mp4",
            "https://example.com/video.mp4",
            "C:/video.mp4",
            "\\\\server\\share\\video.mp4",
            "Cargo.toml",
        ] {
            assert!(movie_path(root, relative).is_none(), "accepted {relative}");
        }
    }
}
