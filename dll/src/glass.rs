//! 右側的玻璃：放在工作列最底層，位於狀態列和 Argus 的後面。
//!
//! 玻璃不參與任何排版，也不接收滑鼠，所以圖示位置、點擊範圍都和原本一樣。
//! 寬度跟著狀態列走，如果 Argus 的數字緊貼在旁邊，就一起包進來。
//!
//! 有兩種做法：平常用沒有邊框的漸層玻璃（fade.rs）；
//! 萬一系統不支援，就改用一塊圓角玻璃（這個檔案最下面的 XAML）。
use crate::bar::{for_each_taskbar, same_object, UiThreadOnly};
use crate::bindings::*;
use crate::fade::{self, Fade};
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::ptr::null_mut;
use windows_core::{w, Interface, PCWSTR};

/// 圓角玻璃和螢幕右緣的距離（要和下面 XAML 的 Margin 一致）。
const RIGHT: f64 = 5.0;
/// 玻璃左緣比狀態列、比 Argus 多出來的距離。
const TRAY_PADDING: f64 = 2.0;
const ARGUS_PADDING: f64 = 8.0;

struct Glass {
    layer: IPanel,
    tray: IPanel,
    element: IFrameworkElement,
    /// 漸層玻璃的圖層；圓角玻璃沒有這個。
    fade: Option<Fade>,
    style: Style,
}

#[derive(Clone, Copy, PartialEq)]
struct Style {
    shade: u8,
    light: bool,
    fade: bool,
}

/// Argus 佔用的範圍，從工作列右緣往左算，單位和 XAML 相同。
#[derive(Clone, Copy, PartialEq)]
struct Argus {
    near: f64,
    far: f64,
}

struct State {
    glasses: Vec<Glass>,
    argus: Option<Argus>,
}

static STATE: UiThreadOnly<State> =
    UiThreadOnly(UnsafeCell::new(State { glasses: Vec::new(), argus: None }));

/// 和 bar.rs 一樣，每次只借用一瞬間，不能跨過 XAML 呼叫。
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(unsafe { &mut *STATE.0.get() })
}

pub fn visible() -> bool {
    with(|s| !s.glasses.is_empty())
}

/// 讓每條工作列都有一塊符合目前設定的玻璃。回傳有沒有做出來。
pub fn update(layers: &[IPanel], trays: &[IPanel], shade: u8, light: bool) -> bool {
    let mut wanted = Vec::new();
    if shade > 0 {
        for layer in layers {
            // 多螢幕時，每條工作列的背景要配到自己的狀態列
            let root = root_of(layer);
            let tray = trays.iter().find(|tray| match (&root, root_of(tray)) {
                (Some(a), Some(b)) => same_object(a, &b),
                _ => false,
            });
            if let Some(tray) = tray {
                wanted.push((layer.clone(), tray.clone()));
            }
        }
    }

    // 拿掉不再需要，或樣式已經不同的
    let style = Style { shade, light, fade: fade::available() };
    let old = with(|s| core::mem::take(&mut s.glasses));
    let mut kept: Vec<Glass> = Vec::new();
    for glass in old {
        let keep = glass.style == style
            && wanted.iter().any(|(layer, tray)| {
                same_object(layer, &glass.layer) && same_object(tray, &glass.tray)
            });
        if keep {
            kept.push(glass);
        } else {
            remove(&glass);
        }
    }
    for (layer, tray) in wanted {
        if kept.iter().any(|glass| same_object(&glass.layer, &layer)) {
            continue;
        }
        if let Some((element, fade)) = create(&layer, style) {
            kept.push(Glass { layer, tray, element, fade, style });
        }
    }
    let made = !kept.is_empty();
    with(|s| {
        s.glasses = kept;
        s.argus = find_argus();
    });
    fit();
    made
}

fn create(layer: &IPanel, style: Style) -> Option<(IFrameworkElement, Option<Fade>)> {
    if style.fade {
        // 一個空的元件，只拿來掛圖層。先掛好再放進工作列，失敗就當作沒發生過。
        let fade = XamlReader::Load(HOST).and_then(|element| {
            let host: UIElement = element.cast()?;
            Ok((Fade::attach(&host, style.shade, style.light)?, host))
        });
        if let Ok((fade, host)) = fade {
            return insert(layer, &host).map(|element| (element, Some(fade)));
        }
    }
    let element = XamlReader::Load(&capsule(style.shade, style.light)).ok()?;
    insert(layer, &element.cast().ok()?).map(|element| (element, None))
}

fn insert(layer: &IPanel, element: &UIElement) -> Option<IFrameworkElement> {
    layer.Children().ok()?.Append(element).ok()?;
    element.cast().ok()
}

fn remove(glass: &Glass) {
    if let (Ok(children), Ok(element)) = (glass.layer.Children(), glass.element.cast::<UIElement>()) {
        let mut index = 0;
        if children.IndexOf(&element, &mut index).unwrap_or(false) {
            let _ = children.RemoveAt(index);
        }
    }
}

fn root_of(panel: &IPanel) -> Option<DependencyObject> {
    let mut element: DependencyObject = panel.cast().ok()?;
    for _ in 0..64 {
        match VisualTreeHelper::GetParent(&element) {
            Ok(parent) => element = parent,
            Err(_) => break,
        }
    }
    Some(element)
}

