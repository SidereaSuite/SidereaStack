//! Swift: `CRC32`. CRC-32 with the zlib / PNG polynomial `0xEDB88320`, slicing-by-8 so a 12 MB catalog is checked in a
//! few milliseconds.

const fn build_tables() -> [[u32; 256]; 8] {
    let mut tables = [[0u32; 256]; 8];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut bit = 0;
        while bit < 8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            bit += 1;
        }
        tables[0][n] = c;
        n += 1;
    }
    let mut n = 0;
    while n < 256 {
        let mut c = tables[0][n];
        let mut k = 1;
        while k < 8 {
            c = tables[0][(c & 0xFF) as usize] ^ (c >> 8);
            tables[k][n] = c;
            k += 1;
        }
        n += 1;
    }
    tables
}

static TABLES: [[u32; 256]; 8] = build_tables();

/// The checksum of `data[start..]`.
pub fn checksum(data: &[u8], start: usize) -> u32 {
    let t = &TABLES;
    let mut crc = 0xFFFF_FFFFu32;
    let mut bytes = &data[start.min(data.len())..];
    while let Some((chunk, rest)) = bytes.split_first_chunk::<8>() {
        let one = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) ^ crc;
        let high = t[7][(one & 0xFF) as usize]
            ^ t[6][((one >> 8) & 0xFF) as usize]
            ^ t[5][((one >> 16) & 0xFF) as usize]
            ^ t[4][(one >> 24) as usize];
        let low = t[3][chunk[4] as usize]
            ^ t[2][chunk[5] as usize]
            ^ t[1][chunk[6] as usize]
            ^ t[0][chunk[7] as usize];
        crc = high ^ low;
        bytes = rest;
    }
    for &byte in bytes {
        crc = t[0][((crc ^ u32::from(byte)) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}
