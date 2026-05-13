use crate::reader::ByteReader;
use indicatif::{ProgressBar, ProgressStyle};
use rayon::prelude::*;
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    sync::Arc,
};

#[derive(Default, Clone)]
pub struct ImageFlags {
    pub value: u8,
}

impl ImageFlags {
    pub fn rle(&self)     -> bool { self.value & 0b0000_0001 != 0 }
    pub fn rlew(&self)    -> bool { self.value & 0b0000_0010 != 0 }
    pub fn rlet(&self)    -> bool { self.value & 0b0000_0100 != 0 }
    pub fn lzx(&self)     -> bool { self.value & 0b0000_1000 != 0 }
    pub fn alpha(&self)   -> bool { self.value & 0b0001_0000 != 0 }
    pub fn rgba(&self)    -> bool { self.value & 0b1000_0000 != 0 }
    pub fn any_rle(&self) -> bool { self.rle() || self.rlew() || self.rlet() }
}

#[allow(dead_code)]
#[derive(Clone)]
pub struct FusionImage {
    pub handle:         u32,
    pub width:          u16,
    pub height:         u16,
    pub graphic_mode:   u8,
    pub flags:          ImageFlags,
    pub hotspot_x:      i16,
    pub hotspot_y:      i16,
    pub action_point_x: i16,
    pub action_point_y: i16,
    pub transparent:    [u8; 4],
    pub data:           Vec<u8>,
}

impl FusionImage {
    pub fn to_rgba(&self) -> Option<Vec<u8>> {
        let width  = self.width as usize;
        let height = self.height as usize;
        if width == 0 || height == 0 {
            return None;
        }
        // Guard against overflow before any vec allocation
        width.checked_mul(height)?.checked_mul(4)?;
        match self.graphic_mode {
            4 => Some(self.mode4_to_rgba()),
            6 => Some(self.mode6_to_rgba()),
            7 => Some(self.mode7_to_rgba()),
            8 => Some(self.mode8_to_rgba()),
            _ => None,
        }
    }

    fn mode4_to_rgba(&self) -> Vec<u8> {
        let width  = self.width as usize;
        let height = self.height as usize;
        let mut output = vec![0u8; width * height * 4];
        let use_rle = self.flags.any_rle();

        let row_padding = (width * 3) % 2;

        let mut position = 0usize;
        let mut run_count: usize = 0;
        let mut in_run_loop = false;
        let mut in_run_cmd  = false;

        if use_rle {
            if position < self.data.len() {
                let first_byte = self.data[position]; position += 1;
                if first_byte > 128       { run_count = (first_byte - 128) as usize; in_run_cmd = true; }
                else if first_byte == 0   { in_run_loop = true; }
                else                      { run_count = first_byte as usize; }
            }
        }

        let mut red = 0u8; let mut green = 0u8; let mut blue = 0u8;

        for pixel_y in 0..height {
            for pixel_x in 0..width {
                if !use_rle || !in_run_loop || in_run_cmd {
                    if position + 2 < self.data.len() {
                        red   = self.data[position];
                        green = self.data[position + 1];
                        blue  = self.data[position + 2];
                        position += 3;
                    }
                    in_run_loop = true;
                }

                let pixel_offset = (pixel_y * width + pixel_x) * 4;
                output[pixel_offset]     = red;
                output[pixel_offset + 1] = green;
                output[pixel_offset + 2] = blue;
                output[pixel_offset + 3] = 255;

                if !self.flags.alpha() {
                    if red   == self.transparent[2]
                        && green == self.transparent[1]
                        && blue  == self.transparent[0]
                    {
                        output[pixel_offset + 3] = 0;
                    }
                }

                if use_rle {
                    if run_count > 0 { run_count -= 1; }
                    if run_count == 0 {
                        if position < self.data.len() {
                            let next_byte = self.data[position]; position += 1;
                            in_run_cmd = false; in_run_loop = false;
                            if next_byte > 128     { run_count = (next_byte - 128) as usize; in_run_cmd = true; }
                            else if next_byte == 0 { in_run_loop = true; }
                            else                   { run_count = next_byte as usize; }
                        }
                    }
                }
            }
            position += row_padding * 3;
        }

        if self.flags.alpha() {
            let alpha_row_padding = (4 - (width % 4)) % 4;
            for pixel_y in 0..height {
                for pixel_x in 0..width {
                    if position < self.data.len() {
                        output[(pixel_y * width + pixel_x) * 4 + 3] = self.data[position];
                        position += 1;
                    }
                }
                position += alpha_row_padding;
            }
        }

        output
    }

