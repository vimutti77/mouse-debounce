//! mouse_debounce - drops the false second click of a worn mouse switch on Windows.
//!
//! Lives in the system tray. Click the icon to pick which buttons are filtered and
//! the threshold of each one. Out of the box only the side buttons are filtered.
//!
//! Settings are kept in %APPDATA%\mouse_debounce\settings.txt, one "button=ms" or
//! "button=off" per line. Edit it (then restart) for values the menu does not list.
#![cfg_attr(not(test), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

const MAX_MS: u16 = 500;
const PRESETS: [u16; 8] = [20, 40, 60, 80, 100, 120, 150, 200];
const BUTTON_COUNT: usize = 5;

/// (key in the settings file, label in the menu), in menu order.
const BUTTONS: [(&str, &str); BUTTON_COUNT] = [
    ("back", "Back (side)"),
    ("forward", "Forward (side)"),
    ("left", "Left"),
    ("right", "Right"),
    ("middle", "Middle"),
];
const BACK: usize = 0;
const FORWARD: usize = 1;
const LEFT: usize = 2;
const RIGHT: usize = 3;
const MIDDLE: usize = 4;

/// Threshold per button in ms, 0 = not filtered.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Settings([u16; BUTTON_COUNT]);

impl Default for Settings {
    fn default() -> Self {
        Settings([80, 80, 0, 0, 0])
    }
}

impl Settings {
    /// Unknown or invalid lines are ignored and leave the default in place.
    fn parse(text: &str) -> Self {
        let mut settings = Settings::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let Some(i) = BUTTONS
                .iter()
                .position(|b| b.0 == key.trim().to_lowercase())
            else {
                continue;
            };
            match value.trim() {
                "off" => settings.0[i] = 0,
                ms => match ms.parse() {
                    Ok(ms) if ms <= MAX_MS => settings.0[i] = ms,
                    _ => {}
                },
            }
        }
        settings
    }

    fn serialize(&self) -> String {
        BUTTONS
            .iter()
            .zip(self.0)
            .map(|((key, _), ms)| match ms {
                0 => format!("{key}=off\r\n"),
                ms => format!("{key}={ms}\r\n"),
            })
            .collect()
    }
}

