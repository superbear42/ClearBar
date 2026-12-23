//! 工作列外觀：記住找到的元件，套用透明，需要時還原。玻璃底板在 glass.rs。
//!
//! 除了 `create_control_window` 之外，這裡的程式只會在工作列那條執行緒上執行，
//! 所以狀態不需要加鎖。
use crate::bindings::*;
use crate::{glass, tap, MODULE};
use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::ptr::{null, null_mut};
use core::sync::atomic::{AtomicPtr, Ordering::SeqCst};
use windows_core::{w, Interface, BOOL, PCSTR, PCWSTR};

/// ClearBar.exe 傳來的訊息（要和 exe/src/main.rs 一致）。
const MSG_APPLY: u32 = 0x8001; // wparam = 底色濃度 0～100
const MSG_RESTORE: u32 = 0x8002;
const MSG_STATUS: u32 = 0x8003; // 回傳：位元0 = 背景、位元1 = 狀態列、位元2 = 連線失敗、位元3 = 玻璃
const MSG_VERSION: u32 = 0x8004;
/// 只在 dll 內部使用：稍後重新整理玻璃底板。
const MSG_REFRESH: u32 = 0x8010;
const VERSION: isize = 12; // 1.2

/// 做不出玻璃時改用單色底，這是它左上角的圓角。
const RADIUS: f64 = 10.0;

struct Background {
    handle: InstanceHandle,
    shape: IShape,
    /// 放玻璃底板的那一層。
    layer: Option<IPanel>,
    original: Option<Brush>,
    token: i64,
}

pub struct Tray {
    handle: InstanceHandle,
    pub panel: IPanel,
    original: Option<Brush>,
    corners: Option<CornerRadius>,
    /// 狀態列變寬變窄時的通知，丟掉它就會取消訂閱。
    _resized: Option<windows_core::EventRevoker>,
}

struct State {
    active: bool,
    shade: u8,
    /// 正在改屬性，此時收到的「屬性變了」通知是自己造成的。
    busy: bool,
    backgrounds: Vec<Background>,
    trays: Vec<Tray>,
    clear: Option<Brush>,
    tint: Option<Brush>,
}

/// 看不見的控制視窗。
static CONTROL: AtomicPtr<HWND__> = AtomicPtr::new(null_mut());

/// 只在工作列那條執行緒上使用的資料。
pub struct UiThreadOnly<T>(pub UnsafeCell<T>);
unsafe impl<T> Sync for UiThreadOnly<T> {}

static STATE: UiThreadOnly<State> = UiThreadOnly(UnsafeCell::new(State {
    active: true,
    shade: 70,
    busy: false,
    backgrounds: Vec::new(),
    trays: Vec::new(),
    clear: None,
    tint: None,
}));

/// 每次只借用一瞬間。呼叫 XAML 時可能會繞回來再進到這裡，借用不能跨過那些呼叫。
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(unsafe { &mut *STATE.0.get() })
}

/// 建立筆刷並上色。整個工作列共用同一支，之後改顏色就會一起變。
fn brush(slot: fn(&mut State) -> &mut Option<Brush>, color: Color) -> Option<Brush> {
    let brush = match with(|s| slot(s).clone()) {
        Some(brush) => brush,
        None => {
            let brush: Brush = SolidColorBrush::new().ok()?.cast().ok()?;
            with(|s| *slot(s) = Some(brush.clone()));
            brush
        }
    };
    brush.cast::<ISolidColorBrush>().ok()?.SetColor(color).ok()?;
    Some(brush)
}

// ───────────── 工作列背景 ─────────────

