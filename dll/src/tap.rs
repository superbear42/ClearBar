//! 接上 Windows 內建的 XAML 診斷介面（Visual Studio 的「即時視覺化樹狀結構」也是用它），
//! 藉此得知工作列裡有哪些元件。
use crate::bindings::*;
use crate::{bar, rt, MODULE, UI_THREAD};
use core::ffi::c_void;
use core::mem::ManuallyDrop;
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering::SeqCst};
use windows_core::{implement, s, w, IUnknown, Interface, Ref, Result, BOOL, GUID, HRESULT, PCWSTR};

const S_OK: HRESULT = HRESULT(0);
const E_FAIL: HRESULT = HRESULT(0x80004005_u32 as i32);
const CLASS_E_NOAGGREGATION: HRESULT = HRESULT(0x80040110_u32 as i32);
const CLASS_E_CLASSNOTAVAILABLE: HRESULT = HRESULT(0x80040111_u32 as i32);

/// 這個小工具專用的識別碼（隨機產生）。
const CLSID: GUID = GUID::from_u128(0x5b0c7a52_3e1f_4d0e_9a77_c1ea2ba2d164);

/// 連線結果：0 = 還在連，1 = 成功，負數 = 失敗代碼。
pub static RESULT: AtomicI32 = AtomicI32::new(0);
static DIAGNOSTICS: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

type InitializeXamlDiagnosticsEx = unsafe extern "system" fn(
    endpoint: PCWSTR,
    pid: u32,
    diagnostics_dll: PCWSTR,
    tap_dll: PCWSTR,
    clsid: GUID,
    data: PCWSTR,
) -> HRESULT;

/// 要求 Windows 建立診斷連線。剛開機時工作列可能還沒準備好，所以會重試 30 秒。
pub fn connect() {
    static ATTEMPT: AtomicU32 = AtomicU32::new(0);
    static LAST: AtomicI32 = AtomicI32::new(0);

    // 同一條執行緒只能初始化一次，所以每次嘗試都開新的。
    fn attempt() {
        LAST.store(initialize(ATTEMPT.load(SeqCst)).0, SeqCst);
    }

    for i in 1..=60 {
        ATTEMPT.store(i, SeqCst);
        LAST.store(E_FAIL.0, SeqCst);
        rt::spawn_and_wait(attempt);
        if LAST.load(SeqCst) >= 0 {
            return; // 接下來由 Windows 呼叫 SetSite
        }
        unsafe { Sleep(500) };
    }
    RESULT.store(LAST.load(SeqCst), SeqCst);
}

fn initialize(attempt: u32) -> HRESULT {
    const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x800;
    const PREFIX: &[u8] = b"VisualDiagConnection";
    unsafe {
        let xaml = LoadLibraryExW(
            w!("Windows.UI.Xaml.dll"),
            core::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if xaml.is_null() {
            return E_FAIL;
        }
        let Some(function) = GetProcAddress(xaml, s!("InitializeXamlDiagnosticsEx")) else {
            return E_FAIL;
        };
        let function: InitializeXamlDiagnosticsEx = core::mem::transmute(function);

        let mut path = [0u16; 1024];
        let length = GetModuleFileNameW(
            MODULE.load(SeqCst),
            windows_core::PWSTR(path.as_mut_ptr()),
            path.len() as u32,
        );
        if length == 0 || length as usize >= path.len() {
            return E_FAIL;
        }

        // 連線名稱必須是 VisualDiagConnection1、2、3…
        let mut name = [0u16; 32];
        let digits = [(b'0' + (attempt / 10 % 10) as u8), (b'0' + (attempt % 10) as u8)];
        let digits = if attempt < 10 { digits.get(1..) } else { digits.get(..) };
        let text = PREFIX.iter().chain(digits.unwrap_or_default());
        for (slot, byte) in name.iter_mut().zip(text) {
            *slot = u16::from(*byte);
        }

        function(
            PCWSTR(name.as_ptr()),
            GetCurrentProcessId(),
            PCWSTR::null(),
            PCWSTR(path.as_ptr()),
            CLSID,
            PCWSTR::null(),
        )
    }
}

/// Windows 用這個函式向 dll 要物件。
///
/// # Safety
/// 只由 Windows 呼叫。
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    clsid: *const GUID,
    iid: *const GUID,
    object: *mut *mut c_void,
) -> HRESULT {
    if object.is_null() || clsid.is_null() || iid.is_null() {
        return E_FAIL;
    }
    *object = core::ptr::null_mut();
    if *clsid != CLSID {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = Factory.into();
    factory.query(iid, object)
}

#[no_mangle]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    HRESULT(1) // S_FALSE：一直留著
}

#[implement(IClassFactory, Agile = false)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        iid: *const GUID,
        object: *mut *mut c_void,
    ) -> Result<()> {
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let site: IObjectWithSite = Site.into();
        unsafe { site.query(iid, object).ok() }
    }
    fn LockServer(&self, _: BOOL) -> HRESULT {
        S_OK
    }
}

#[implement(IObjectWithSite, Agile = false)]
struct Site;