    fn mode6_to_rgba(&self) -> Vec<u8> {
        let width  = self.width as usize;
        let height = self.height as usize;
        let mut output = vec![0u8; width * height * 4];
        let use_rle = self.flags.any_rle();
        let row_padding = (width * 2) % 2;

        let mut position = 0usize;
        let mut run_count: usize = 0;
        let mut in_run_loop = false;
        let mut in_run_cmd  = false;
        let mut red = 0u8; let mut green = 0u8; let mut blue = 0u8;

        if use_rle && position < self.data.len() {
            let first_byte = self.data[position]; position += 1;
            if first_byte > 128     { run_count = (first_byte - 128) as usize; in_run_cmd = true; }
            else if first_byte == 0 { in_run_loop = true; }
            else                    { run_count = first_byte as usize; }
        }

        for pixel_y in 0..height {
            for pixel_x in 0..width {
                if !use_rle || !in_run_loop || in_run_cmd {
                    if position + 1 < self.data.len() {
                        let packed = u16::from_le_bytes([self.data[position], self.data[position + 1]]);
                        position += 2;
                        red   = ((packed & 0x7C00) >> 10) as u8 * 8;
                        green = ((packed & 0x03E0) >> 5) as u8 * 8;
                        blue  = (packed & 0x001F) as u8 * 8;
                    }
                    in_run_loop = true;
                }
                let pixel_offset = (pixel_y * width + pixel_x) * 4;
                output[pixel_offset]     = blue;
                output[pixel_offset + 1] = green;
                output[pixel_offset + 2] = red;
                output[pixel_offset + 3] = 255;
                if !self.flags.alpha()
                    && red   == self.transparent[2]
                    && green == self.transparent[1]
                    && blue  == self.transparent[0]
                {
                    output[pixel_offset + 3] = 0;
                }
                if use_rle {
                    if run_count > 0 { run_count -= 1; }
                    if run_count == 0 && position < self.data.len() {
                        let next_byte = self.data[position]; position += 1;
                        in_run_cmd = false; in_run_loop = false;
                        if next_byte > 128     { run_count = (next_byte - 128) as usize; in_run_cmd = true; }
                        else if next_byte == 0 { in_run_loop = true; }
                        else                   { run_count = next_byte as usize; }
                    }
                }
            }
            position += row_padding;
        }
        if self.flags.alpha() { self.append_alpha_plane(&mut output, position); }
        output
    }

