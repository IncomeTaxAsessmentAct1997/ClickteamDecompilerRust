use std::path::Path;

use crate::{
    chunks::package::read_package,
    log,
    reader::ByteReader,
    state::AppState,
};

pub fn read_exe(path: &Path, state: &mut AppState) -> Result<(), Box<dyn std::error::Error>> {
    let mut reader = ByteReader::from_file(path)?;

    calculate_entry_point(&mut reader)?;

    let is_unpacked = !reader.has_memory(1);
    state.unpacked = is_unpacked;

    if is_unpacked {
        let dat_path = path.with_extension("dat");
        reader = ByteReader::from_file(&dat_path)?;
    }

    read_pack_data(&mut reader, state)?;
    read_package(&mut reader, state)?;

    Ok(())
}

pub fn read_ccn(path: &Path, state: &mut AppState) -> Result<(), Box<dyn std::error::Error>> {
    let mut reader = ByteReader::from_file(path)?;

    if reader.has_memory(4) {
        let magic_string = reader.read_ascii(4)?;
        state.unpacked = magic_string == "wwww";
        reader.seek(0)?;
    }

    if state.unpacked {
        read_pack_data(&mut reader, state)?;
    }

    read_package(&mut reader, state)?;

    Ok(())
}

fn calculate_entry_point(reader: &mut ByteReader) -> Result<(), Box<dyn std::error::Error>> {
    if reader.size() < 64 {
        return Err("file too small to be a valid PE".into());
    }

    let mz_signature = reader.read_ascii(2)?;
    if mz_signature != "MZ" {
        return Err(format!("invalid executable signature '{mz_signature}' — not an MZ executable").into());
    }

    reader.seek(60)?;
    let pe_header_offset = reader.read_u16()? as u64;

    if pe_header_offset + 6 >= reader.size() {
        return Err("PE header offset is out of bounds".into());
    }

    reader.seek(pe_header_offset + 6)?;
    let num_sections = reader.read_u16()?;

    reader.skip(240)?;

    let mut end_of_data: u64 = 0;
    let mut reloc_section_end: u64 = 0;

    for _ in 0..num_sections {
        let section_name   = reader.read_ascii_stop(8)?;
        let _virtual_size  = reader.read_u32()?;
        let _virtual_addr  = reader.read_u32()?;
        let raw_data_size  = reader.read_u32()? as u64;
        let raw_data_offset = reader.read_u32()? as u64;
        reader.skip(12)?;
        let _characteristics = reader.read_u32()?;

        let section_end_offset = raw_data_offset + raw_data_size;

        if section_end_offset > end_of_data {
            end_of_data = section_end_offset;
        }
        if section_name == ".reloc" {
            reloc_section_end = section_end_offset;
        }
    }

    let file_size = reader.size();
    end_of_data = end_of_data.min(file_size);

    reader.seek(end_of_data)?;

    if !reader.has_memory(1) && reloc_section_end != end_of_data && reloc_section_end != 0 {
        let clamped_reloc_end = reloc_section_end.min(file_size);
        reader.seek(clamped_reloc_end)?;
    }

    Ok(())
}

fn read_pack_data(
    reader: &mut ByteReader,
    state: &mut AppState,
) -> Result<(), Box<dyn std::error::Error>> {
    const PAME_MAGIC: i32 = 1162690896;
    const PAMU_MAGIC: i32 = 1431126352;
    const MMF2_MAGIC: i32 = 2004318071;
    const FUSION15_MAGIC_A: i32 = 32639;
    const FUSION15_MAGIC_B: i32 = 8748;
    const TGF_MAGIC: i16 = 1;

    if !reader.has_memory(4) {
        return Ok(());
    }

    let peeked_value = reader.peek_i32()?;

    if peeked_value == PAME_MAGIC || peeked_value == PAMU_MAGIC {
        return Ok(());
    }

    if peeked_value == MMF2_MAGIC {
        reader.skip(28)?;
    } else if peeked_value == FUSION15_MAGIC_A || peeked_value == FUSION15_MAGIC_B {
        let saved_position = reader.tell();
        reader.skip(4)?;
        let inner_bytes = reader.read_bytes(4)?;
        reader.seek(saved_position)?;
        if inner_bytes == b"I\x87G\x12" {
            reader.skip(28)?;
        } else {
            state.fusion_version = 1.5;
        }
    } else if reader.peek_i16()? == TGF_MAGIC {
        state.fusion_version = 1.1;
    } else {
        reader.skip(28)?;
    }

    if state.fusion_version > 1.5 || state.fusion_version == 0.0 {
        if !reader.has_memory(4) {
            return Ok(());
        }
        let pack_file_count = reader.read_u32()? as usize;
        for _ in 0..pack_file_count {
            read_pack_file(reader, state)?;
        }
    } else if state.fusion_version > 1.1 {
        loop {
            if !reader.has_memory(4) {
                break;
            }
            let file_type = reader.read_i32()?;
            if file_type == FUSION15_MAGIC_A {
                reader.skip(4)?;
                break;
            }
            read_pack_file(reader, state)?;
        }
    }

    Ok(())
}

fn read_pack_file(
    reader: &mut ByteReader,
    state: &mut AppState,
) -> Result<(), Box<dyn std::error::Error>> {
    let filename_length = reader.read_i16()? as usize;
    let filename = reader.read_yuniversal(filename_length, &mut state.yunicode)?;

    let _decompressed_size = reader.read_i32()?;
    let compressed_size    = reader.read_i32()? as usize;

    if compressed_size == 0 || compressed_size > reader.size() as usize {
        return Err(format!("pack file '{filename}' has implausible size {compressed_size}").into());
    }

    let file_data = reader.read_bytes(compressed_size)?;

    let is_compressed = file_data.len() >= 2 && i16::from_le_bytes([file_data[0], file_data[1]]) == -9608i16;

    log!(
        "New packfile: {} ({})",
        filename,
        if is_compressed { "Compressed" } else { "Uncompressed" }
    );

    if is_compressed {
        let _decompressed_data = crate::decompressor::decompress_block(&file_data)?;
    }

    Ok(())
}