impl IObjectWithSite_Impl for Site_Impl {
    /// 連線成功，Windows 把診斷介面交給我們。
    fn SetSite(&self, site: Ref<IUnknown>) -> HRESULT {
        let Some(site) = site.as_ref() else { return S_OK };
        let Ok(diagnostics) = site.cast::<IXamlDiagnostics>() else { return E_FAIL };
        // 整個檔案總管的壽命只會有一份，刻意不釋放。
        if DIAGNOSTICS.swap(diagnostics.into_raw(), SeqCst).is_null() {
            // 在這裡直接訂閱有機會卡死，要換一條執行緒做。
            rt::spawn(subscribe);
        }
        S_OK
    }
    fn GetSite(&self, _: *const GUID, _: *mut *mut c_void) -> Result<()> {
        Err(E_FAIL.into())
    }
}

fn diagnostics() -> Option<&'static IXamlDiagnostics> {
    // 只會寫入一次而且不釋放，所以可以當成永久有效的參考。
    unsafe { IXamlDiagnostics::from_raw_borrowed(&*DIAGNOSTICS.as_ptr()) }
}

/// 訂閱元件變動。Windows 會先把目前已有的元件全部報一次，之後有變動才通知。
fn subscribe() {
    let Some(diagnostics) = diagnostics() else { return };
    let watcher: IVisualTreeServiceCallback2 = Watcher.into();
    let result = match diagnostics.cast::<IVisualTreeService3>() {
        Ok(service) => unsafe { service.AdviseVisualTreeChange(&*watcher) },
        Err(error) => error.code(),
    };
    RESULT.store(if result.0 >= 0 { 1 } else { result.0 }, SeqCst);
}

#[implement(IVisualTreeServiceCallback2, Agile = false)]
struct Watcher;

impl IVisualTreeServiceCallback_Impl for Watcher_Impl {
    fn OnVisualTreeChange(
        &self,
        relation: &ParentChildRelation,
        element: &VisualElement,
        change: VisualMutationType,
    ) -> HRESULT {
        // 這四個字串的所有權是交給我們的，要負責釋放。
        let (kind, name) = unsafe {
            let take = |s: &ManuallyDrop<windows_core::BSTR>| ManuallyDrop::into_inner(core::ptr::read(s));
            drop(take(&element.SrcInfo.FileName));
            drop(take(&element.SrcInfo.Hash));
            (take(&element.Type), take(&element.Name))
        };

        // 檔案總管裡還有別的 XAML 視窗（例如 Alt+Tab），不同執行緒的一律不碰。
        if unsafe { GetCurrentThreadId() } == UI_THREAD.load(SeqCst) {
            if change == Remove {
                bar::forget(element.Handle);
            } else if change == Add {
                on_add(relation.Parent, element.Handle, &kind, &name);
            }
        }
        // 回傳錯誤會讓 Windows 停止通知，所以永遠回報成功。
        S_OK
    }
}

impl IVisualTreeServiceCallback2_Impl for Watcher_Impl {
    fn OnElementStateChanged(&self, _: InstanceHandle, _: VisualElementState, _: &PCWSTR) -> HRESULT {
        S_OK
    }
}

fn on_add(parent: InstanceHandle, handle: InstanceHandle, kind: &[u16], name: &[u16]) {
    let is = |text: &[u16], expected: &str| text.iter().copied().eq(expected.encode_utf16());

    if is(name, "SystemTrayFrameGrid") {
        // 右側狀態列：時間、網路、音量那一塊
        if let Some(panel) = element::<IPanel>(handle) {
            bar::add_tray(handle, panel);
        }
    } else if is(kind, "Windows.UI.Xaml.Shapes.Rectangle")
        && (is(name, "BackgroundFill") || is(name, "BackgroundStroke"))
    {
        // 工作列的底色，以及上緣那條細線。其他視窗也可能有同名元件，所以要確認上層是工作列。
        if element::<DependencyObject>(parent).is_some_and(inside_taskbar) {
            if let Some(shape) = element::<IShape>(handle) {
                // 玻璃底板會放在底色的同一層，那條細線不需要
                let layer = if is(name, "BackgroundFill") { element::<IPanel>(parent) } else { None };
                bar::add_background(handle, shape, layer);
            }
        }
    }
}

fn element<T: Interface>(handle: InstanceHandle) -> Option<T> {
    unsafe { diagnostics()?.GetIInspectableFromHandle(handle).ok()?.cast().ok() }
}

fn inside_taskbar(mut element: DependencyObject) -> bool {
    for _ in 0..32 {
        let name = element.cast::<IFrameworkElement>().and_then(|e| e.Name()).unwrap_or_default();
        if name == "TaskbarFrame" {
            return true;
        }
        if name == "HoverFlyoutBackgroundControl" {
            return false; // 滑鼠停在圖示上跳出的預覽視窗，不要動它
        }
        match VisualTreeHelper::GetParent(&element) {
            Ok(parent) => element = parent,
            Err(_) => return false,
        }
    }
    false
}