    fn mode7_to_rgba(&self) -> Vec<u8> {
        let width  = self.width as usize;
        let height = self.height as usize;
        let mut output = vec![0u8; width * height * 4];
        let use_rle = self.flags.any_rle();
        let row_padding = (width * 2) % 2;

        let mut position = 0usize;
        let mut run_count: usize = 0;
        let mut in_run_loop = false;
        let mut in_run_cmd  = false;
        let mut red = 0u8; let mut green = 0u8; let mut blue = 0u8;

        if use_rle && position < self.data.len() {
            let first_byte = self.data[position]; position += 1;
            if first_byte > 128     { run_count = (first_byte - 128) as usize; in_run_cmd = true; }
            else if first_byte == 0 { in_run_loop = true; }
            else                    { run_count = first_byte as usize; }
        }

        for pixel_y in 0..height {
            for pixel_x in 0..width {
                if !use_rle || !in_run_loop || in_run_cmd {
                    if position + 1 < self.data.len() {
                        let packed = u16::from_le_bytes([self.data[position], self.data[position + 1]]);
                        position += 2;
                        red   = ((packed & 0xF800) >> 11) as u8;
                        green = ((packed & 0x07E0) >> 5) as u8;
                        blue  = (packed & 0x001F) as u8;
                        red   = red   << 3;
                        green = green << 2;
                        blue  = blue  << 3;
                    }
                    in_run_loop = true;
                }
                let pixel_offset = (pixel_y * width + pixel_x) * 4;
                output[pixel_offset]     = blue;
                output[pixel_offset + 1] = green;
                output[pixel_offset + 2] = red;
                output[pixel_offset + 3] = 255;
                if !self.flags.alpha()
                    && red   == self.transparent[2]
                    && green == self.transparent[1]
                    && blue  == self.transparent[0]
                {
                    output[pixel_offset + 3] = 0;
                }
                if use_rle {
                    if run_count > 0 { run_count -= 1; }
                    if run_count == 0 && position < self.data.len() {
                        let next_byte = self.data[position]; position += 1;
                        in_run_cmd = false; in_run_loop = false;
                        if next_byte > 128     { run_count = (next_byte - 128) as usize; in_run_cmd = true; }
                        else if next_byte == 0 { in_run_loop = true; }
                        else                   { run_count = next_byte as usize; }
                    }
                }
            }
            position += row_padding * 2;
        }
        if self.flags.alpha() { self.append_alpha_plane(&mut output, position); }
        output
    }

    fn mode8_to_rgba(&self) -> Vec<u8> {
        let width  = self.width as usize;
        let height = self.height as usize;
        let mut output = vec![0u8; width * height * 4];
        let row_padding = (width * 4) % 2;
        let mut position = 0usize;

        for pixel_y in 0..height {
            for pixel_x in 0..width {
                let pixel_offset = (pixel_y * width + pixel_x) * 4;
                if position + 3 < self.data.len() {
                    let blue_channel  = self.data[position];
                    let green_channel = self.data[position + 1];
                    let red_channel   = self.data[position + 2];
                    let alpha_channel = self.data[position + 3];
                    output[pixel_offset]     = red_channel;
                    output[pixel_offset + 1] = green_channel;
                    output[pixel_offset + 2] = blue_channel;
                    output[pixel_offset + 3] = if self.flags.alpha() || self.flags.rgba() { alpha_channel } else { 255 };
                    position += 4;
                }
            }
            position += row_padding * 4;
        }
        output
    }

    fn append_alpha_plane(&self, output: &mut Vec<u8>, mut position: usize) {
        let width  = self.width as usize;
        let height = self.height as usize;
        let alpha_row_padding = (4 - (width % 4)) % 4;
        for pixel_y in 0..height {
            for pixel_x in 0..width {
                if position < self.data.len() {
                    output[(pixel_y * width + pixel_x) * 4 + 3] = self.data[position];
                    position += 1;
                }
            }
            position += alpha_row_padding;
        }
    }
}

#[derive(Default)]
pub struct ImageBank {
    pub images: Vec<FusionImage>,
}

impl ImageBank {
    pub fn parse(&mut self, data: &[u8], product_build: i32) {
        let mut reader = ByteReader::from_bytes(data.to_vec());
        let image_count = match reader.read_i32() {
            Ok(count) if count >= 0 && count <= 100_000 => count as usize,
            _ => return,
        };

        for _ in 0..image_count {
            if let Ok(image) = parse_image25(&mut reader, product_build) {
                self.images.push(image);
            }
        }
    }
}