pub fn add_background(handle: InstanceHandle, shape: IShape, layer: Option<IPanel>) {
    if with(|s| s.backgrounds.iter().any(|b| b.handle == handle)) {
        return;
    }
    // 系統之後如果換掉背景（換佈景主題、接上新螢幕），馬上再蓋回透明。
    let token = (|| {
        let object: IDependencyObject2 = shape.cast().ok()?;
        let callback = DependencyPropertyChangedCallback::new(|_, _| enforce_background());
        object.RegisterPropertyChangedCallback(&Shape::FillProperty().ok()?, &callback).ok()
    })();
    with(|s| {
        s.backgrounds.push(Background {
            handle,
            shape,
            layer,
            original: None,
            token: token.unwrap_or(0),
        })
    });
    enforce_background();
    subclass_taskbars();
    refresh_later();
}

fn enforce_background() {
    if with(|s| !s.active || core::mem::replace(&mut s.busy, true)) {
        return;
    }
    if let Some(clear) = brush(|s| &mut s.clear, Color::default()) {
        let mut i = 0;
        while let Some(shape) = with(|s| s.backgrounds.get(i).map(|b| b.shape.clone())) {
            // 剛建立的元件可能還沒有底色，等系統給了再處理（到時會收到通知）。
            if let Ok(current) = shape.Fill() {
                if !same_object(&current, &clear) {
                    with(|s| {
                        if let Some(b) = s.backgrounds.get_mut(i) {
                            b.original = Some(current);
                        }
                    });
                    let _ = shape.SetFill(&clear);
                }
            }
            i += 1;
        }
    }
    with(|s| s.busy = false);
}

pub fn same_object(a: &impl Interface, b: &impl Interface) -> bool {
    match (a.cast::<windows_core::IUnknown>(), b.cast::<windows_core::IUnknown>()) {
        (Ok(a), Ok(b)) => a.as_raw() == b.as_raw(),
        _ => false,
    }
}

// ───────────── 右側狀態列 ─────────────

pub fn add_tray(handle: InstanceHandle, panel: IPanel) {
    if with(|s| s.trays.iter().any(|t| t.handle == handle)) {
        return;
    }
    let original = panel.Background().ok();
    let corners = corners(&panel);
    // 圖示增減時狀態列寬度會變，玻璃要在同一個畫面跟上
    let resized = panel
        .cast::<IFrameworkElement>()
        .and_then(|element| element.SizeChanged(|_, _| glass::fit()))
        .ok();
    with(|s| s.trays.push(Tray { handle, panel, original, corners, _resized: resized }));
    refresh_later();
}

/// 現在是通知的當下，工作列的元件可能還在建立中，這時加東西進去不安全，
/// 所以先記下來，等這一輪忙完再做。
pub fn refresh_later() {
    unsafe {
        let _ = PostMessageW(CONTROL.load(SeqCst), MSG_REFRESH, 0, 0);
    }
}

fn refresh() {
    let (active, shade) = with(|s| (s.active, s.shade));
    let layers: Vec<IPanel> = with(|s| s.backgrounds.iter().filter_map(|b| b.layer.clone()).collect());
    let trays: Vec<IPanel> = with(|s| s.trays.iter().map(|t| t.panel.clone()).collect());
    let shade = if active { shade } else { 0 };
    let glass = glass::update(&layers, &trays, shade, light_mode());
    // 玻璃做不出來才用單色底
    paint_trays(active && shade > 0 && !glass);
    unsafe {
        let window = CONTROL.load(SeqCst);
        if glass {
            SetTimer(window, 1, 1000, None);
        } else {
            let _ = KillTimer(window, 1);
        }
    }
}

fn paint_trays(solid: bool) {
    let tint = if solid { brush(|s| &mut s.tint, tint_color(with(|s| s.shade))) } else { None };
    let mut i = 0;
    while let Some((panel, original, corners)) =
        with(|s| s.trays.get(i).map(|t| (t.panel.clone(), t.original.clone(), t.corners)))
    {
        if let Some(tint) = &tint {
            let _ = panel.SetBackground(tint);
            set_corners(&panel, CornerRadius { top_left: RADIUS, ..Default::default() });
        } else {
            let _ = panel.SetBackground(original.as_ref());
            set_corners(&panel, corners.unwrap_or_default());
        }
        i += 1;
    }
}

