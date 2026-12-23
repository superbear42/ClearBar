//! 漸層玻璃：沒有邊框，從左邊完全透明，往右逐漸變模糊、變深。
//!
//! 由下往上疊四層，每層都有自己的漸層遮罩：
//!   輕度模糊 → 中度模糊 → 重度模糊 → 淡淡的底色
//! 越往右、越往下，疊到的層數越多，看起來就是慢慢霧掉。
use crate::effect::{masked_blur, BACKDROP, MASK};
use crate::png;
use crate::bindings::*;
use alloc::vec::Vec;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicBool, Ordering::SeqCst};
use windows_core::{Interface, Result};
use windows_numerics::Vector2;

/// 整片玻璃是文字區寬度的幾倍，多出來的部分就是左邊淡出的範圍。
pub const SPREAD: f64 = 1.6;

/// 一段漸層：在 `from` 之前是 0，到 `to` 之後是 1，中間平滑過渡。
/// 橫向 0 是玻璃左緣、1 是螢幕右緣；直向 0 是工作列上緣、1 是下緣。
/// 可以超出 0～1，代表邊緣一開始就已經有一點濃度。
#[derive(Clone, Copy)]
struct Ramp {
    from: f32,
    to: f32,
}

struct Layer {
    /// 模糊半徑
    blur: f32,
    across: Ramp,
    down: Ramp,
}

const BLURS: [Layer; 3] = [
    Layer { blur: 2.5, across: Ramp { from: 0.00, to: 0.20 }, down: Ramp { from: -0.30, to: 0.25 } },
    Layer { blur: 8.0, across: Ramp { from: 0.08, to: 0.32 }, down: Ramp { from: -0.15, to: 0.40 } },
    Layer { blur: 22.0, across: Ramp { from: 0.18, to: 0.46 }, down: Ramp { from: 0.00, to: 0.55 } },
];
const TINT_ACROSS: Ramp = Ramp { from: 0.03, to: 0.42 };
const TINT_DOWN: Ramp = Ramp { from: -0.10, to: 0.34 };

/// 遮罩圖的大小，會自動拉伸到實際尺寸。
const WIDTH: u32 = 256;
const HEIGHT: u32 = 48;

/// 遮罩圖載入失敗過，之後就改用別種玻璃。
static BROKEN: AtomicBool = AtomicBool::new(false);

pub fn available() -> bool {
    !BROKEN.load(SeqCst)
}

/// 掛在某個 XAML 元件底下的一組圖層。
pub struct Fade {
    layers: Vec<Visual>,
    /// 圖片要一直留著，通知則是丟掉就取消。
    _images: Vec<(LoadedImageSurface, Option<windows_core::EventRevoker>)>,
}

impl Fade {
    pub fn attach(host: &UIElement, shade: u8, light: bool) -> Result<Self> {
        let compositor = ElementCompositionPreview::GetElementVisual(host)?.cast::<ICompositionObject>()?.Compositor()?;
        let container = compositor.CreateContainerVisual()?;
        let mut fade = Self { layers: Vec::new(), _images: Vec::new() };

        for layer in &BLURS {
            let mask = fade.image(&compositor, |x, y| [255, 255, 255, coverage(x, y, layer.across, layer.down, 1.0)])?;
            let brush = compositor.CreateEffectFactory(&masked_blur(layer.blur)?)?.CreateBrush()?;
            brush.SetSourceParameter(BACKDROP, &compositor.cast::<ICompositor2>()?.CreateBackdropBrush()?)?;
            brush.SetSourceParameter(MASK, &mask)?;
            fade.add(&compositor, &container, &brush.cast()?)?;
        }

        let [r, g, b] = if light { [246, 246, 248] } else { [16, 16, 20] };
        let strength = f32::from(shade.min(100)) * 0.009;
        let tint = fade.image(&compositor, |x, y| [r, g, b, coverage(x, y, TINT_ACROSS, TINT_DOWN, strength)])?;
        fade.add(&compositor, &container, &tint.cast()?)?;

        // 全部成功才掛上去
        ElementCompositionPreview::SetElementChildVisual(host, &container)?;
        Ok(fade)
    }

    fn add(&mut self, compositor: &Compositor, container: &ContainerVisual, brush: &CompositionBrush) -> Result<()> {
        let sprite = compositor.CreateSpriteVisual()?;
        sprite.SetBrush(brush)?;
        let visual: Visual = sprite.cast()?;
        container.Children()?.InsertAtTop(&visual)?;
        self.layers.push(visual);
        Ok(())
    }

    fn image(&mut self, compositor: &Compositor, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Result<CompositionSurfaceBrush> {
        let png = png::encode(WIDTH, HEIGHT, pixel);
        // 系統會自己複製一份內容，png 用完就可以丟
        let memory = unsafe { SHCreateMemStream(png.as_ptr(), png.len() as u32) }
            .ok_or(windows_core::Error::from(windows_core::HRESULT(0x8007000E_u32 as i32)))?;
        let mut stream = null_mut();
        let stream = unsafe {
            CreateRandomAccessStreamOverStream(memory.as_raw(), BSOS_DEFAULT, &IRandomAccessStream::IID, &mut stream).ok()?;
            IRandomAccessStream::from_raw(stream)
        };
        let surface = LoadedImageSurface::StartLoadFromStream(&stream)?;
        let watch = surface.LoadCompleted(|_, result| {
            let status = result.as_ref().and_then(|result| result.Status().ok());
            if status != Some(LoadedImageSourceLoadStatus::Success) && !BROKEN.swap(true, SeqCst) {
                crate::bar::refresh_later();
            }
        });
        let brush = compositor.CreateSurfaceBrushWithSurface(&surface.cast::<ICompositionSurface>()?)?;
        brush.SetStretch(CompositionStretch::Fill)?;
        self._images.push((surface, watch.ok()));
        Ok(brush)
    }

    pub fn resize(&self, width: f64, height: f64) {
        for layer in &self.layers {
            let _ = layer.SetSize(Vector2 { x: width as f32, y: height as f32 });
        }
    }
}

/// 某一點的不透明度（0～255）。
fn coverage(x: u32, y: u32, across: Ramp, down: Ramp, strength: f32) -> u8 {
    let along = |position: u32, size: u32| (position as f32 + 0.5) / size as f32;
    let value = smooth(along(x, WIDTH), across) * smooth(along(y, HEIGHT), down) * strength;
    // 加一點固定的雜點，漸層才不會看到一條一條的色階
    let noise = (x.wrapping_mul(97) ^ y.wrapping_mul(57)).wrapping_mul(0x9E37_79B1) >> 24;
    (value * 255.0 + noise as f32 / 256.0) as u8
}

fn smooth(position: f32, ramp: Ramp) -> f32 {
    let t = ((position - ramp.from) / (ramp.to - ramp.from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
