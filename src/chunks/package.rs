use crate::{
    chunks::{
        chunk_ids,
        chunk_ids::*,
        frame::read_frame_chunk,
    },
    decryption,
    decompressor,
    log,
    reader::ByteReader,
    state::{AppState, ChunkRecord},
    GIT_HASH,
};

const CHUNK_IMAGE_BANK: u16 = 0x6666;

pub fn read_package(
    reader: &mut ByteReader,
    state: &mut AppState,
) -> Result<(), Box<dyn std::error::Error>> {
    if state.fusion_version == 1.1 {
        return Ok(());
    }

    log!("Running build '{}'", GIT_HASH);

    let game_header = reader.read_ascii(4)?;
    state.header = game_header.clone();
    log!("Game Header: {}", game_header);

    let runtime_version    = reader.read_i16()?;
    let runtime_subversion = reader.read_i16()?;
    let product_version    = reader.read_i32()?;
    let product_build      = reader.read_i32()?;

    state.runtime_version    = runtime_version;
    state.runtime_subversion = runtime_subversion;
    state.product_version    = product_version;
    state.product_build      = product_build;

    if runtime_version != 769 {
        if product_build < 280 {
            state.fusion_version = 2.0 + if product_version == 1 { 0.1 } else { 0.0 };
        } else if state.fusion_version == 0.0 {
            state.fusion_version = 2.5;
        }
        log!(
            "Fusion Build: {} (Fusion {:.1})",
            state.product_build, state.fusion_version
        );
    } else {
        state.fusion_version = 1.5;
        log!("Fusion 1.5");
    }

    if state.yunicode.is_none() {
        state.yunicode = Some(game_header != "PAME");
    }

    let mut has_extended_header = false;
    let mut past_last_chunk = false;

    while reader.has_memory(8) {
        let peek_value = reader.peek_i64()?;
        if past_last_chunk && peek_value == 0 {
            break;
        }

        let chunk = init_chunk(reader, state)?;
        let chunk_id   = chunk.id;
        let chunk_name = chunk.name.clone();

        log!("Reading Chunk 0x{:04X} ({})", chunk_id, chunk_name);

        if chunk_name == "UnknownChunk" {
            log!("Unknown Chunk: 0x{:04X}", chunk_id);
        }

        if chunk_id == CHUNK_SEEDED          { state.seeded = true; }
        if chunk_id == CHUNK_PLUS            { state.plus   = true; }
        if chunk_id == CHUNK_EXTENDED_HEADER { has_extended_header = true; }
        if chunk_id == CHUNK_LAST            { past_last_chunk = true; }

        if chunk_id == CHUNK_FRAME && !has_extended_header {
            log!("No ExtendedHeader chunk found, defaulting to a Windows build.");
        }

        if chunk_id == CHUNK_APP_NAME {
            state.app_name = read_string_chunk(&chunk.data, state.yunicode);
        }

        if chunk_id == CHUNK_FRAME_HANDLES {
            let mut handle_reader = ByteReader::from_bytes(chunk.data.clone());
            while handle_reader.has_memory(2) {
                if let Ok(handle) = handle_reader.read_i16() {
                    state.frame_handles.push(handle);
                }
            }
        }

        if chunk_id == CHUNK_FRAME {
            read_frame_chunk(&chunk.data, state)?;
        }

        if chunk_id == CHUNK_IMAGE_BANK {
            log!("Parsing ImageBank ({} bytes)", chunk.data.len());
            state.image_bank.parse(&chunk.data, state.product_build);
            log!("ImageBank: {} images loaded", state.image_bank.images.len());
        }

        state.chunks.push(chunk);
    }

    Ok(())
}

fn read_string_chunk(data: &[u8], yunicode: Option<bool>) -> String {
    let mut reader = ByteReader::from_bytes(data.to_vec());
    if yunicode.unwrap_or(false) {
        reader.read_unicode_null_term().unwrap_or_default()
    } else {
        reader.read_ascii_null_term().unwrap_or_default()
    }
}

pub fn init_chunk(
    reader: &mut ByteReader,
    state: &AppState,
) -> Result<ChunkRecord, Box<dyn std::error::Error>> {
    let id_raw    = reader.read_i16()?;
    let flag      = reader.read_i16()?;
    let byte_size = reader.read_i32()? as usize;

    let raw_bytes = reader.read_bytes(byte_size)?;

    let data: Vec<u8> = if byte_size > 0 {
        match flag {
            0 => raw_bytes.clone(),
            1 => {
                if state.fusion_version > 1.5 {
                    decompressor::decompress(&raw_bytes)
                        .map(|(output, _)| output)
                        .unwrap_or_else(|_| raw_bytes.clone())
                } else {
                    raw_bytes.clone()
                }
            }
            2 => {
                let mut decrypted = raw_bytes.clone();
                decryption::transform_chunk(&mut decrypted);
                decrypted
            }
            3 => decryption::decode_mode3(&raw_bytes, id_raw, state.product_build)
                .unwrap_or_else(|_| raw_bytes.clone()),
            _ => raw_bytes.clone(),
        }
    } else {
        Vec::new()
    };

    let chunk_id   = id_raw as u16;
    let chunk_name = chunk_ids::chunk_name(chunk_id).to_string();

    Ok(ChunkRecord { id: chunk_id, flag, size: byte_size, name: chunk_name, data })
}
