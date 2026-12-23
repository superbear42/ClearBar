//! 從 Windows 官方中繼資料產生「只含用到的 API」的綁定檔。
//! 只有想新增 API 時才需要重跑：在這個資料夾執行 `cargo run`。
fn main() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

    // dll：在檔案總管裡面執行，要碰工作列的 XAML 元件
    let mut b = windows_bindgen::builder();
    b.filters([
        "Windows.UI.Color",
        "Windows.UI.Xaml.CornerRadius",
        "Windows.UI.Xaml.Shapes.Shape::{Fill, FillProperty}",
        "Windows.UI.Xaml.Media.Brush::{}",
        "Windows.UI.Xaml.Media.SolidColorBrush::{CreateInstance, Color}",
        "Windows.UI.Xaml.Media.VisualTreeHelper::{GetParent}",
        "Windows.UI.Xaml.Controls.Panel::{Background, Children}",
        "Windows.UI.Xaml.Controls.UIElementCollection",
        "Windows.UI.Xaml.Controls.Grid::{CornerRadius}",
        "Windows.UI.Xaml.Controls.StackPanel::{CornerRadius}",
        "Windows.UI.Xaml.FrameworkElement::{Name, ActualWidth, ActualHeight, Width, SizeChanged}",
        "Windows.UI.Xaml.SizeChangedEventHandler",
        "Windows.UI.Xaml.SizeChangedEventArgs::{}",
        "Windows.UI.Xaml.UIElement::{}",
        "Windows.UI.Xaml.Markup.XamlReader::{Load}",
        // 漸層模糊：直接使用系統的畫面合成器
        "Windows.UI.Xaml.Hosting.ElementCompositionPreview::{GetElementVisual, SetElementChildVisual}",
        "Windows.UI.Xaml.Media.LoadedImageSurface::{StartLoadFromStream, LoadCompleted}",
        "Windows.UI.Xaml.Media.LoadedImageSourceLoadCompletedEventArgs::{Status}",
        "Windows.UI.Xaml.Media.LoadedImageSourceLoadStatus::{Success}",
        "Windows.UI.Composition.Compositor::{CreateContainerVisual, CreateSpriteVisual, CreateBackdropBrush, CreateEffectFactory, CreateSurfaceBrushWithSurface}",
        "Windows.UI.Composition.CompositionObject::{Compositor}",
        "Windows.UI.Composition.Visual::{Size}",
        "Windows.UI.Composition.ContainerVisual::{Children}",
        "Windows.UI.Composition.VisualCollection::{InsertAtTop}",
        "Windows.UI.Composition.SpriteVisual::{Brush}",
        "Windows.UI.Composition.CompositionBrush::{}",
        "Windows.UI.Composition.CompositionSurfaceBrush::{Stretch}",
        "Windows.UI.Composition.CompositionStretch::{Fill}",
        "Windows.UI.Composition.CompositionEffectFactory::{CreateBrush}",
        "Windows.UI.Composition.CompositionEffectBrush::{SetSourceParameter}",
        "Windows.UI.Composition.CompositionEffectSourceParameter::{Create}",
        "Windows.UI.Composition.ICompositionSurface::{}",
        "Windows.Graphics.Effects.IGraphicsEffect::{}", "Windows.Graphics.Effects.IGraphicsEffectSource::{}",
        "Windows.Foundation.PropertyValue::{CreateSingle, CreateUInt32}", "Windows.Foundation.IPropertyValue::{}",
        "Windows.Storage.Streams.IRandomAccessStream::{}",
        "SHCreateMemStream", "CreateRandomAccessStreamOverStream", "BSOS_DEFAULT",
        "Windows.UI.Xaml.DependencyObject::{RegisterPropertyChangedCallback, UnregisterPropertyChangedCallback}",
        "Windows.UI.Xaml.DependencyProperty::{}",
        "Windows.UI.Xaml.DependencyPropertyChangedCallback",
        "IVisualTreeService::{AdviseVisualTreeChange}", "IVisualTreeService3::{}",
        "IVisualTreeServiceCallback", "IVisualTreeServiceCallback2", "IXamlDiagnostics",
        "Add", "Remove",
        "IObjectWithSite", "IClassFactory",
        "GetModuleHandleExW", "GetModuleFileNameW", "LoadLibraryExW", "LoadLibraryW", "GetProcAddress",
        "CreateThread", "CloseHandle", "WaitForSingleObject", "Sleep",
        "GetCurrentThreadId", "GetCurrentProcessId", "GetWindowThreadProcessId",
        "RegisterWindowMessageW", "CallNextHookEx", "CWPSTRUCT",
        "RegisterClassW", "CreateWindowExW", "DefWindowProcW",
        "FindWindowExW", "GetClientRect", "InvalidateRect", "GetDCEx", "ReleaseDC", "FillRect", "GetStockObject",
        "PostMessageW", "IsWindowVisible", "SetTimer", "KillTimer", "GetWindowRect", "GetDpiForWindow",
        "RegGetValueW", "GetProcessHeap", "HeapAlloc", "HeapFree", "HeapReAlloc",
        "GetCurrentProcess", "TerminateProcess",
    ]);
    b.implements([
        "Windows.Win32.IVisualTreeServiceCallback", "Windows.Win32.IVisualTreeServiceCallback2",
        "Windows.Win32.IObjectWithSite", "Windows.Win32.IClassFactory",
        "Windows.Graphics.Effects.IGraphicsEffect", "Windows.Graphics.Effects.IGraphicsEffectSource",
    ]);
    b.output(format!("{root}/dll/src/bindings.rs"));
    b.write();

    // exe：只負責掛上去、等待、顯示選單，全部是傳統 Win32
    let mut b = windows_bindgen::builder();
    b.sys();
    b.filters([
        "CreateMutexW", "OpenMutexW", "CreateEventW", "OpenEventW", "SetEvent", "GetLastError", "CloseHandle",
        "WaitForSingleObject", "WaitForMultipleObjects", "Sleep", "GetTickCount64", "ExitProcess",
        "OpenProcess", "TerminateProcess", "GetCurrentProcess", "SetProcessWorkingSetSize",
        "GetModuleFileNameW", "LoadLibraryW", "FreeLibrary", "GetProcAddress", "GetWindowsDirectoryW",
        "SetWindowsHookExW", "UnhookWindowsHookEx", "RegisterWindowMessageW",
        "FindWindowW", "FindWindowExW", "GetWindowThreadProcessId", "SendNotifyMessageW", "SendMessageTimeoutW",
        "PostMessageW", "MessageBoxW", "CreateWindowExW", "DestroyWindow", "SetForegroundWindow", "GetCursorPos",
        "CreatePopupMenu", "AppendMenuW", "TrackPopupMenu", "DestroyMenu",
        "RegGetValueW", "RegSetKeyValueW", "RegDeleteKeyValueW", "ShellExecuteW", "GetUserDefaultUILanguage",
    ]);
    b.output(format!("{root}/exe/src/bindings.rs"));
    b.write();
}
