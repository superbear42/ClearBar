//! ClearBar.exe：把 ClearBar.dll 掛進檔案總管，然後睡覺。
//!
//! - 第一次執行：掛上去、套用外觀，接著停在「等檔案總管結束」這一行，不耗 CPU。
//!   檔案總管重開時才醒來重新掛一次。
//! - 已經在執行時再開一次：在滑鼠旁邊跳出選單（濃度、開機啟動、還原並結束）。
#![no_std]
#![no_main]

#[allow(warnings)]
#[rustfmt::skip]
mod bindings;

use bindings::*;
use core::ptr::{null, null_mut};

/// 把文字常值轉成 Windows 用的 UTF-16（結尾補 0），在編譯時就轉好。
macro_rules! w {
    ($text:expr) => {{
        const LEN: usize = utf16_len($text) + 1;
        static TEXT: [u16; LEN] = utf16($text);
        TEXT.as_ptr()
    }};
}

/// 開機啟動項目的名稱。不分語言都用同一個，換語言才不會找不到。
const RUN_NAME: &str = "透明工作列";
/// 介面文字：Windows 顯示語言是中文就用前者，其他語言用後者。
macro_rules! t {
    ($zh:expr, $en:expr $(,)?) => {
        if chinese() { w!($zh) } else { w!($en) }
    };
}

const APP_KEY: &str = "Software\\ClearBar";
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

// 傳給 dll 的訊息（要和 dll/src/bar.rs 一致）
const MSG_APPLY: u32 = 0x8001;
const MSG_RESTORE: u32 = 0x8002;
const MSG_STATUS: u32 = 0x8003;
const MSG_VERSION: u32 = 0x8004;
/// 外觀部分（dll）的版本，要和 dll/src/bar.rs 一致。1.3 只改了這個 exe，所以還是 12。
const VERSION: usize = 12;
const FOUND_BACKGROUND: usize = 1;
const FOUND_TRAY: usize = 2;
const CONNECT_FAILED: usize = 4;

/// 選單上的濃度選項（玻璃底板的濃度 %）
const DEFAULT_SHADE: u32 = 70;

const SYNCHRONIZE: u32 = 0x0010_0000;
const INFINITE: u32 = u32::MAX;
const HKEY_CURRENT_USER: HKEY = 0x80000001_u32 as i32 as isize as HKEY;

#[no_mangle]
extern "system" fn start() -> ! {
    unsafe {
        if !become_the_only_one() {
            if !old_version_attached() {
                menu();
                ExitProcess(0);
            }
            // 執行中的是舊版：請它結束，由這一版接手
            request_quit();
            let mut alone = false;
            for _ in 0..40 {
                Sleep(250);
                alone = become_the_only_one();
                if alone {
                    break;
                }
            }
            if !alone {
                warn(t!(
                    "舊版「透明工作列」沒有回應，請到工作管理員結束 ClearBar，再重新打開。",
                    "The older version of ClearBar is not responding. End it in Task Manager, then open this one again.",
                ));
                ExitProcess(0);
            }
        }
        run();
        ExitProcess(0)
    }
}

/// 語言代碼的低 10 位元是主要語言，繁體、簡體都算中文。
fn chinese() -> bool {
    const LANG_CHINESE: u16 = 0x04;
    unsafe { GetUserDefaultUILanguage() & 0x3FF == LANG_CHINESE }
}

/// 同一時間只能有一份在執行。成功就一直佔住，直到程式結束。
unsafe fn become_the_only_one() -> bool {
    const ERROR_ALREADY_EXISTS: u32 = 183;
    let mutex = CreateMutexW(null_mut(), 0, w!("ClearBar.Running"));
    if GetLastError() == ERROR_ALREADY_EXISTS {
        CloseHandle(mutex);
        return false;
    }
    true
}

unsafe fn request_quit() {
    const EVENT_MODIFY_STATE: u32 = 0x2;
    let quit = OpenEventW(EVENT_MODIFY_STATE, 0, w!("ClearBar.Quit"));
    if !quit.is_null() {
        SetEvent(quit);
        CloseHandle(quit);
    }
}

/// 檔案總管裡面載入的是不是別的版本。
unsafe fn old_version_attached() -> bool {
    send(MSG_VERSION, 0).is_some_and(|version| version != VERSION)
}

// ───────────── 平常執行 ─────────────