fn parse_image25(
    reader: &mut ByteReader,
    product_build: i32,
) -> Result<FusionImage, Box<dyn std::error::Error>> {
    let mut image_handle = reader.read_u32()? as u32;
    if product_build >= 284 {
        image_handle = image_handle.wrapping_sub(1);
    }

    let _decompressed_size = reader.read_i32()?;
    let compressed_size_raw = reader.read_i32()?;
    if compressed_size_raw < 0 || compressed_size_raw as usize > reader.remaining() {
        return Err(format!("implausible compressed_size: {}", compressed_size_raw).into());
    }
    let compressed_size  = compressed_size_raw as usize;
    let compressed_bytes = reader.read_bytes(compressed_size)?;

    let raw_data = crate::decompressor::decompress_block(&compressed_bytes)
        .unwrap_or(compressed_bytes);
    let mut data_reader = ByteReader::from_bytes(raw_data);

    let _checksum     = data_reader.read_i32()?;
    let _references   = data_reader.read_i32()?;
    let pixel_data_size_raw = data_reader.read_i32()?;
    if pixel_data_size_raw < 0 {
        return Err(format!("implausible pixel_data_size: {}", pixel_data_size_raw).into());
    }
    let pixel_data_size = pixel_data_size_raw as usize;

    let image_width   = data_reader.read_i16()? as u16;
    let image_height  = data_reader.read_i16()? as u16;

    // Sanity-check dimensions before we ever try to allocate
    if image_width == 0 || image_height == 0 {
        return Err("zero-dimension image".into());
    }
    let pixel_count = (image_width as usize)
        .checked_mul(image_height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or("image dimensions overflow usize")?;
    if pixel_count > 256 * 1024 * 1024 {
        return Err(format!("image {}x{} is implausibly large", image_width, image_height).into());
    }

    let graphic_mode   = data_reader.read_u8()?;
    let flag_byte      = data_reader.read_u8()?;
    let _reserved      = data_reader.read_i16()?;
    let hotspot_x      = data_reader.read_i16()?;
    let hotspot_y      = data_reader.read_i16()?;
    let action_point_x = data_reader.read_i16()?;
    let action_point_y = data_reader.read_i16()?;
    let transparent_blue  = data_reader.read_u8()?;
    let transparent_green = data_reader.read_u8()?;
    let transparent_red   = data_reader.read_u8()?;
    let transparent_alpha = data_reader.read_u8()?;

    let flags = ImageFlags { value: flag_byte };

    let pixel_data: Vec<u8> = if flags.lzx() {
        let _lzx_decompressed_size = data_reader.read_i32()?;
        let bytes_remaining = data_reader.remaining();
        let block = data_reader.read_bytes(bytes_remaining)?;
        crate::decompressor::decompress_block(&block).unwrap_or(block)
    } else {
        let bytes_to_read = pixel_data_size.min(data_reader.remaining());
        data_reader.read_bytes(bytes_to_read)?
    };

    Ok(FusionImage {
        handle: image_handle,
        width: image_width,
        height: image_height,
        graphic_mode,
        flags,
        hotspot_x,
        hotspot_y,
        action_point_x,
        action_point_y,
        transparent: [transparent_blue, transparent_green, transparent_red, transparent_alpha],
        data: pixel_data,
    })
}

pub fn dump_images(bank: &ImageBank, output_directory: &Path) {
    fs::create_dir_all(output_directory).ok();

    let total_images = bank.images.len() as u64;
    let images_done  = Arc::new(AtomicU64::new(0));

    let progress_bar = ProgressBar::new(total_images);
    progress_bar.set_style(
        ProgressStyle::with_template(
            "Dumping Images {bar:40.cyan/blue} {percent}%"
        )
        .unwrap()
        .progress_chars("━━ "),
    );

    let images_done_clone   = Arc::clone(&images_done);
    let progress_bar_clone  = progress_bar.clone();

    bank.images.par_iter().for_each(|image| {
        if let Some(rgba_data) = image.to_rgba() {
            let output_file = output_directory.join(format!("{}.png", image.handle));
            let image_buffer = image::RgbaImage::from_raw(
                image.width as u32,
                image.height as u32,
                rgba_data,
            );
            if let Some(buffer) = image_buffer {
                buffer.save(&output_file).ok();
            }
        }
        images_done_clone.fetch_add(1, Ordering::Relaxed);
        progress_bar_clone.inc(1);
    });

    progress_bar.finish_and_clear();
}
