//! ClearBar.dll：在檔案總管（explorer.exe）裡面執行，實際修改工作列外觀。
//!
//! Windows 11 的工作列是用 XAML 畫的，外面的程式碰不到，所以做法是：
//!   1. ClearBar.exe 用視窗掛鉤把這個 dll 載入檔案總管（`Hook`）。
//!   2. 透過 Windows 內建的「XAML 診斷」介面取得工作列的元件清單（tap.rs）。
//!   3. 把背景換成透明筆刷（bar.rs），右側狀態列底下放一片漸層玻璃（glass.rs、fade.rs）。
//!
//! 沒有背景執行緒。工作列有變動時才會被通知，另外每秒看一眼 Argus 的位置（幾微秒的事）。
//!
//! 這裡的程式一旦當掉，整個檔案總管會跟著當掉，所以全部避免 panic：
//! 不用 unwrap、不用 [] 取值，失敗就安靜略過。
#![no_std]
#![allow(non_snake_case)]

extern crate alloc;

mod bar;
#[allow(warnings)]
#[rustfmt::skip]
mod bindings {
    use alloc::string::String;
    include!("bindings.rs");
}
mod effect;
mod fade;
mod glass;
mod png;
mod rt;
mod tap;

use bindings::*;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering::SeqCst};
use windows_core::{w, PCWSTR};

/// 這個 dll 自己的模組代號。
static MODULE: AtomicPtr<HINSTANCE__> = AtomicPtr::new(core::ptr::null_mut());
/// 工作列所在的執行緒，XAML 元件只能在這條執行緒上碰。
static UI_THREAD: AtomicU32 = AtomicU32::new(0);

#[no_mangle]
extern "system" fn DllMain(module: HINSTANCE, reason: u32, _: *mut core::ffi::c_void) -> i32 {
    const DLL_PROCESS_ATTACH: u32 = 1;
    if reason == DLL_PROCESS_ATTACH {
        MODULE.store(module, SeqCst);
    }
    1
}

/// 視窗掛鉤。ClearBar.exe 只掛在工作列那條執行緒上，收到約定的訊息才動作，
/// 之後掛鉤就會被拿掉。
///
/// # Safety
/// 只由 Windows 呼叫。
#[no_mangle]
pub unsafe extern "system" fn Hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if code >= 0 && lparam != 0 {
        let message = (*(lparam as *const CWPSTRUCT)).message;
        if message == RegisterWindowMessageW(w!("ClearBar.Attach")) && !STARTED.swap(true, SeqCst) {
            start();
        }
    }
    CallNextHookEx(core::ptr::null_mut(), code, wparam, lparam)
}

unsafe fn start() {
    const PIN: u32 = 0x1;
    const FROM_ADDRESS: u32 = 0x4;
    // 把自己固定在記憶體裡，掛鉤拿掉後才不會被卸載。
    let mut module = core::ptr::null_mut();
    let address = PCWSTR(Hook as *const () as *const u16);
    if !GetModuleHandleExW(PIN | FROM_ADDRESS, address, &mut module).as_bool() {
        return;
    }
    UI_THREAD.store(GetCurrentThreadId(), SeqCst);
    if bar::create_control_window(MODULE.load(SeqCst)) {
        rt::spawn(tap::connect);
    }
}
