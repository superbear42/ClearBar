//! 在記憶體裡做出一張小 PNG，拿來當漸層遮罩。
//! 圖很小（不到 50 KB），所以不壓縮，省下壓縮程式的體積。
use alloc::vec::Vec;

/// 逐點產生 RGBA 圖片。寬 × 高 × 4 不能超過 65,535 位元組（單一區塊的上限）。
pub fn encode(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((height * (width * 4 + 1)) as usize);
    for y in 0..height {
        raw.push(0); // 這一列不做預測
        for x in 0..width {
            raw.extend_from_slice(&pixel(x, y));
        }
    }

    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]); // 每色 8 位元、RGBA

    // zlib 開頭＋一個「未壓縮」區塊＋檢查碼
    let length = raw.len() as u16;
    let mut data = Vec::with_capacity(raw.len() + 11);
    data.extend_from_slice(&[0x78, 0x01, 1]);
    data.extend_from_slice(&length.to_le_bytes());
    data.extend_from_slice(&(!length).to_le_bytes());
    data.extend_from_slice(&raw);
    data.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(data.len() + 57);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    chunk(&mut png, b"IHDR", &header);
    chunk(&mut png, b"IDAT", &data);
    chunk(&mut png, b"IEND", &[]);
    png
}

fn chunk(png: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
    png.extend_from_slice(&(data.len() as u32).to_be_bytes());
    png.extend_from_slice(name);
    png.extend_from_slice(data);
    let mut crc = u32::MAX;
    for byte in name.iter().chain(data) {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    png.extend_from_slice(&(!crc).to_be_bytes());
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for byte in data {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    b << 16 | a
}