unsafe fn run() {
    if translucent_tb_running() {
        warn(t!(
            "TranslucentTB 還在執行，兩個工具不能同時使用。\n\n\
            請先在右下角的 TranslucentTB 圖示按右鍵，把它結束，再重新打開「透明工作列」。\n\
            也記得關掉它的開機自動啟動，不然下次開機又會碰到。",
            "TranslucentTB is still running, and the two cannot be used together.\n\n\
            Right-click the TranslucentTB icon near the clock and exit it, then open ClearBar again.\n\
            Also turn off its option to start with Windows, or this will happen again next time.",
        ));
        return;
    }
    // TranslucentTB 關掉後，它的元件還會留在檔案總管裡佔住位置，重開檔案總管才會清掉。
    if exists(OpenEventW(SYNCHRONIZE, 0, w!("TTBTAP_Ready")))
        && !ask_restart_explorer(t!(
            "TranslucentTB 雖然關了，但還有一部分留在檔案總管裡。\n\n\
            要現在重新啟動檔案總管嗎？\n\
            工作列會消失幾秒再回來，已打開的資料夾視窗會被關掉，其他程式不受影響。",
            "TranslucentTB has been closed, but part of it is still loaded in File Explorer.\n\n\
            Restart File Explorer now?\n\
            The taskbar will disappear for a few seconds and open folder windows will close. \
            Other programs are not affected.",
        ))
    {
        return;
    }

    // dll 載入後要等檔案總管重開才能換新的。
    if old_version_attached()
        && !ask_restart_explorer(t!(
            "要換成新版，需要重新啟動檔案總管。現在要重新啟動嗎？\n\n\
            工作列會消失幾秒再回來，已打開的資料夾視窗會被關掉，其他程式不受影響。",
            "File Explorer has to restart to switch to the new version. Restart it now?\n\n\
            The taskbar will disappear for a few seconds and open folder windows will close. \
            Other programs are not affected.",
        ))
    {
        return;
    }
    // 有設定開機啟動的話，改成指向這一版
    if startup_enabled() {
        set_startup(true);
    }

    let quit = CreateEventW(null_mut(), 0, 0, w!("ClearBar.Quit"));
    let mut first = true;
    loop {
        let Some(explorer) = wait_for_taskbar() else { return };
        let started = GetTickCount64();
        match attach() {
            Attached::Fully => {}
            // 透明已經生效，只是沒有底色：提醒一次，繼續執行。
            Attached::WithoutTray if first => warn(t!(
                "工作列已經變透明，但找不到右側狀態列，所以沒辦法加玻璃。\n\n\
                可能是 Windows 更新改了工作列的結構。",
                "The taskbar is now transparent, but the notification area was not found, \
                so the glass could not be added.\n\n\
                A Windows update may have changed how the taskbar is built.",
            )),
            Attached::WithoutTray => {}
            Attached::Failed(message) => {
                send(MSG_RESTORE, 0);
                // 只在第一次提醒，之後自動重掛失敗就安靜結束，不要打擾人。
                if first {
                    warn(message);
                }
                return;
            }
        }
        first = false;

        // 接下來會睡很久，把啟動時用到的記憶體還給系統。
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);

        let handles = [explorer, quit];
        if WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE) != 0 {
            send(MSG_RESTORE, 0); // 使用者選了「還原並結束」
            return;
        }
        CloseHandle(explorer);

        // 檔案總管結束了。如果才剛掛上去就結束，很可能是我們造成的，不要再試。
        if GetTickCount64() - started < 60_000 {
            warn(t!(
                "檔案總管在套用後不到一分鐘就重新啟動了。\n\n\
                為了安全，「透明工作列」已經自動停止，工作列會維持 Windows 原本的樣子。",
                "File Explorer restarted less than a minute after the change was applied.\n\n\
                To be safe, ClearBar has stopped itself. The taskbar will keep its normal look.",
            ));
            return;
        }
    }
}

/// 等工作列出現（最多兩分鐘），回傳檔案總管的程序代碼。
unsafe fn wait_for_taskbar() -> Option<HANDLE> {
    for _ in 0..480 {
        let taskbar = FindWindowW(w!("Shell_TrayWnd"), null());
        // 裡面有這個子視窗，代表 XAML 那一層已經建立
        let bridge = w!("Windows.UI.Composition.DesktopWindowContentBridge");
        if !taskbar.is_null() && !FindWindowExW(taskbar, null_mut(), bridge, null()).is_null() {
            let mut pid = 0;
            GetWindowThreadProcessId(taskbar, &mut pid);
            let explorer = OpenProcess(SYNCHRONIZE, 0, pid);
            if !explorer.is_null() {
                Sleep(1000);
                return Some(explorer);
            }
        }
        Sleep(250);
    }
    None
}

