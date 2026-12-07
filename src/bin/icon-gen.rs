use std::fs;
use std::io::Write;
use std::path::Path;

use image::imageops::FilterType;
use image::{ExtendedColorType, ImageEncoder, RgbaImage};

fn encode_png(rgba: &RgbaImage) -> anyhow::Result<Vec<u8>> {
    let mut png = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut png);
    encoder.write_image(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
        ExtendedColorType::Rgba8,
    )?;
    Ok(png)
}

fn write_asset(path: &str, bytes: &[u8]) -> anyhow::Result<()> {
    let target = Path::new(path);
    if target.exists() {
        let _ = fs::remove_file(target);
    }
    fs::write(target, bytes)?;
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let source = Path::new("resources/icon-source.png");
    let image = image::open(source)?;
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut images = Vec::new();

    for size in sizes {
        let resized = image
            .resize_exact(size, size, FilterType::Lanczos3)
            .to_rgba8();
        images.push((size, encode_png(&resized)?));
    }

    let mut ico = Vec::new();
    ico.write_all(&0u16.to_le_bytes())?;
    ico.write_all(&1u16.to_le_bytes())?;
    ico.write_all(&(images.len() as u16).to_le_bytes())?;
    let mut offset = 6 + images.len() * 16;
    for (size, png) in &images {
        ico.write_all(&[if *size == 256 { 0 } else { *size as u8 }])?;
        ico.write_all(&[if *size == 256 { 0 } else { *size as u8 }])?;
        ico.write_all(&[0, 0])?;
        ico.write_all(&1u16.to_le_bytes())?;
        ico.write_all(&32u16.to_le_bytes())?;
        ico.write_all(&(png.len() as u32).to_le_bytes())?;
        ico.write_all(&(offset as u32).to_le_bytes())?;
        offset += png.len();
    }
    for (_, png) in &images {
        ico.write_all(png)?;
    }
    write_asset("resources/icon.ico", &ico)?;

    let icon_png = image
        .resize_exact(512, 512, FilterType::Lanczos3)
        .to_rgba8();
    write_asset("resources/icon.png", &encode_png(&icon_png)?)?;

    let tray = image.resize_exact(32, 32, FilterType::Lanczos3).to_rgba8();
    let tray_png = encode_png(&tray)?;
    write_asset("resources/tray-light.png", &tray_png)?;
    write_asset("resources/tray-dark.png", &tray_png)?;

    println!("Iconos generados: icon.ico, icon.png, tray-light.png, tray-dark.png");
    Ok(())
}
