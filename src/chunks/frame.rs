use crate::{
    chunks::{chunk_ids::*, package::init_chunk},
    log,
    reader::ByteReader,
    state::AppState,
};

const CHUNK_FRAME_HANDLE_SUB: u16 = 0x334C;

pub fn read_frame_chunk(
    data: &[u8],
    state: &mut AppState,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut reader = ByteReader::from_bytes(data.to_vec());
    let mut frame_name = String::new();
    let mut frame_handle: Option<i32> = None;

    while reader.has_memory(8) {
        let sub_chunk = match init_chunk(&mut reader, state) {
            Ok(chunk) => chunk,
            Err(_) => break,
        };
        let sub_chunk_id = sub_chunk.id;
        let sub_chunk_name = sub_chunk.name.clone();

        log!("Reading Frame Chunk 0x{:04X} ({})", sub_chunk_id, sub_chunk_name);

        if sub_chunk_id == CHUNK_FRAME_HANDLE_SUB {
            if sub_chunk.data.len() >= 4 {
                frame_handle = Some(i32::from_le_bytes(
                    sub_chunk.data[0..4].try_into().unwrap(),
                ));
            }
        }

        if sub_chunk_id == CHUNK_FRAME_NAME {
            frame_name = read_frame_name(&sub_chunk.data, state.yunicode);
        }

        if sub_chunk_id == CHUNK_LAST {
            break;
        }
    }

    if frame_name.is_empty() {
        frame_name = format!("Frame {}", state.frames.len() + 1);
    }

    match frame_handle {
        Some(handle) => log!("Frame [{}] '{}' found.", handle, frame_name),
        None         => log!("Frame '{}' found.", frame_name),
    }

    state.frames.push(frame_name);

    Ok(())
}

fn read_frame_name(data: &[u8], yunicode: Option<bool>) -> String {
    let mut reader = ByteReader::from_bytes(data.to_vec());
    if yunicode.unwrap_or(false) {
        reader.read_unicode_null_term().unwrap_or_default()
    } else {
        reader.read_ascii_null_term().unwrap_or_default()
    }
}
