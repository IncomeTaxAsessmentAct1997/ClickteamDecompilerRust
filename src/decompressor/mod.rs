use flate2::read::{DeflateDecoder, ZlibDecoder};
use std::io::Read;

pub fn decompress_block(data: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    if is_zlib_stream(data) {
        let mut decoder = ZlibDecoder::new(data);
        let mut output = Vec::new();
        decoder.read_to_end(&mut output)?;
        Ok(output)
    } else {
        let mut decoder = DeflateDecoder::new(data);
        let mut output = Vec::new();
        decoder.read_to_end(&mut output)?;
        Ok(output)
    }
}

pub fn decompress(data: &[u8]) -> Result<(Vec<u8>, usize), Box<dyn std::error::Error>> {
    if data.len() < 4 {
        return Err("data too short for decompress header".into());
    }
    let decompressed_size = i32::from_le_bytes(data[0..4].try_into().unwrap()) as usize;

    if data.len() >= 8 {
        let compressed_size = u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize;
        let available_bytes = data.len().saturating_sub(8);
        if compressed_size > 0 && compressed_size <= available_bytes {
            if let Ok(output) = decompress_block(&data[8..8 + compressed_size]) {
                return Ok((output, decompressed_size));
            }
        }
    }

    let output = decompress_block(&data[4..])?;
    Ok((output, decompressed_size))
}

fn is_zlib_stream(data: &[u8]) -> bool {
    if data.len() < 2 {
        return false;
    }
    if data[0] != 0x78 {
        return false;
    }
    matches!(data[1], 0x01 | 0x20 | 0x3F | 0x5E | 0x7D | 0x9C | 0xBB | 0xDA)
}