/// 深色模式的圖示是白的，底色用黑；淺色模式相反。
fn tint_color(shade: u8) -> Color {
    let value = if light_mode() { 250 } else { 10 };
    let alpha = (u32::from(shade.min(100)) * 255 / 100) as u8;
    Color { a: alpha, r: value, g: value, b: value }
}

fn light_mode() -> bool {
    const HKEY_CURRENT_USER: HKEY = 0x80000001_u32 as i32 as isize as HKEY;
    const RRF_RT_REG_DWORD: u32 = 0x10;
    let mut value = 0u32;
    let mut size = 4u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        ) == 0
            && value != 0
    }
}

// 這個容器在不同版本的 Windows 11 可能是 Grid 或 StackPanel，兩種都支援。
fn corners(panel: &IPanel) -> Option<CornerRadius> {
    if let Ok(grid) = panel.cast::<IGrid2>() {
        return grid.CornerRadius().ok();
    }
    panel.cast::<IStackPanel2>().ok()?.CornerRadius().ok()
}

fn set_corners(panel: &IPanel, corners: CornerRadius) {
    if let Ok(grid) = panel.cast::<IGrid2>() {
        let _ = grid.SetCornerRadius(corners);
    } else if let Ok(stack) = panel.cast::<IStackPanel2>() {
        let _ = stack.SetCornerRadius(corners);
    }
}

// ───────────── 元件消失、套用、還原 ─────────────

pub fn forget(handle: InstanceHandle) {
    let background = with(|s| {
        let i = s.backgrounds.iter().position(|b| b.handle == handle)?;
        Some(s.backgrounds.swap_remove(i))
    });
    if let Some(b) = background {
        unregister(&b);
        refresh_later();
    }
    let tray = with(|s| {
        let i = s.trays.iter().position(|t| t.handle == handle)?;
        Some(s.trays.swap_remove(i))
    });
    drop(tray);
}

fn unregister(b: &Background) {
    if b.token != 0 {
        if let (Ok(object), Ok(property)) =
            (b.shape.cast::<IDependencyObject2>(), Shape::FillProperty())
        {
            let _ = object.UnregisterPropertyChangedCallback(&property, b.token);
        }
    }
}

fn apply(shade: u8) {
    with(|s| {
        s.active = true;
        s.shade = shade;
    });
    enforce_background();
    subclass_taskbars();
    refresh_later();
}

fn restore() {
    with(|s| s.active = false);
    let mut i = 0;
    while let Some((shape, original)) =
        with(|s| s.backgrounds.get(i).map(|b| (b.shape.clone(), b.original.clone())))
    {
        if let Some(original) = original {
            let _ = shape.SetFill(&original);
        }
        i += 1;
    }
    refresh(); // 拿掉玻璃、還原狀態列
    for_each_taskbar(|taskbar| unsafe {
        if let Some(remove) = comctl::<RemoveSubclass>(412) {
            let _ = remove(taskbar, taskbar_proc, SUBCLASS_ID);
        }
        let _ = InvalidateRect(taskbar, null(), BOOL(1));
    });
}

// ───────────── 工作列視窗本身 ─────────────
// XAML 變透明後，會露出底下舊式視窗自己畫的底色，所以要把那一層也清成透明。

const SUBCLASS_ID: usize = 0xC1EA;
type SubclassProc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT;
type SetSubclass = unsafe extern "system" fn(HWND, SubclassProc, usize, usize) -> BOOL;
type RemoveSubclass = unsafe extern "system" fn(HWND, SubclassProc, usize) -> BOOL;
type DefSubclass = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

/// comctl32 的這幾個函式在各版本都有固定編號，用編號取最保險。
fn comctl<T: Copy>(ordinal: usize) -> Option<T> {
    unsafe {
        let module = LoadLibraryW(w!("comctl32.dll"));
        if module.is_null() {
            return None;
        }
        let function = GetProcAddress(module, PCSTR(ordinal as *const u8))?;
        Some(core::mem::transmute_copy(&function))
    }
}

