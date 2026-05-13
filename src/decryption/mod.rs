#![allow(dead_code)]

use std::cell::RefCell;

thread_local! {
    static DECODE_BUFFER: RefCell<[u8; 256]> = RefCell::new([0u8; 256]);
    static BUFFER_VALID: RefCell<bool> = RefCell::new(false);
}

pub fn make_key(strings: &[&str], _build: i32) -> Vec<u8> {
    let mut key_bytes: Vec<u8> = Vec::new();
    for string in strings {
        for character in string.chars() {
            let low_byte  = (character as u32 & 0xFF) as u8;
            let high_byte = ((character as u32 >> 8) & 0xFF) as u8;
            if low_byte  != 0 { key_bytes.push(low_byte); }
            if high_byte != 0 { key_bytes.push(high_byte); }
        }
    }
    pad_and_checksum_key(&mut key_bytes);
    init_decryption_table(&key_bytes);
    key_bytes
}

fn pad_and_checksum_key(data: &mut Vec<u8>) {
    let original_length = data.len();
    let checksum: u8 = data.iter().fold(0u8, |accumulator, &byte| accumulator.wrapping_add(byte));
    data.resize(128, 0);
    data.resize(256, 0);
    if original_length < 255 {
        data[original_length + 1] = checksum.wrapping_mul(2);
    }
}

pub fn init_decryption_table(key: &[u8]) {
    DECODE_BUFFER.with(|buffer| {
        let mut buffer = buffer.borrow_mut();
        for index in 0..256usize {
            buffer[index] = index as u8;
        }
        let mut swap_index: u8 = 0;
        let mut key_position: usize = 0;
        for index in 0..256usize {
            if key[key_position] == 0 { key_position = 0; }
            swap_index = swap_index.wrapping_add(key[key_position].wrapping_add(buffer[index]));
            key_position += 1;
            buffer.swap(swap_index as usize, index);
        }
    });
    BUFFER_VALID.with(|valid| *valid.borrow_mut() = true);
}

pub fn transform_chunk(chunk: &mut [u8]) -> bool {
    let is_valid = BUFFER_VALID.with(|valid| *valid.borrow());
    if !is_valid { return false; }

    DECODE_BUFFER.with(|buffer| {
        let mut temp_buffer = *buffer.borrow();
        let mut stream_index: u8 = 0;
        let mut swap_index: u8 = 0;
        for byte in chunk.iter_mut() {
            stream_index = stream_index.wrapping_add(1);
            swap_index = swap_index.wrapping_add(temp_buffer[stream_index as usize]);
            temp_buffer.swap(stream_index as usize, swap_index as usize);
            *byte ^= temp_buffer[(temp_buffer[stream_index as usize].wrapping_add(temp_buffer[swap_index as usize])) as usize];
        }
    });
    true
}

pub fn decode_mode3(
    chunk_data: &[u8],
    chunk_id: i16,
    product_build: i32,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    if chunk_data.len() < 4 {
        return Err("chunk too small for mode3".into());
    }
    let _decompressed_size = u32::from_le_bytes(chunk_data[0..4].try_into().unwrap());
    let mut raw_data = chunk_data[4..].to_vec();

    if (chunk_id & 1) == 1 && product_build > 285 {
        raw_data[0] ^= ((chunk_id as u8) & 0xFF) ^ ((chunk_id >> 8) as u8);
    }

    transform_chunk(&mut raw_data);

    if raw_data.len() < 4 {
        return Err("mode3 raw too small after decrypt".into());
    }
    let compressed_size = u32::from_le_bytes(raw_data[0..4].try_into().unwrap()) as usize;
    let compressed_block = &raw_data[4..4 + compressed_size.min(raw_data.len() - 4)];
    crate::decompressor::decompress_block(compressed_block)
}
