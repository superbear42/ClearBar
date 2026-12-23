//! 告訴 Windows 的畫面合成器要做什麼特效：「把背後模糊，再照遮罩淡出」。
//! 合成器只認得實作了這幾個介面的物件，所以要自己描述一次。
use crate::bindings::*;
use core::ffi::c_void;
use windows_core::{implement, interface, IUnknown, Interface, Result, GUID, HRESULT, HSTRING, PCWSTR};

const S_OK: HRESULT = HRESULT(0);
const E_INVALIDARG: HRESULT = HRESULT(0x80070057_u32 as i32);
const E_BOUNDS: HRESULT = HRESULT(0x8000000B_u32 as i32);

// Direct2D 內建特效的識別碼
const GAUSSIAN_BLUR: GUID = GUID::from_u128(0x1feb6d69_2fe6_4ac9_8c58_1d7f93e7a6a5);
const COMPOSITE: GUID = GUID::from_u128(0x48fc9f51_f6ac_48f1_8b58_3b28ac46f76d);

/// 官方中繼資料沒有收錄這個介面，照 windows.graphics.effects.interop.h 宣告。
#[interface("2FC57384-A068-44D7-A331-30982FCF7177")]
unsafe trait IGraphicsEffectD2D1Interop: IUnknown {
    fn GetEffectId(&self, id: *mut GUID) -> HRESULT;
    fn GetNamedPropertyMapping(&self, name: PCWSTR, index: *mut u32, mapping: *mut i32) -> HRESULT;
    fn GetPropertyCount(&self, count: *mut u32) -> HRESULT;
    fn GetProperty(&self, index: u32, value: *mut *mut c_void) -> HRESULT;
    fn GetSource(&self, index: u32, source: *mut *mut c_void) -> HRESULT;
    fn GetSourceCount(&self, count: *mut u32) -> HRESULT;
}

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
enum Effect {
    /// 高斯模糊，數字是模糊半徑。
    Blur(f32, IGraphicsEffectSource),
    /// 只留下遮罩不透明的部分。
    Masked { picture: IGraphicsEffectSource, mask: IGraphicsEffectSource },
}

// 建立之後就不會再改，裡面放的也都是可以跨執行緒使用的系統物件。
unsafe impl Send for Effect {}
unsafe impl Sync for Effect {}

/// 模糊「背後的畫面」，再套上遮罩。用 `BACKDROP`、`MASK` 這兩個名字把實際內容接進來。
pub fn masked_blur(radius: f32) -> Result<IGraphicsEffect> {
    let input = |name| CompositionEffectSourceParameter::Create(name)?.cast::<IGraphicsEffectSource>();
    let blur: IGraphicsEffectSource = Effect::Blur(radius, input(BACKDROP)?).into();
    Ok(Effect::Masked { picture: blur, mask: input(MASK)? }.into())
}

pub const BACKDROP: &str = "backdrop";
pub const MASK: &str = "mask";

impl IGraphicsEffectSource_Impl for Effect_Impl {}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::new())
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    unsafe fn GetEffectId(&self, id: *mut GUID) -> HRESULT {
        write(id, match &**self {
            Effect::Blur(..) => GAUSSIAN_BLUR,
            Effect::Masked { .. } => COMPOSITE,
        })
    }

    // 這是給動畫用的，這裡沒有動畫。
    unsafe fn GetNamedPropertyMapping(&self, _: PCWSTR, _: *mut u32, _: *mut i32) -> HRESULT {
        E_INVALIDARG
    }

    unsafe fn GetPropertyCount(&self, count: *mut u32) -> HRESULT {
        write(count, match &**self {
            Effect::Blur(..) => 3,
            Effect::Masked { .. } => 1,
        })
    }

    unsafe fn GetProperty(&self, index: u32, value: *mut *mut c_void) -> HRESULT {
        const BALANCED: u32 = 1;
        const HARD_EDGE: u32 = 1;
        const DESTINATION_IN: u32 = 3;
        let property = match (&**self, index) {
            (Effect::Blur(radius, _), 0) => PropertyValue::CreateSingle(*radius),
            (Effect::Blur(..), 1) => PropertyValue::CreateUInt32(BALANCED),
            (Effect::Blur(..), 2) => PropertyValue::CreateUInt32(HARD_EDGE),
            (Effect::Masked { .. }, 0) => PropertyValue::CreateUInt32(DESTINATION_IN),
            _ => return E_BOUNDS,
        };
        match property.and_then(|property| property.cast::<IPropertyValue>()) {
            Ok(property) => write(value, property.into_raw()),
            Err(error) => error.code(),
        }
    }

    unsafe fn GetSource(&self, index: u32, source: *mut *mut c_void) -> HRESULT {
        let input = match (&**self, index) {
            (Effect::Blur(_, input), 0) => input,
            (Effect::Masked { picture, .. }, 0) => picture,
            (Effect::Masked { mask, .. }, 1) => mask,
            _ => return E_BOUNDS,
        };
        write(source, input.clone().into_raw())
    }

    unsafe fn GetSourceCount(&self, count: *mut u32) -> HRESULT {
        write(count, match &**self {
            Effect::Blur(..) => 1,
            Effect::Masked { .. } => 2,
        })
    }
}

unsafe fn write<T>(target: *mut T, value: T) -> HRESULT {
    if target.is_null() {
        return E_INVALIDARG;
    }
    target.write(value);
    S_OK
}
