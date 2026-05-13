#![allow(dead_code)]

use crate::image_bank::ImageBank;

pub struct ChunkRecord {
    pub id: u16,
    pub flag: i16,
    pub size: usize,
    pub name: String,
    pub data: Vec<u8>,
}

#[derive(Default)]
pub struct AppState {
    pub header: String,
    pub runtime_version: i16,
    pub runtime_subversion: i16,
    pub product_version: i32,
    pub product_build: i32,
    pub fusion_version: f32,
    pub yunicode: Option<bool>,
    pub unpacked: bool,
    pub seeded: bool,
    pub plus: bool,
    pub chunks: Vec<ChunkRecord>,
    pub frames: Vec<String>,
    pub frame_handles: Vec<i16>,
    pub app_name: String,
    pub image_bank: ImageBank,
}

impl AppState {
    pub fn init_fusion_version(&mut self) {
        if self.runtime_version != 769 {
            if self.product_build < 280 {
                self.fusion_version =
                    2.0 + if self.product_version == 1 { 0.1 } else { 0.0 };
            } else {
                self.fusion_version = 2.5;
            }
        } else {
            self.fusion_version = 1.5;
        }
    }

    pub fn is_yunicode(&self) -> bool {
        self.yunicode.unwrap_or(false)
    }
}