enum Attached {
    Fully,
    WithoutTray,
    Failed(*const u16),
}

/// 把 dll 載入檔案總管並套用外觀。
unsafe fn attach() -> Attached {
    if control_window().is_null() {
        if let Err(message) = inject() {
            return Attached::Failed(message);
        }
    }
    send(MSG_APPLY, shade() as usize);

    // 等 dll 找到工作列元件，通常不到一秒；剛開機比較慢，最多等 40 秒
    let mut status = 0;
    for _ in 0..160 {
        status = send(MSG_STATUS, 0).unwrap_or(0);
        if status & FOUND_BACKGROUND != 0 && status & FOUND_TRAY != 0 {
            return Attached::Fully;
        }
        if status & CONNECT_FAILED != 0 {
            break;
        }
        Sleep(250);
    }
    if status & FOUND_BACKGROUND != 0 {
        return Attached::WithoutTray;
    }
    Attached::Failed(t!(
        "連不上工作列，外觀沒有改變。\n\n\
        可能有其他美化工作列的程式（例如 Windhawk、ExplorerBlurMica）佔用中，或剛剛才關掉。\n\
        請關掉它們，登出 Windows 再登入一次，然後重新打開。",
        "Could not connect to the taskbar, so nothing was changed.\n\n\
        Another taskbar customizer (such as Windhawk or ExplorerBlurMica) may be using it, or was only just closed.\n\
        Close it, sign out of Windows and back in, then open ClearBar again.",
    ))
}

unsafe fn inject() -> Result<(), *const u16> {
    // dll 和這個 exe 同名，只有副檔名不同
    let mut path = Path::own();
    path.length = path.length.saturating_sub(4);
    path.append(".dll");
    let module = LoadLibraryW(path.as_ptr());
    if module.is_null() {
        return Err(t!(
            "找不到搭配的 dll 檔。\n\n\
            它必須和這個程式放在同一個資料夾，而且檔名相同（只有副檔名不一樣）。",
            "The matching .dll file was not found.\n\n\
            It must be in the same folder as this program and have the same name, apart from the extension.",
        ));
    }
    let failed = Err(t!(
        "沒辦法連接檔案總管，外觀沒有改變。\n\n可能被防毒軟體擋下來了。",
        "Could not connect to File Explorer, so nothing was changed.\n\nAntivirus software may have blocked it.",
    ));
    let taskbar = FindWindowW(w!("Shell_TrayWnd"), null());
    let thread = GetWindowThreadProcessId(taskbar, null_mut());
    let Some(function) = GetProcAddress(module, c"Hook".as_ptr().cast()) else { return failed };

    const WH_CALLWNDPROC: i32 = 4;
    let hook = SetWindowsHookExW(WH_CALLWNDPROC, core::mem::transmute(function), module, thread);
    if hook.is_null() {
        return failed;
    }
    SendNotifyMessageW(taskbar, RegisterWindowMessageW(w!("ClearBar.Attach")), 0, 0);
    let mut ready = false;
    for _ in 0..100 {
        ready = !control_window().is_null();
        if ready {
            break;
        }
        Sleep(100);
    }
    UnhookWindowsHookEx(hook);
    FreeLibrary(module);
    if ready { Ok(()) } else { failed }
}

/// dll 在檔案總管裡建立的隱藏視窗，用來收指令。
unsafe fn control_window() -> HWND {
    FindWindowW(w!("ClearBar.Control"), null())
}

unsafe fn send(message: u32, wparam: usize) -> Option<usize> {
    const SMTO_ABORTIFHUNG: u32 = 2;
    let window = control_window();
    if window.is_null() {
        return None;
    }
    let mut result = 0;
    let ok = SendMessageTimeoutW(window, message, wparam, 0, SMTO_ABORTIFHUNG, 3000, &mut result);
    (ok != 0).then_some(result as usize)
}

// ───────────── 選單 ─────────────

