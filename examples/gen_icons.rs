//! 多规格品牌图标资产导出工具。
//!
//! 复用 `lan_drop::icon::render_crystal_rgba` 生成：
//! - `assets/icons/icon-{32,64,128,256,512}.png`
//! - `assets/icons/icon.ico`（Windows 多分辨率图标：16/24/32/48 经典 32-bit DIB + 64/128/256 PNG）
//! - `assets/icons/icon.icns`（macOS 多分辨率 Apple Icon Image：16~1024px PNG 块）
//!
//! 运行方式：`cargo run --example gen_icons`

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use lan_drop::icon::render_crystal_rgba;

fn encode_png(size: u32, rgba: &[u8]) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, size, size);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Best);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(rgba)?;
    }
    Ok(out)
}

/// 编码 Windows 32-bit BGRA DIB（含透明 AND 掩码），兼容经典 Win32 资源编译器与 NSIS。
fn encode_ico_dib(size: u32, rgba: &[u8]) -> Vec<u8> {
    let w = size as usize;
    let h = size as usize;
    let and_row_bytes = (w.div_ceil(32)) * 4;
    let pixel_bytes = w * h * 4;
    let mask_bytes = and_row_bytes * h;

    let mut buf = Vec::with_capacity(40 + pixel_bytes + mask_bytes);
    // BITMAPINFOHEADER (40 bytes)
    buf.extend_from_slice(&40u32.to_le_bytes()); // biSize
    buf.extend_from_slice(&(size as i32).to_le_bytes()); // biWidth
    buf.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // biHeight (XOR + AND)
    buf.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    buf.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    buf.extend_from_slice(&0u32.to_le_bytes()); // biCompression (BI_RGB)
    buf.extend_from_slice(&((pixel_bytes + mask_bytes) as u32).to_le_bytes()); // biSizeImage
    buf.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    buf.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    buf.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    buf.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant

    // XOR 位图：自底向上，BGRA 顺序
    for y in (0..h).rev() {
        for x in 0..w {
            let idx = (y * w + x) * 4;
            buf.push(rgba[idx + 2]);
            buf.push(rgba[idx + 1]);
            buf.push(rgba[idx]);
            buf.push(rgba[idx + 3]);
        }
    }

    // AND 掩码：自底向上，完全透明像素置 1
    for y in (0..h).rev() {
        let mut row = vec![0u8; and_row_bytes];
        for x in 0..w {
            let alpha = rgba[(y * w + x) * 4 + 3];
            if alpha == 0 {
                row[x / 8] |= 1 << (7 - (x % 8));
            }
        }
        buf.extend_from_slice(&row);
    }

    buf
}

fn write_ico(path: &Path, entries: &[(u32, Vec<u8>)]) -> io::Result<()> {
    let count = entries.len() as u16;
    let mut header = Vec::with_capacity(6 + entries.len() * 16);
    header.extend_from_slice(&0u16.to_le_bytes()); // Reserved
    header.extend_from_slice(&1u16.to_le_bytes()); // Type = 1 (ICO)
    header.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + (entries.len() as u32) * 16;
    for (size, data) in entries {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        header.push(dim); // bWidth
        header.push(dim); // bHeight
        header.push(0); // bColorCount
        header.push(0); // bReserved
        header.extend_from_slice(&1u16.to_le_bytes()); // wPlanes
        header.extend_from_slice(&32u16.to_le_bytes()); // wBitCount
        header.extend_from_slice(&(data.len() as u32).to_le_bytes()); // dwBytesInRes
        header.extend_from_slice(&offset.to_le_bytes()); // dwImageOffset
        offset += data.len() as u32;
    }

    let mut file = File::create(path)?;
    file.write_all(&header)?;
    for (_, data) in entries {
        file.write_all(data)?;
    }
    file.flush()
}

fn write_icns(path: &Path, chunks: &[(&[u8; 4], Vec<u8>)]) -> io::Result<()> {
    let total_len: u32 = 8 + chunks.iter().map(|(_, d)| 8 + d.len() as u32).sum::<u32>();
    let mut file = File::create(path)?;
    file.write_all(b"icns")?;
    file.write_all(&total_len.to_be_bytes())?;
    for (tag, data) in chunks {
        file.write_all(*tag)?;
        let chunk_len = 8 + data.len() as u32;
        file.write_all(&chunk_len.to_be_bytes())?;
        file.write_all(data)?;
    }
    file.flush()
}

fn main() -> io::Result<()> {
    let out_dir = Path::new("assets/icons");
    fs::create_dir_all(out_dir)?;

    // 1. 导出标准 PNG 资产
    let png_sizes = [32u32, 64, 128, 256, 512];
    for &size in &png_sizes {
        let rgba = render_crystal_rgba(size);
        let bytes = encode_png(size, &rgba)?;
        fs::write(out_dir.join(format!("icon-{size}.png")), bytes)?;
    }

    // 2. 导出 Windows .ico 多分辨率图标
    let mut ico_entries = Vec::new();
    for &size in &[16u32, 24, 32, 48] {
        let rgba = render_crystal_rgba(size);
        ico_entries.push((size, encode_ico_dib(size, &rgba)));
    }
    for &size in &[64u32, 128, 256] {
        let rgba = render_crystal_rgba(size);
        ico_entries.push((size, encode_png(size, &rgba)?));
    }
    write_ico(&out_dir.join("icon.ico"), &ico_entries)?;

    // 3. 导出 macOS .icns 多分辨率图标
    let icns_specs: [(&[u8; 4], u32); 7] = [
        (b"icp4", 16),
        (b"icp5", 32),
        (b"icp6", 64),
        (b"ic07", 128),
        (b"ic08", 256),
        (b"ic09", 512),
        (b"ic10", 1024),
    ];
    let mut icns_chunks = Vec::with_capacity(icns_specs.len());
    for (tag, size) in icns_specs {
        let rgba = render_crystal_rgba(size);
        icns_chunks.push((tag, encode_png(size, &rgba)?));
    }
    write_icns(&out_dir.join("icon.icns"), &icns_chunks)?;

    println!("已成功导出全部多规格球形金色魔晶石图标资产至 assets/icons/");
    Ok(())
}