/// 依狀態列和 Argus 目前的大小調整玻璃寬度。
pub fn fit() {
    let argus = with(|s| s.argus);
    let mut i = 0;
    while let Some((element, tray, layer, fades)) = with(|s| {
        s.glasses.get(i).map(|g| (g.element.clone(), g.tray.clone(), g.layer.clone(), g.fade.is_some()))
    }) {
        let size = |panel: &IPanel| panel.cast::<IFrameworkElement>();
        let tray = size(&tray).and_then(|tray| tray.ActualWidth()).unwrap_or(0.0);
        let mut content = tray + TRAY_PADDING;
        if let Some(argus) = argus {
            // 緊貼在狀態列左邊才包進來；放在工作列另一頭就不管它
            if tray > 0.0 && argus.near - tray < 40.0 {
                content = content.max(argus.far + ARGUS_PADDING);
            }
        }
        let width = match (tray > 0.0, fades) {
            (false, _) => 0.0,
            (true, true) => content * fade::SPREAD,
            (true, false) => content - RIGHT,
        };
        let current = element.Width().unwrap_or(-1.0);
        // 剛建立時 Width 是 NaN，所以條件要寫成「不是幾乎相同」
        let same = (current - width) < 0.5 && (width - current) < 0.5;
        if !same {
            let _ = element.SetWidth(width);
        }
        if fades {
            let height = size(&layer).and_then(|layer| layer.ActualHeight()).unwrap_or(0.0);
            let height = if height > 0.0 { height } else { 48.0 };
            with(|s| {
                if let Some(fade) = s.glasses.get(i).and_then(|g| g.fade.as_ref()) {
                    fade.resize(width, height);
                }
            });
        }
        i += 1;
    }
}

/// 每秒看一次 Argus 有沒有出現、消失或改變大小，有變才動作。
pub fn follow_argus() {
    let now = find_argus();
    if with(|s| core::mem::replace(&mut s.argus, now)) != now {
        fit();
    }
}

/// Argus 的數字是掛在工作列底下的一個小視窗，有固定的類別名稱。
fn find_argus() -> Option<Argus> {
    let mut found = None;
    for_each_taskbar(|taskbar| unsafe {
        let window = FindWindowExW(taskbar, null_mut(), w!("ArgusTaskbarMonitor"), PCWSTR::null());
        if window.is_null() || !IsWindowVisible(window).as_bool() {
            return;
        }
        let (mut bar, mut argus) = (RECT::default(), RECT::default());
        if GetWindowRect(taskbar, &mut bar).as_bool() && GetWindowRect(window, &mut argus).as_bool() {
            let scale = f64::from(GetDpiForWindow(taskbar).max(96)) / 96.0;
            let from_right = |x: i32| f64::from(bar.right - x) / scale;
            found = Some(Argus { near: from_right(argus.right), far: from_right(argus.left) });
        }
    });
    found
}

// ───────────── XAML ─────────────

/// 掛漸層玻璃用的空元件。
const HOST: &str = r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" HorizontalAlignment="Right" IsHitTestVisible="False"/>"#;

/// 備用的圓角玻璃：背後模糊（AcrylicBrush）＋一圈高光邊框＋上緣的反光。
/// 顏色格式是 #透明度紅綠藍。
fn capsule(shade: u8, light: bool) -> String {
    let (tint, rim, sheen) = if light {
        ("F6F6F8", ["D0", "60", "90"], "50")
    } else {
        ("121216", ["99", "2A", "57"], "29")
    };
    let strength = u32::from(shade.min(100));

    let mut x = String::new();
    let mut add = |parts: &[&str]| parts.iter().for_each(|part| x.push_str(part));
    add(&[
        r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" "#,
        r#"HorizontalAlignment="Right" Margin="0,3,5,3" CornerRadius="12" BorderThickness="1" "#,
        r#"IsHitTestVisible="False"><Border.BorderBrush>"#,
        r#"<LinearGradientBrush StartPoint="0,0" EndPoint="0,1">"#,
        r##"<GradientStop Offset="0" Color="#"##, rim[0], r#"FFFFFF"/>"#,
        r##"<GradientStop Offset="0.5" Color="#"##, rim[1], r#"FFFFFF"/>"#,
        r##"<GradientStop Offset="1" Color="#"##, rim[2], r#"FFFFFF"/>"#,
        r#"</LinearGradientBrush></Border.BorderBrush><Border.Background>"#,
        r##"<AcrylicBrush BackgroundSource="Backdrop" TintColor="#"##, tint,
        r#"" TintOpacity="0.3" TintLuminosityOpacity=""#, &percent(strength),
        // 系統關閉透明效果時會改用這個單色
        r##"" FallbackColor="#"##, &alpha(strength), tint, r#""/></Border.Background>"#,
        r#"<Border CornerRadius="11"><Border.Background>"#,
        r#"<LinearGradientBrush StartPoint="0,0" EndPoint="0,1">"#,
        r##"<GradientStop Offset="0" Color="#"##, sheen, r#"FFFFFF"/>"#,
        r##"<GradientStop Offset="0.5" Color="#00FFFFFF"/>"##,
        r#"</LinearGradientBrush></Border.Background></Border></Border>"#,
    ]);
    x
}

/// 70 → "0.70"
fn percent(value: u32) -> String {
    if value >= 100 {
        return String::from("1");
    }
    let mut text = String::from("0.");
    text.push((b'0' + (value / 10) as u8) as char);
    text.push((b'0' + (value % 10) as u8) as char);
    text
}

/// 不透明度（%）轉成顏色開頭的兩位十六進位，例如 100 → "FF"
fn alpha(percent: u32) -> String {
    let value = percent.min(100) * 255 / 100;
    [value / 16, value % 16].into_iter().filter_map(|digit| char::from_digit(digit, 16)).collect()
}
