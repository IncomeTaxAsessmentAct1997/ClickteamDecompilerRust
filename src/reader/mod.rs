#![allow(dead_code)]

pub mod exe;

use std::io::{self, Cursor, Read, Seek, SeekFrom};

pub struct ByteReader {
    inner: Cursor<Vec<u8>>,
}

impl ByteReader {
    pub fn from_bytes(data: Vec<u8>) -> Self {
        Self { inner: Cursor::new(data) }
    }

    pub fn from_file(path: &std::path::Path) -> io::Result<Self> {
        let data = std::fs::read(path)?;
        Ok(Self::from_bytes(data))
    }

    pub fn tell(&mut self) -> u64 {
        self.inner.position()
    }

    pub fn size(&self) -> u64 {
        self.inner.get_ref().len() as u64
    }

    pub fn has_memory(&mut self, byte_count: u64) -> bool {
        self.size().saturating_sub(self.tell()) >= byte_count
    }

    pub fn remaining(&mut self) -> usize {
        self.size().saturating_sub(self.tell()) as usize
    }

    pub fn seek(&mut self, position: u64) -> io::Result<()> {
        self.inner.seek(SeekFrom::Start(position))?;
        Ok(())
    }

    pub fn skip(&mut self, byte_count: i64) -> io::Result<()> {
        self.inner.seek(SeekFrom::Current(byte_count))?;
        Ok(())
    }

    pub fn read_u8(&mut self) -> io::Result<u8> {
        let mut buffer = [0u8; 1];
        self.inner.read_exact(&mut buffer)?;
        Ok(buffer[0])
    }

    pub fn read_i16(&mut self) -> io::Result<i16> {
        let mut buffer = [0u8; 2];
        self.inner.read_exact(&mut buffer)?;
        Ok(i16::from_le_bytes(buffer))
    }

    pub fn read_u16(&mut self) -> io::Result<u16> {
        let mut buffer = [0u8; 2];
        self.inner.read_exact(&mut buffer)?;
        Ok(u16::from_le_bytes(buffer))
    }

    pub fn read_i32(&mut self) -> io::Result<i32> {
        let mut buffer = [0u8; 4];
        self.inner.read_exact(&mut buffer)?;
        Ok(i32::from_le_bytes(buffer))
    }

    pub fn read_u32(&mut self) -> io::Result<u32> {
        let mut buffer = [0u8; 4];
        self.inner.read_exact(&mut buffer)?;
        Ok(u32::from_le_bytes(buffer))
    }

    pub fn read_i64(&mut self) -> io::Result<i64> {
        let mut buffer = [0u8; 8];
        self.inner.read_exact(&mut buffer)?;
        Ok(i64::from_le_bytes(buffer))
    }

    pub fn peek_i32(&mut self) -> io::Result<i32> {
        let value = self.read_i32()?;
        self.skip(-4)?;
        Ok(value)
    }

    pub fn peek_i16(&mut self) -> io::Result<i16> {
        let value = self.read_i16()?;
        self.skip(-2)?;
        Ok(value)
    }

    pub fn peek_i64(&mut self) -> io::Result<i64> {
        let value = self.read_i64()?;
        self.skip(-8)?;
        Ok(value)
    }

    pub fn read_bytes(&mut self, byte_count: usize) -> io::Result<Vec<u8>> {
        let mut buffer = vec![0u8; byte_count];
        self.inner.read_exact(&mut buffer)?;
        Ok(buffer)
    }

    pub fn read_ascii(&mut self, length: usize) -> io::Result<String> {
        let bytes = self.read_bytes(length)?;
        Ok(bytes.iter().map(|&byte| byte as char).collect())
    }

    pub fn read_ascii_stop(&mut self, length: usize) -> io::Result<String> {
        let start_position = self.tell();
        let bytes = self.read_bytes(length)?;
        let text: String = bytes
            .iter()
            .take_while(|&&byte| byte != 0)
            .map(|&byte| byte as char)
            .collect();
        self.seek(start_position + length as u64)?;
        Ok(text)
    }

    pub fn read_ascii_null_term(&mut self) -> io::Result<String> {
        let mut text = String::new();
        loop {
            if !self.has_memory(1) { break; }
            let byte = self.read_u8()?;
            if byte == 0 { break; }
            text.push(byte as char);
        }
        Ok(text)
    }

    pub fn read_unicode_null_term(&mut self) -> io::Result<String> {
        let mut text = String::new();
        loop {
            if !self.has_memory(2) { break; }
            let code_unit = self.read_u16()?;
            if code_unit == 0 { break; }
            text.push(char::from_u32(code_unit as u32).unwrap_or('?'));
        }
        Ok(text)
    }

    pub fn read_unicode_fixed(&mut self, length: usize) -> io::Result<String> {
        let mut text = String::new();
        for _ in 0..length {
            let code_unit = self.read_u16()?;
            text.push(char::from_u32(code_unit as u32).unwrap_or('?'));
        }
        Ok(text)
    }

    pub fn read_yuniversal(
        &mut self,
        length: usize,
        yunicode: &mut Option<bool>,
    ) -> io::Result<String> {
        if yunicode.is_none() && length > 1 {
            self.skip(1)?;
            let second_byte = self.read_u8()?;
            *yunicode = Some(second_byte == 0);
            self.skip(-2)?;
        }
        if yunicode.unwrap_or(false) {
            self.read_unicode_fixed(length)
        } else {
            self.read_ascii(length)
        }
    }

    pub fn read_auto_yuniversal(
        &mut self,
        yunicode: &mut Option<bool>,
    ) -> io::Result<String> {
        let length = self.read_i16()?;
        self.skip(2)?;
        let length = length as usize;
        if yunicode.is_none() && length > 1 {
            self.skip(1)?;
            let second_byte = self.read_u8()?;
            *yunicode = Some(second_byte == 0);
            self.skip(-2)?;
        }
        if yunicode.unwrap_or(false) {
            self.read_unicode_fixed(length)
        } else {
            self.read_ascii(length)
        }
    }

    pub fn get_ref(&self) -> &[u8] {
        self.inner.get_ref()
    }
}