fn subclass_taskbars() {
    let (true, Some(set)) = (with(|s| s.active), comctl::<SetSubclass>(410)) else { return };
    let Some(default) = comctl::<DefSubclass>(413) else { return };
    for_each_taskbar(|taskbar| unsafe {
        let _ = set(taskbar, taskbar_proc, SUBCLASS_ID, default as usize);
        // 要求重畫一次，但不要先鋪回原本的底色
        let _ = InvalidateRect(taskbar, null(), BOOL(0));
    });
}

/// 主螢幕與其他螢幕的工作列。
pub fn for_each_taskbar(mut f: impl FnMut(HWND)) {
    for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut window = null_mut();
        for _ in 0..16 {
            unsafe {
                window = FindWindowExW(null_mut(), window, class, PCWSTR::null());
                if window.is_null() {
                    break;
                }
                // 只處理自己這條執行緒的視窗
                if GetWindowThreadProcessId(window, null_mut()) == GetCurrentThreadId() {
                    f(window);
                }
            }
        }
    }
}

unsafe extern "system" fn taskbar_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    default: usize,
) -> LRESULT {
    const WM_PAINT: u32 = 0x000F;
    const WM_NCDESTROY: u32 = 0x0082;
    const DCX_WINDOW: u32 = 0x1;
    const DCX_CACHE: u32 = 0x2;
    const BLACK_BRUSH: i32 = 4;

    match message {
        WM_PAINT => {
            // 對這種視窗來說，GDI 的黑色（0,0,0,0）就是完全透明。
            let mut rect = RECT::default();
            let dc = GetDCEx(window, null_mut(), DCX_WINDOW | DCX_CACHE);
            if !dc.is_null() {
                if GetClientRect(window, &mut rect).as_bool() {
                    FillRect(dc, &rect, GetStockObject(BLACK_BRUSH).cast());
                }
                ReleaseDC(window, dc);
            }
        }
        WM_NCDESTROY => {
            if let Some(remove) = comctl::<RemoveSubclass>(412) {
                let _ = remove(window, taskbar_proc, SUBCLASS_ID);
            }
        }
        _ => {}
    }
    let default: DefSubclass = core::mem::transmute(default);
    default(window, message, wparam, lparam)
}

// ───────────── 控制視窗：接收 ClearBar.exe 的指令 ─────────────

/// 建立一個看不見的視窗，屬於工作列那條執行緒。
pub fn create_control_window(module: HMODULE) -> bool {
    const WS_POPUP: u32 = 0x8000_0000;
    const WS_EX_TOOLWINDOW: u32 = 0x80;
    let class = w!("ClearBar.Control");
    unsafe {
        let info = WNDCLASSW {
            lpfnWndProc: Some(control_proc),
            hInstance: module,
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassW(&info);
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW, class, PCWSTR::null(), WS_POPUP,
            0, 0, 0, 0,
            null_mut(), null_mut(), MODULE.load(SeqCst), null_mut(),
        );
        CONTROL.store(window, SeqCst);
        !window.is_null()
    }
}

unsafe extern "system" fn control_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    const WM_SETTINGCHANGE: u32 = 0x001A;
    const WM_TIMER: u32 = 0x0113;
    match message {
        MSG_APPLY => apply(wparam.min(100) as u8),
        MSG_RESTORE => restore(),
        MSG_STATUS => {}
        MSG_VERSION => return VERSION,
        // 設定變了，可能是切換深色／淺色模式
        MSG_REFRESH | WM_SETTINGCHANGE => {
            refresh();
            return 0;
        }
        WM_TIMER => {
            glass::follow_argus();
            return 0;
        }
        _ => return DefWindowProcW(window, message, wparam, lparam),
    }
    let found = with(|s| {
        let background = s.backgrounds.iter().any(|b| b.original.is_some());
        isize::from(background) | isize::from(!s.trays.is_empty()) << 1
    });
    found | isize::from(tap::RESULT.load(SeqCst) < 0) << 2 | isize::from(glass::visible()) << 3
}
