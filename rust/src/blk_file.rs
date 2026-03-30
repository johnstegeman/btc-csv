use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

// 0xF9BEB4D9 in little-endian byte order
const MAINNET_MAGIC: u32 = 0xD9B4BEF9;

/// Return a sorted list of all blk?????.dat files in the given directory.
pub fn list_blk_files(blocks_dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(blocks_dir)
        .with_context(|| format!("Cannot read blocks directory {:?}", blocks_dir))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with("blk") && n.ends_with(".dat"))
                .unwrap_or(false)
        })
        .collect();

    if files.is_empty() {
        anyhow::bail!("No blk*.dat files found in {:?}", blocks_dir);
    }

    files.sort();
    Ok(files)
}

fn read_u32_le(file: &mut File) -> io::Result<Option<u32>> {
    let mut buf = [0u8; 4];
    match file.read_exact(&mut buf) {
        Ok(()) => Ok(Some(u32::from_le_bytes(buf))),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
        Err(e) => Err(e),
    }
}

/// Pass 1 helper: scan a single .blk file reading only the 80-byte block
/// headers, seeking past all transaction data. Returns (block_hash, prev_hash)
/// for every block found.
pub fn scan_headers(path: &Path) -> Result<Vec<(bitcoin::BlockHash, bitcoin::BlockHash)>> {
    use bitcoin::block::Header;
    use bitcoin::consensus::Decodable;

    let mut file = File::open(path).with_context(|| format!("Cannot open {:?}", path))?;
    let mut out = Vec::new();

    loop {
        let magic = match read_u32_le(&mut file)? {
            Some(m) => m,
            None => break,
        };

        if magic == 0 {
            break; // zero-padding at end of file
        }
        if magic != MAINNET_MAGIC {
            eprintln!("Warning: unexpected magic 0x{:08X} in {:?} — stopping scan of this file", magic, path);
            break;
        }

        let size = match read_u32_le(&mut file)? {
            Some(s) => s as u64,
            None => break,
        };

        if size < 80 {
            // Truncated or invalid block; skip it entirely
            file.seek(SeekFrom::Current(size as i64))?;
            continue;
        }

        let mut header_bytes = [0u8; 80];
        file.read_exact(&mut header_bytes)?;

        // Seek past the transaction data without reading it
        let tx_bytes = size - 80;
        if tx_bytes > 0 {
            file.seek(SeekFrom::Current(tx_bytes as i64))?;
        }

        let mut cursor = std::io::Cursor::new(&header_bytes[..]);
        match Header::consensus_decode(&mut cursor) {
            Ok(h) => out.push((h.block_hash(), h.prev_blockhash)),
            Err(e) => eprintln!("Warning: failed to decode header in {:?}: {}", path, e),
        }
    }

    Ok(out)
}

/// Pass 2 iterator: yields the raw bytes of each block in a .blk file.
/// The caller is responsible for parsing and filtering by the height map.
pub struct BlkBlockIter {
    reader: BufReader<File>,
    path: PathBuf,
}

impl BlkBlockIter {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).with_context(|| format!("Cannot open {:?}", path))?;
        Ok(Self {
            reader: BufReader::with_capacity(8 * 1024 * 1024, file),
            path: path.to_owned(),
        })
    }

    /// Returns the raw bytes of the next block, or None at end-of-file.
    pub fn next_block(&mut self) -> Result<Option<Vec<u8>>> {
        loop {
            let mut magic_buf = [0u8; 4];
            match self.reader.read_exact(&mut magic_buf) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
                Err(e) => return Err(e.into()),
            }

            let magic = u32::from_le_bytes(magic_buf);
            if magic == 0 {
                return Ok(None); // zero-padding
            }
            if magic != MAINNET_MAGIC {
                eprintln!("Warning: unexpected magic 0x{:08X} in {:?}", magic, self.path);
                return Ok(None);
            }

            let mut size_buf = [0u8; 4];
            match self.reader.read_exact(&mut size_buf) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
                Err(e) => return Err(e.into()),
            }
            let size = u32::from_le_bytes(size_buf) as usize;
            if size == 0 {
                continue;
            }

            let mut data = vec![0u8; size];
            self.reader.read_exact(&mut data)?;
            return Ok(Some(data));
        }
    }
}
