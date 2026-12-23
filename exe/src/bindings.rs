windows_link::link!("user32.dll" "system" fn AppendMenuW(hmenu : HMENU, uflags : UINT, uidnewitem : UINT_PTR, lpnewitem : PCWSTR) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn CloseHandle(hobject : HANDLE) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn CreateEventW(lpeventattributes : LPSECURITY_ATTRIBUTES, bmanualreset : BOOL, binitialstate : BOOL, lpname : PCWSTR) -> HANDLE);
windows_link::link!("kernel32.dll" "system" fn CreateMutexW(lpmutexattributes : LPSECURITY_ATTRIBUTES, binitialowner : BOOL, lpname : PCWSTR) -> HANDLE);
windows_link::link!("user32.dll" "system" fn CreatePopupMenu() -> HMENU);
windows_link::link!("user32.dll" "system" fn CreateWindowExW(dwexstyle : DWORD, lpclassname : PCWSTR, lpwindowname : PCWSTR, dwstyle : DWORD, x : i32, y : i32, nwidth : i32, nheight : i32, hwndparent : HWND, hmenu : HMENU, hinstance : HINSTANCE, lpparam : LPVOID) -> HWND);
windows_link::link!("user32.dll" "system" fn DestroyMenu(hmenu : HMENU) -> BOOL);
windows_link::link!("user32.dll" "system" fn DestroyWindow(hwnd : HWND) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn ExitProcess(uexitcode : UINT) -> !);
windows_link::link!("user32.dll" "system" fn FindWindowExW(hwndparent : HWND, hwndchildafter : HWND, lpszclass : PCWSTR, lpszwindow : PCWSTR) -> HWND);
windows_link::link!("user32.dll" "system" fn FindWindowW(lpclassname : PCWSTR, lpwindowname : PCWSTR) -> HWND);
windows_link::link!("kernel32.dll" "system" fn FreeLibrary(hlibmodule : HMODULE) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn GetCurrentProcess() -> HANDLE);
windows_link::link!("user32.dll" "system" fn GetCursorPos(lppoint : LPPOINT) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn GetLastError() -> DWORD);
windows_link::link!("kernel32.dll" "system" fn GetModuleFileNameW(hmodule : HMODULE, lpfilename : PWSTR, nsize : DWORD) -> DWORD);
windows_link::link!("kernel32.dll" "system" fn GetProcAddress(hmodule : HMODULE, lpprocname : PCSTR) -> FARPROC);
windows_link::link!("kernel32.dll" "system" fn GetTickCount64() -> ULONGLONG);
windows_link::link!("kernel32.dll" "system" fn GetUserDefaultUILanguage() -> LANGID);
windows_link::link!("user32.dll" "system" fn GetWindowThreadProcessId(hwnd : HWND, lpdwprocessid : LPDWORD) -> DWORD);
windows_link::link!("kernel32.dll" "system" fn GetWindowsDirectoryW(lpbuffer : PWSTR, usize : UINT) -> UINT);
windows_link::link!("kernel32.dll" "system" fn LoadLibraryW(lplibfilename : PCWSTR) -> HMODULE);
windows_link::link!("user32.dll" "system" fn MessageBoxW(hwnd : HWND, lptext : PCWSTR, lpcaption : PCWSTR, utype : UINT) -> i32);
windows_link::link!("kernel32.dll" "system" fn OpenEventW(dwdesiredaccess : DWORD, binherithandle : BOOL, lpname : PCWSTR) -> HANDLE);
windows_link::link!("kernel32.dll" "system" fn OpenMutexW(dwdesiredaccess : DWORD, binherithandle : BOOL, lpname : PCWSTR) -> HANDLE);
windows_link::link!("kernel32.dll" "system" fn OpenProcess(dwdesiredaccess : DWORD, binherithandle : BOOL, dwprocessid : DWORD) -> HANDLE);
windows_link::link!("user32.dll" "system" fn PostMessageW(hwnd : HWND, msg : UINT, wparam : WPARAM, lparam : LPARAM) -> BOOL);
windows_link::link!("advapi32.dll" "system" fn RegDeleteKeyValueW(hkey : HKEY, lpsubkey : PCWSTR, lpvaluename : PCWSTR) -> LSTATUS);
windows_link::link!("advapi32.dll" "system" fn RegGetValueW(hkey : HKEY, lpsubkey : PCWSTR, lpvalue : PCWSTR, dwflags : DWORD, pdwtype : LPDWORD, pvdata : PVOID, pcbdata : LPDWORD) -> LSTATUS);
windows_link::link!("advapi32.dll" "system" fn RegSetKeyValueW(hkey : HKEY, lpsubkey : PCWSTR, lpvaluename : PCWSTR, dwtype : DWORD, lpdata : LPCVOID, cbdata : DWORD) -> LSTATUS);
windows_link::link!("user32.dll" "system" fn RegisterWindowMessageW(lpstring : PCWSTR) -> UINT);
windows_link::link!("user32.dll" "system" fn SendMessageTimeoutW(hwnd : HWND, msg : UINT, wparam : WPARAM, lparam : LPARAM, fuflags : UINT, utimeout : UINT, lpdwresult : PDWORD_PTR) -> LRESULT);
windows_link::link!("user32.dll" "system" fn SendNotifyMessageW(hwnd : HWND, msg : UINT, wparam : WPARAM, lparam : LPARAM) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn SetEvent(hevent : HANDLE) -> BOOL);
windows_link::link!("user32.dll" "system" fn SetForegroundWindow(hwnd : HWND) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn SetProcessWorkingSetSize(hprocess : HANDLE, dwminimumworkingsetsize : SIZE_T, dwmaximumworkingsetsize : SIZE_T) -> BOOL);
windows_link::link!("user32.dll" "system" fn SetWindowsHookExW(idhook : i32, lpfn : HOOKPROC, hmod : HINSTANCE, dwthreadid : DWORD) -> HHOOK);
windows_link::link!("shell32.dll" "system" fn ShellExecuteW(hwnd : HWND, lpoperation : PCWSTR, lpfile : PCWSTR, lpparameters : PCWSTR, lpdirectory : PCWSTR, nshowcmd : INT) -> HINSTANCE);
windows_link::link!("kernel32.dll" "system" fn Sleep(dwmilliseconds : DWORD));
windows_link::link!("kernel32.dll" "system" fn TerminateProcess(hprocess : HANDLE, uexitcode : UINT) -> BOOL);
windows_link::link!("user32.dll" "system" fn TrackPopupMenu(hmenu : HMENU, uflags : UINT, x : i32, y : i32, nreserved : i32, hwnd : HWND, prcrect : *const RECT) -> BOOL);
windows_link::link!("user32.dll" "system" fn UnhookWindowsHookEx(hhk : HHOOK) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn WaitForMultipleObjects(ncount : DWORD, lphandles : *const HANDLE, bwaitall : BOOL, dwmilliseconds : DWORD) -> DWORD);
windows_link::link!("kernel32.dll" "system" fn WaitForSingleObject(hhandle : HANDLE, dwmilliseconds : DWORD) -> DWORD);
pub type BOOL = i32;
pub type DWORD = u32;
#[cfg(target_arch = "x86")]
pub type FARPROC = Option<unsafe extern "system" fn() -> i32>;
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
pub type FARPROC = Option<unsafe extern "system" fn() -> INT_PTR>;
pub type HANDLE = *mut core::ffi::c_void;
pub type HHOOK = *mut HHOOK__;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HHOOK__ {
    pub unused: i32,
}
pub type HINSTANCE = *mut HINSTANCE__;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HINSTANCE__ {
    pub unused: i32,
}
pub type HKEY = *mut HKEY__;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HKEY__ {
    pub unused: i32,
}
pub type HMENU = *mut HMENU__;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HMENU__ {
    pub unused: i32,
}
pub type HMODULE = *mut HINSTANCE__;
pub type HOOKPROC =
    Option<unsafe extern "system" fn(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT>;
pub type HWND = *mut HWND__;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HWND__ {
    pub unused: i32,
}
pub type INT = i32;
pub type INT_PTR = isize;
pub type LANGID = u16;
pub type LONG = i32;
pub type LPARAM = isize;
pub type LPCVOID = *const core::ffi::c_void;
pub type LPDWORD = *mut u32;
pub type LPPOINT = *mut POINT;
pub type LPSECURITY_ATTRIBUTES = *mut SECURITY_ATTRIBUTES;
pub type LPVOID = *mut core::ffi::c_void;
pub type LRESULT = isize;
pub type LSTATUS = i32;
pub type PCSTR = *const u8;
pub type PCWSTR = *const u16;
pub type PDWORD_PTR = *mut ULONG_PTR;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct POINT {
    pub x: LONG,
    pub y: LONG,
}
pub type PVOID = *mut core::ffi::c_void;
pub type PWSTR = *mut u16;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RECT {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SECURITY_ATTRIBUTES {
    pub nLength: DWORD,
    pub lpSecurityDescriptor: LPVOID,
    pub bInheritHandle: BOOL,
}
impl Default for SECURITY_ATTRIBUTES {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub type SIZE_T = usize;
pub type UINT = u32;
pub type UINT_PTR = usize;
pub type ULONGLONG = u64;
pub type ULONG_PTR = usize;
pub type WPARAM = usize;