unsafe fn menu() {
    const MF_SEPARATOR: u32 = 0x800;
    const MF_CHECKED: u32 = 0x8;
    const MF_GRAYED: u32 = 0x1;
    const STARTUP: usize = 1000;
    const QUIT: usize = 1001;
    // 選項編號 = 濃度 + 1（0 代表什麼都沒選）
    let shades = [
        (0, t!("不要玻璃（全部透明）", "No glass (fully transparent)")),
        (50, t!("淡", "Light")),
        (DEFAULT_SHADE, t!("中（建議）", "Medium (recommended)")),
        (85, t!("深", "Dark")),
        (100, t!("不透明", "Solid")),
    ];

    let current = shade();
    let startup = startup_enabled();
    let menu = CreatePopupMenu();
    AppendMenuW(menu, MF_GRAYED, 0, t!("右側玻璃濃度", "Glass strength"));
    for (value, label) in shades {
        let checked = if value == current { MF_CHECKED } else { 0 };
        AppendMenuW(menu, checked, value as usize + 1, label);
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, if startup { MF_CHECKED } else { 0 }, STARTUP, t!("開機自動啟動", "Start with Windows"));
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, 0, QUIT, t!("還原工作列並結束", "Restore taskbar and quit"));

    // 選單需要一個自己的視窗，點旁邊才會正常關掉
    const WS_POPUP: u32 = 0x8000_0000;
    const WS_EX_TOOLWINDOW: u32 = 0x80;
    let owner = CreateWindowExW(
        WS_EX_TOOLWINDOW, w!("Static"), null(), WS_POPUP,
        0, 0, 0, 0,
        null_mut(), null_mut(), null_mut(), null_mut(),
    );
    SetForegroundWindow(owner);
    let mut cursor = POINT { x: 0, y: 0 };
    GetCursorPos(&mut cursor);
    const TPM_RETURNCMD: u32 = 0x100;
    let choice = TrackPopupMenu(menu, TPM_RETURNCMD, cursor.x, cursor.y, 0, owner, null()) as usize;
    DestroyMenu(menu);
    DestroyWindow(owner);

    match choice {
        0 => {}
        STARTUP => set_startup(!startup),
        QUIT => request_quit(),
        value => {
            let value = value as u32 - 1;
            save_shade(value);
            send(MSG_APPLY, value as usize);
        }
    }
}

// ───────────── 設定 ─────────────

unsafe fn shade() -> u32 {
    const RRF_RT_REG_DWORD: u32 = 0x10;
    let mut value = 0u32;
    let mut size = 4u32;
    let error = RegGetValueW(
        HKEY_CURRENT_USER, w!(APP_KEY), w!("Shade"), RRF_RT_REG_DWORD,
        null_mut(), (&raw mut value).cast(), &mut size,
    );
    if error == 0 && value <= 100 { value } else { DEFAULT_SHADE }
}

unsafe fn save_shade(value: u32) {
    const REG_DWORD: u32 = 4;
    RegSetKeyValueW(HKEY_CURRENT_USER, w!(APP_KEY), w!("Shade"), REG_DWORD, (&raw const value).cast(), 4);
}

unsafe fn startup_enabled() -> bool {
    const RRF_RT_REG_SZ: u32 = 0x2;
    RegGetValueW(
        HKEY_CURRENT_USER, w!(RUN_KEY), w!(RUN_NAME), RRF_RT_REG_SZ,
        null_mut(), null_mut(), null_mut(),
    ) == 0
}

unsafe fn set_startup(enable: bool) {
    if !enable {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, w!(RUN_KEY), w!(RUN_NAME));
        return;
    }
    const REG_SZ: u32 = 1;
    let path = Path::own();
    // 路徑可能有空格，前後要加引號
    let mut command = [0u16; 1026];
    let mut length = 0;
    let quote = u16::from(b'"');
    let text = [quote].into_iter().chain(path.iter()).chain([quote, 0]);
    for (slot, unit) in command.iter_mut().zip(text) {
        *slot = unit;
        length += 2;
    }
    RegSetKeyValueW(HKEY_CURRENT_USER, w!(RUN_KEY), w!(RUN_NAME), REG_SZ, command.as_ptr().cast(), length);
}

// ───────────── TranslucentTB 與檔案總管 ─────────────

unsafe fn translucent_tb_running() -> bool {
    // TranslucentTB 用這個名字確保自己只開一份
    exists(OpenMutexW(SYNCHRONIZE, 0, w!("344635E9-9AE4-4E60-B128-D53E25AB70A7")))
}