/// The thresholds offered in the menu, including a hand-edited current value.
fn choices(current: u16) -> Vec<u16> {
    let mut all = PRESETS.to_vec();
    if current != 0 && !all.contains(&current) {
        all.push(current);
        all.sort_unstable();
    }
    all
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Edge {
    Down,
    Up,
}

/// Debounce state of one button. Times are ticks of a monotonic clock.
#[derive(Clone, Copy, Default)]
struct Button {
    last_up: Option<u64>,
    swallowing: bool,
    blocked: u32,
}

impl Button {
    /// Returns true when the event is chatter and must be dropped.
    #[inline]
    fn filter(&mut self, edge: Edge, now: u64, threshold: u64) -> bool {
        match edge {
            Edge::Down => {
                // Recomputed on every press, so a lost "up" can't leave the button stuck.
                self.swallowing = self
                    .last_up
                    .is_some_and(|up| now.wrapping_sub(up) <= threshold);
                self.blocked += self.swallowing as u32;
                self.swallowing
            }
            Edge::Up => {
                // Updated for dropped releases too: a worn switch can bounce on press
                // *and* on release, with a long hold in between.
                self.last_up = Some(now);
                std::mem::take(&mut self.swallowing)
            }
        }
    }
}

/// Draws the tray icon: a mouse with its side buttons highlighted. 0xAARRGGBB, top-down.
fn draw_icon(size: usize) -> Vec<u32> {
    const OUTLINE: [f32; 3] = [31.0, 41.0, 55.0];
    const BODY: [f32; 3] = [255.0, 255.0, 255.0];
    const ACCENT: [f32; 3] = [37.0, 99.0, 235.0];

    let s = size as f32;
    let line = (s * 0.07).max(1.0);
    // Coverage (0-1) of a rounded box, given in fractions of the icon size.
    let rounded_box = |x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32, inset: f32| {
        let (hw, hh, r) = (hw * s - inset, hh * s - inset, (r * s - inset).max(0.0));
        let (dx, dy) = ((x - cx * s).abs() - hw + r, (y - cy * s).abs() - hh + r);
        let distance = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
        (0.5 - distance).clamp(0.0, 1.0)
    };

    let mut pixels = Vec::with_capacity(size * size);
    for row in 0..size {
        for column in 0..size {
            let (x, y) = (column as f32 + 0.5, row as f32 + 0.5);
            let alpha = rounded_box(x, y, 0.5, 0.5, 0.33, 0.48, 0.33, 0.0);
            let inside = rounded_box(x, y, 0.5, 0.5, 0.33, 0.48, 0.33, line);
            let seam = rounded_box(x, y, 0.5, 0.22, line / s / 2.0, 0.2, 0.0, 0.0);
            let side = rounded_box(x, y, 0.27, 0.58, 0.09, 0.17, 0.04, 0.0) * inside;

            let mut color = OUTLINE;
            for (layer, coverage) in [(BODY, inside), (OUTLINE, seam), (ACCENT, side)] {
                for channel in 0..3 {
                    color[channel] += (layer[channel] - color[channel]) * coverage;
                }
            }
            let [r, g, b] = color.map(|c| c.round() as u32);
            pixels.push(((alpha * 255.0).round() as u32) << 24 | r << 16 | g << 8 | b);
        }
    }
    pixels
}

#[cfg(windows)]
fn main() {
    if let Err(message) = win::run() {
        win::show_error(&message);
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("mouse_debounce only runs on Windows.");
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::cell::Cell;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::path::PathBuf;
    use std::ptr::{null, null_mut};

    type Handle = *mut c_void;
    type HookProc = unsafe extern "system" fn(i32, usize, isize) -> isize;
    type WndProc = unsafe extern "system" fn(Handle, u32, usize, isize) -> isize;

    const WH_MOUSE_LL: i32 = 14;
    const WM_DESTROY: u32 = 0x0002;
    const WM_NULL: u32 = 0x0000;
    const WM_LBUTTONDOWN: u32 = 0x0201;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_RBUTTONDOWN: u32 = 0x0204;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_MBUTTONDOWN: u32 = 0x0207;
    const WM_MBUTTONUP: u32 = 0x0208;
    const WM_XBUTTONDOWN: u32 = 0x020B;
    const WM_XBUTTONUP: u32 = 0x020C;
    const WM_TRAY: u32 = 0x8001; // WM_APP + 1
    const NIM_ADD: u32 = 0;
    const NIM_DELETE: u32 = 2;
    const NIF_MESSAGE_ICON_TIP: u32 = 0x1 | 0x2 | 0x4;
    const MF_CHECKED: u32 = 0x8;
    const MF_POPUP: u32 = 0x10;
    const MF_SEPARATOR: u32 = 0x800;
    const TPM_RIGHTBUTTON_RETURNCMD: u32 = 0x2 | 0x100;
    const SM_CXSMICON: i32 = 49;
    const ERROR_ALREADY_EXISTS: i32 = 183;
    const THREAD_PRIORITY_HIGHEST: i32 = 2;
    const MB_ICONERROR: u32 = 0x10;
    const HKEY_CURRENT_USER: Handle = 0x8000_0001_u32 as i32 as isize as Handle;
    const REG_SZ: u32 = 1;
    const RRF_RT_REG_SZ: u32 = 2;
    const PER_MONITOR_AWARE_V2: Handle = -4_isize as Handle;

    const APP: &str = "mouse_debounce";
    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

    // Menu commands. A threshold is (button + 1) * 1000 + ms, with 0 ms = off.
    const CMD_EXIT: usize = 1;
    const CMD_STARTUP: usize = 2;
    const CMD_BUTTON: usize = 1000;

    #[repr(C)]
    #[derive(Default)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct MsLlHookStruct {
        pt: Point,
        mouse_data: u32,
        flags: u32,
        time: u32,
        extra_info: usize,
    }

    #[repr(C)]
    struct Msg {
        hwnd: Handle,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt: Point,
    }

    #[repr(C)]
    struct WndClass {
        style: u32,
        wnd_proc: WndProc,
        class_extra: i32,
        window_extra: i32,
        instance: Handle,
        icon: Handle,
        cursor: Handle,
        background: Handle,
        menu_name: *const u16,
        class_name: *const u16,
    }

    #[repr(C)]
    struct NotifyIconData {
        size: u32,
        hwnd: Handle,
        id: u32,
        flags: u32,
        callback: u32,
        icon: Handle,
        tip: [u16; 128],
        state: u32,
        state_mask: u32,
        info: [u16; 256],
        version: u32,
        info_title: [u16; 64],
        info_flags: u32,
        guid: [u32; 4],
        balloon_icon: Handle,
    }

    // Layouts must match the Windows headers.
    #[cfg(target_pointer_width = "64")]
    const _: () = {
        assert!(size_of::<MsLlHookStruct>() == 32);
        assert!(size_of::<Msg>() == 48);
        assert!(size_of::<WndClass>() == 72);
        assert!(size_of::<NotifyIconData>() == 976);
    };

    #[link(name = "user32")]
    extern "system" {
        fn SetWindowsHookExW(id: i32, hook: HookProc, module: Handle, thread: u32) -> Handle;
        fn CallNextHookEx(hook: Handle, code: i32, wparam: usize, lparam: isize) -> isize;
        fn UnhookWindowsHookEx(hook: Handle) -> i32;
        fn GetMessageW(msg: *mut Msg, hwnd: Handle, min: u32, max: u32) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn PostMessageW(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> i32;
        fn PostQuitMessage(code: i32);
        fn RegisterWindowMessageW(name: *const u16) -> u32;
        fn RegisterClassW(class: *const WndClass) -> u16;
        fn CreateWindowExW(
            ex_style: u32,
            class: *const u16,
            name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: Handle,
            menu: Handle,
            instance: Handle,
            param: *const c_void,
        ) -> Handle;
        fn DefWindowProcW(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn DestroyWindow(hwnd: Handle) -> i32;
        fn SetForegroundWindow(hwnd: Handle) -> i32;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn GetSystemMetrics(index: i32) -> i32;
        fn SetProcessDpiAwarenessContext(context: Handle) -> i32;
        fn CreateIcon(
            instance: Handle,
            width: i32,
            height: i32,
            planes: u8,
            bits: u8,
            and_mask: *const u8,
            pixels: *const u8,
        ) -> Handle;
        fn CreatePopupMenu() -> Handle;
        fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> i32;
        fn CheckMenuRadioItem(menu: Handle, first: u32, last: u32, check: u32, flags: u32) -> i32;
        fn TrackPopupMenu(
            menu: Handle,
            flags: u32,
            x: i32,
            y: i32,
            reserved: i32,
            hwnd: Handle,
            rect: *const c_void,
        ) -> i32;
        fn DestroyMenu(menu: Handle) -> i32;
        fn MessageBoxW(hwnd: Handle, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn Shell_NotifyIconW(message: u32, data: *const NotifyIconData) -> i32;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            key: Handle,
            subkey: *const u16,
            name: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut c_void,
            bytes: *mut u32,
        ) -> i32;
        fn RegSetKeyValueW(
            key: Handle,
            subkey: *const u16,
            name: *const u16,
            kind: u32,
            data: *const c_void,
            bytes: u32,
        ) -> i32;
        fn RegDeleteKeyValueW(key: Handle, subkey: *const u16, name: *const u16) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attrs: *const c_void, owner: i32, name: *const u16) -> Handle;
        fn GetModuleHandleW(name: *const u16) -> Handle;
        fn GetCurrentThread() -> Handle;
        fn SetThreadPriority(thread: Handle, priority: i32) -> i32;
        fn QueryPerformanceCounter(count: *mut i64) -> i32;
        fn QueryPerformanceFrequency(frequency: *mut i64) -> i32;
    }

    // The hook, the window and the menu all run on the main thread.
    thread_local! {
        static SETTINGS: Cell<Settings> = const { Cell::new(Settings([0; BUTTON_COUNT])) };
        static STATE: Cell<[Button; BUTTON_COUNT]> = Cell::new([Button::default(); BUTTON_COUNT]);
        static TICKS_PER_MS: Cell<u64> = const { Cell::new(0) };
        static ICON: Cell<Handle> = const { Cell::new(null_mut()) };
        static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn os_error(what: &str) -> String {
        format!("{what}: {}", std::io::Error::last_os_error())
    }

    pub fn show_error(message: &str) {
        let (text, caption) = (wide(message), wide(APP));
        unsafe { MessageBoxW(null_mut(), text.as_ptr(), caption.as_ptr(), MB_ICONERROR) };
    }

    unsafe fn open_state(settings: Settings) {
        let mut frequency = 0;
        QueryPerformanceFrequency(&mut frequency);
        TICKS_PER_MS.set(frequency as u64 / 1000);
        SETTINGS.set(settings);
    }

    // ---- mouse hook ----

    fn decode(message: u32, mouse_data: u32) -> Option<(usize, Edge)> {
        let side = || match mouse_data >> 16 {
            1 => Some(BACK),
            2 => Some(FORWARD),
            _ => None,
        };
        Some(match message {
            WM_LBUTTONDOWN => (LEFT, Edge::Down),
            WM_LBUTTONUP => (LEFT, Edge::Up),
            WM_RBUTTONDOWN => (RIGHT, Edge::Down),
            WM_RBUTTONUP => (RIGHT, Edge::Up),
            WM_MBUTTONDOWN => (MIDDLE, Edge::Down),
            WM_MBUTTONUP => (MIDDLE, Edge::Up),
            WM_XBUTTONDOWN => (side()?, Edge::Down),
            WM_XBUTTONUP => (side()?, Edge::Up),
            _ => return None, // movement and wheel
        })
    }

    /// Returns true when the event must be dropped.
    unsafe fn on_event(message: u32, mouse_data: u32) -> bool {
        let Some((button, edge)) = decode(message, mouse_data) else {
            return false;
        };
        let ms = SETTINGS.get().0[button];
        if ms == 0 {
            return false;
        }
        // The high-resolution clock; the time in the message only ticks every 10-16 ms.
        let mut now = 0;
        QueryPerformanceCounter(&mut now);
        let mut state = STATE.get();
        let drop = state[button].filter(edge, now as u64, ms as u64 * TICKS_PER_MS.get());
        STATE.set(state);
        drop
    }

    unsafe extern "system" fn mouse_hook(code: i32, wparam: usize, lparam: isize) -> isize {
        if code == 0
            && on_event(
                wparam as u32,
                (*(lparam as *const MsLlHookStruct)).mouse_data,
            )
        {
            return 1;
        }
        CallNextHookEx(null_mut(), code, wparam, lparam)
    }

    // ---- settings ----

    fn settings_path() -> Result<PathBuf, String> {
        let base = std::env::var_os("APPDATA").ok_or("APPDATA is not set.")?;
        Ok(PathBuf::from(base).join(APP).join("settings.txt"))
    }

    fn load_settings() -> Settings {
        settings_path()
            .ok()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map_or_else(Settings::default, |text| Settings::parse(&text))
    }

    fn save_settings(settings: Settings) -> Result<(), String> {
        let path = settings_path()?;
        std::fs::create_dir_all(path.parent().unwrap())
            .and_then(|_| std::fs::write(&path, settings.serialize()))
            .map_err(|e| format!("Could not save {}: {e}", path.display()))
    }

    // ---- start with Windows ----

    fn startup_command() -> Result<Vec<u16>, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        Ok(wide(&format!("\"{}\"", exe.display())))
    }

    fn starts_with_windows() -> bool {
        let Ok(expected) = startup_command() else {
            return false;
        };
        let mut value = [0u16; 1024];
        let mut bytes = size_of::<[u16; 1024]>() as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                wide(RUN_KEY).as_ptr(),
                wide(APP).as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                value.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        status == 0 && value.starts_with(&expected)
    }

    fn set_startup(enable: bool) -> Result<(), String> {
        let (key, name) = (wide(RUN_KEY), wide(APP));
        let status = if enable {
            let command = startup_command()?;
            let bytes = (command.len() * 2) as u32;
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    name.as_ptr(),
                    REG_SZ,
                    command.as_ptr().cast(),
                    bytes,
                )
            }
        } else {
            unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) }
        };
        match status {
            0 => Ok(()),
            code => Err(format!(
                "Start with Windows: {}",
                std::io::Error::from_raw_os_error(code)
            )),
        }
    }

    // ---- tray icon and menu ----

    unsafe fn tray(hwnd: Handle, message: u32) -> bool {
        let mut data: NotifyIconData = std::mem::zeroed();
        data.size = size_of::<NotifyIconData>() as u32;
        data.hwnd = hwnd;
        data.id = 1;
        data.flags = NIF_MESSAGE_ICON_TIP;
        data.callback = WM_TRAY;
        data.icon = ICON.get();
        for (to, from) in data.tip.iter_mut().zip(wide("Mouse debounce")) {
            *to = from;
        }
        Shell_NotifyIconW(message, &data) != 0
    }

    unsafe fn show_menu(hwnd: Handle) -> usize {
        let menu = CreatePopupMenu();
        for (i, (_, label)) in BUTTONS.iter().enumerate() {
            if i == LEFT {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
            let ms = SETTINGS.get().0[i];
            let base = CMD_BUTTON * (i + 1);

            let submenu = CreatePopupMenu(); // owned and destroyed by the parent menu
            AppendMenuW(submenu, 0, base, wide("Off").as_ptr());
            for choice in choices(ms) {
                AppendMenuW(
                    submenu,
                    0,
                    base + choice as usize,
                    wide(&format!("{choice} ms")).as_ptr(),
                );
            }
            CheckMenuRadioItem(
                submenu,
                base as u32,
                (base + MAX_MS as usize) as u32,
                (base + ms as usize) as u32,
                0,
            );

            let (checked, text) = match ms {
                0 => (0, format!("{label}: off")),
                ms => (
                    MF_CHECKED,
                    format!("{label}: {ms} ms, {} blocked", STATE.get()[i].blocked),
                ),
            };
            AppendMenuW(
                menu,
                MF_POPUP | checked,
                submenu as usize,
                wide(&text).as_ptr(),
            );
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        let startup = if starts_with_windows() { MF_CHECKED } else { 0 };
        AppendMenuW(
            menu,
            startup,
            CMD_STARTUP,
            wide("Start with Windows").as_ptr(),
        );
        AppendMenuW(menu, 0, CMD_EXIT, wide("Exit").as_ptr());

        let mut at = Point::default();
        GetCursorPos(&mut at);
        SetForegroundWindow(hwnd); // otherwise the menu stays open when clicking elsewhere
        let command = TrackPopupMenu(menu, TPM_RIGHTBUTTON_RETURNCMD, at.x, at.y, 0, hwnd, null());
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        command as usize
    }

    unsafe fn execute(hwnd: Handle, command: usize) -> Result<(), String> {
        match command {
            CMD_EXIT => {
                DestroyWindow(hwnd);
                Ok(())
            }
            CMD_STARTUP => set_startup(!starts_with_windows()),
            command if command >= CMD_BUTTON => {
                let mut settings = SETTINGS.get();
                settings.0[command / CMD_BUTTON - 1] = (command % CMD_BUTTON) as u16;
                SETTINGS.set(settings);
                save_settings(settings)
            }
            _ => Ok(()), // dismissed
        }
    }

    unsafe extern "system" fn window_proc(
        hwnd: Handle,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        match msg {
            WM_TRAY => {
                if matches!(lparam as u32, WM_LBUTTONUP | WM_RBUTTONUP) {
                    let command = show_menu(hwnd);
                    if let Err(message) = execute(hwnd, command) {
                        show_error(&message);
                    }
                }
                0
            }
            WM_DESTROY => {
                tray(hwnd, NIM_DELETE);
                PostQuitMessage(0);
                0
            }
            // Explorer restarted, so the tray is empty again.
            msg if msg != 0 && msg == TASKBAR_CREATED.get() => {
                tray(hwnd, NIM_ADD);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub fn run() -> Result<(), String> {
        unsafe {
            // Keeps the menu sharp and in the right place on scaled displays.
            SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2);

            // Held until the process ends.
            let name = wide("Local\\mouse_debounce.running");
            let mutex = CreateMutexW(null(), 0, name.as_ptr());
            if std::io::Error::last_os_error().raw_os_error() == Some(ERROR_ALREADY_EXISTS) {
                return Err("Already running. Look for the mouse icon in the system tray.".into());
            }
            if mutex.is_null() {
                return Err(os_error("CreateMutex"));
            }

            open_state(load_settings());
            TASKBAR_CREATED.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));

            let instance = GetModuleHandleW(null());
            let size = GetSystemMetrics(SM_CXSMICON).max(16);
            let pixels = draw_icon(size as usize);
            let and_mask = vec![0u8; pixels.len()]; // unused: the pixels carry alpha
            ICON.set(CreateIcon(
                instance,
                size,
                size,
                1,
                32,
                and_mask.as_ptr(),
                pixels.as_ptr().cast(),
            ));

            let class_name = wide(APP);
            let class = WndClass {
                style: 0,
                wnd_proc: window_proc,
                class_extra: 0,
                window_extra: 0,
                instance,
                icon: null_mut(),
                cursor: null_mut(),
                background: null_mut(),
                menu_name: null(),
                class_name: class_name.as_ptr(),
            };
            if RegisterClassW(&class) == 0 {
                return Err(os_error("RegisterClass"));
            }
            // A hidden top-level window: message-only windows don't get TaskbarCreated.
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return Err(os_error("CreateWindow"));
            }
            // At sign-in this can run before the taskbar exists; TaskbarCreated adds it then.
            tray(hwnd, NIM_ADD);

            // All mouse input waits for this thread, so keep it responsive under load.
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
            let hook = SetWindowsHookExW(WH_MOUSE_LL, mouse_hook, instance, 0);
            if hook.is_null() {
                let error = os_error("SetWindowsHookEx");
                tray(hwnd, NIM_DELETE);
                return Err(error);
            }

            let mut msg: Msg = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
            UnhookWindowsHookEx(hook);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Edge::*, *};

    /// Feeds (time in ms, edge) events and returns the ones that got through.
    fn passed(threshold: u64, events: &[(u64, Edge)]) -> Vec<(u64, Edge)> {
        let mut button = Button::default();
        events
            .iter()
            .copied()
            .filter(|&(ms, edge)| !button.filter(edge, ms, threshold))
            .collect()
    }

    #[test]
    fn normal_click_passes() {
        let click = [(0, Down), (90, Up)];
        assert_eq!(passed(80, &click), click);
    }

    #[test]
    fn bounce_on_release_is_dropped() {
        let events = [(0, Down), (90, Up), (95, Down), (100, Up)];
        assert_eq!(passed(80, &events), [(0, Down), (90, Up)]);
    }

    #[test]
    fn repeated_bounces_are_dropped() {
        // The last bounce is 100 ms after the first release, but only 40 ms after the previous one.
        let events = [
            (0, Down),
            (50, Up),
            (100, Down),
            (110, Up),
            (150, Down),
            (155, Up),
        ];
        assert_eq!(passed(80, &events), [(0, Down), (50, Up)]);
    }

    #[test]
    fn bounce_on_press_and_release_is_one_click() {
        let events = [
            (0, Down),
            (3, Up),
            (6, Down),
            (300, Up),
            (304, Down),
            (308, Up),
        ];
        assert_eq!(passed(80, &events), [(0, Down), (3, Up)]);
    }

    #[test]
    fn deliberate_second_click_passes() {
        let clicks = [(0, Down), (60, Up), (180, Down), (240, Up)];
        assert_eq!(passed(80, &clicks), clicks);
    }

    #[test]
    fn threshold_is_respected() {
        let events = [(0, Down), (10, Up), (100, Down), (110, Up)];
        assert_eq!(passed(80, &events).len(), 4);
        assert_eq!(passed(100, &events).len(), 2);
    }

    #[test]
    fn lost_release_does_not_stick() {
        // The release of the dropped press at 20 ms never arrives.
        let events = [(0, Down), (10, Up), (20, Down), (900, Down), (950, Up)];
        assert_eq!(
            passed(80, &events),
            [(0, Down), (10, Up), (900, Down), (950, Up)]
        );
    }

    #[test]
    fn only_side_buttons_by_default() {
        assert_eq!(Settings::parse(""), Settings([80, 80, 0, 0, 0]));
    }

    #[test]
    fn settings_round_trip() {
        let settings = Settings([100, 0, 0, 35, 500]);
        assert_eq!(Settings::parse(&settings.serialize()), settings);
    }

    #[test]
    fn bad_lines_keep_defaults() {
        let text = "# note\nback=abc\nforward = 501\nLEFT = 30\nwheel=10\n\nright";
        assert_eq!(Settings::parse(text), Settings([80, 80, 30, 0, 0]));
    }

    #[test]
    fn menu_lists_custom_value() {
        assert_eq!(choices(0), PRESETS);
        assert_eq!(choices(80), PRESETS);
        assert_eq!(choices(75), [20, 40, 60, 75, 80, 100, 120, 150, 200]);
    }

    /// `ICON_DUMP=file` writes the icon as raw pixels, to look at it.
    #[test]
    fn icon_has_transparent_corners_and_solid_center() {
        for size in [16, 20, 24, 32] {
            let icon = draw_icon(size);
            assert_eq!(icon.len(), size * size);
            assert_eq!(icon[0] >> 24, 0);
            assert_eq!(icon[size * size / 2 + size / 2] >> 24, 255);
            if let Ok(path) = std::env::var("ICON_DUMP") {
                let bytes: Vec<u8> = icon.iter().flat_map(|p| p.to_le_bytes()).collect();
                std::fs::write(format!("{path}{size}"), bytes).unwrap();
            }
        }
    }
}
