//! 沒有標準函式庫時需要自己準備的東西：記憶體配置、panic、開執行緒。
use crate::bindings::*;
use core::alloc::{GlobalAlloc, Layout};
use core::ffi::c_void;
use core::ptr::null_mut;

struct ProcessHeap;

// Windows 64 位元的 HeapAlloc 保證 16 位元組對齊，這裡用到的型別都夠用。
unsafe impl GlobalAlloc for ProcessHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        HeapAlloc(GetProcessHeap(), 0, layout.size()).cast()
    }
    unsafe fn dealloc(&self, ptr: *mut u8, _: Layout) {
        let _ = HeapFree(GetProcessHeap(), 0, ptr.cast());
    }
    unsafe fn realloc(&self, ptr: *mut u8, _: Layout, size: usize) -> *mut u8 {
        HeapReAlloc(GetProcessHeap(), 0, ptr.cast(), size).cast()
    }
}

#[global_allocator]
static HEAP: ProcessHeap = ProcessHeap;

/// 正常情況不會走到。真的發生時讓檔案總管結束，Windows 會重開一個乾淨的，
/// 而 ClearBar.exe 看到它太快結束就不會再掛上去。
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        let _ = unsafe { TerminateProcess(GetCurrentProcess(), 1) };
    }
}

/// 開一條短命的執行緒去做事，做完就結束。
pub fn spawn(work: fn()) -> bool {
    unsafe {
        let handle = CreateThread(null_mut(), 0, Some(entry), work as *mut c_void, 0, null_mut());
        if handle.is_null() {
            return false;
        }
        let _ = CloseHandle(handle);
        true
    }
}

/// 同上，但等它做完才回來。
pub fn spawn_and_wait(work: fn()) {
    const INFINITE: u32 = u32::MAX;
    unsafe {
        let handle = CreateThread(null_mut(), 0, Some(entry), work as *mut c_void, 0, null_mut());
        if !handle.is_null() {
            WaitForSingleObject(handle, INFINITE);
            let _ = CloseHandle(handle);
        }
    }
}

unsafe extern "system" fn entry(work: *mut c_void) -> u32 {
    let work: fn() = core::mem::transmute(work);
    work();
    0
}