unsafe fn exists(handle: HANDLE) -> bool {
    !handle.is_null() && { CloseHandle(handle); true }
}

/// 使用者同意才重開檔案總管。回傳是否可以繼續。
unsafe fn ask_restart_explorer(question: *const u16) -> bool {
    const MB_YESNO: u32 = 0x4;
    const MB_ICONQUESTION: u32 = 0x20;
    const MB_SETFOREGROUND: u32 = 0x1_0000;
    const IDYES: i32 = 6;
    if MessageBoxW(null_mut(), question, t!("透明工作列", "ClearBar"), MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND) != IDYES {
        return false;
    }
    const PROCESS_TERMINATE: u32 = 0x1;
    let mut pid = 0;
    GetWindowThreadProcessId(FindWindowW(w!("Shell_TrayWnd"), null()), &mut pid);
    let explorer = OpenProcess(PROCESS_TERMINATE | SYNCHRONIZE, 0, pid);
    if explorer.is_null() {
        return false;
    }
    TerminateProcess(explorer, 0);
    WaitForSingleObject(explorer, 10_000);
    CloseHandle(explorer);

    // Windows 通常會自己把它開回來；等 6 秒還沒有就幫忙開。
    for _ in 0..24 {
        Sleep(250);
        if !FindWindowW(w!("Shell_TrayWnd"), null()).is_null() {
            return true;
        }
    }
    let mut path = Path::windows();
    path.append("\\explorer.exe");
    ShellExecuteW(null_mut(), null(), path.as_ptr(), null(), null(), 1);
    true
}

unsafe fn warn(message: *const u16) {
    const MB_ICONWARNING: u32 = 0x30;
    const MB_SETFOREGROUND: u32 = 0x1_0000;
    MessageBoxW(null_mut(), message, t!("透明工作列", "ClearBar"), MB_ICONWARNING | MB_SETFOREGROUND);
}

// ───────────── 路徑與文字小工具 ─────────────

struct Path {
    text: [u16; 1024],
    length: usize,
}

impl Path {
    /// 這個程式自己的完整路徑
    unsafe fn own() -> Self {
        let mut text = [0; 1024];
        let length = GetModuleFileNameW(null_mut(), text.as_mut_ptr(), 1000) as usize;
        Self { text, length }
    }
    unsafe fn windows() -> Self {
        let mut text = [0; 1024];
        let length = GetWindowsDirectoryW(text.as_mut_ptr(), 1000) as usize;
        Self { text, length }
    }
    fn iter(&self) -> impl Iterator<Item = u16> + '_ {
        self.text.iter().take(self.length).copied()
    }
    fn append(&mut self, text: &str) {
        for unit in text.encode_utf16().chain([0]) {
            if let Some(slot) = self.text.get_mut(self.length) {
                *slot = unit;
                self.length += 1;
            }
        }
        self.length = self.length.saturating_sub(1); // 結尾的 0 不算長度
    }
    fn as_ptr(&self) -> *const u16 {
        self.text.as_ptr()
    }
}

/// 解出 UTF-8 的下一個字，回傳（字碼, 用掉的位元組數）。
const fn decode(bytes: &[u8], i: usize) -> (u32, usize) {
    let b = bytes[i] as u32;
    if b < 0x80 {
        (b, 1)
    } else if b < 0xE0 {
        ((b & 0x1F) << 6 | (bytes[i + 1] as u32 & 0x3F), 2)
    } else if b < 0xF0 {
        ((b & 0x0F) << 12 | (bytes[i + 1] as u32 & 0x3F) << 6 | (bytes[i + 2] as u32 & 0x3F), 3)
    } else {
        panic!("這裡用不到表情符號這類罕用字")
    }
}

const fn utf16_len(text: &str) -> usize {
    let bytes = text.as_bytes();
    let (mut i, mut n) = (0, 0);
    while i < bytes.len() {
        i += decode(bytes, i).1;
        n += 1;
    }
    n
}

const fn utf16<const N: usize>(text: &str) -> [u16; N] {
    let bytes = text.as_bytes();
    let mut out = [0; N];
    let (mut i, mut n) = (0, 0);
    while i < bytes.len() {
        let (code, used) = decode(bytes, i);
        out[n] = code as u16;
        i += used;
        n += 1;
    }
    out
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { ExitProcess(1) }
}
