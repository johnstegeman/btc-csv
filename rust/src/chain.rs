use std::collections::HashMap;
use std::path::Path;

use anyhow::{anyhow, Result};
use bitcoin::BlockHash;
use indicatif::{ProgressBar, ProgressStyle};

use crate::blk_file;

const GENESIS: &str = "000000000019d6689c085ae165831e934ff763ae46a2a6c172b3f1b60a8ce26f";

/// Scan all .blk files and return a map of BlockHash → height for every block
/// on the main chain up to (and including) end_height.
///
/// Strategy: collect prev_hash → first-seen-child across all files, then walk
/// forward from genesis. The "first seen" heuristic is correct in the vast
/// majority of cases; Bitcoin Core writes main-chain blocks before orphans.
pub fn build_height_map(blocks_dir: &Path, end_height: u32) -> Result<HashMap<BlockHash, u32>> {
    let files = blk_file::list_blk_files(blocks_dir)?;

    let pb = ProgressBar::new(files.len() as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("[{elapsed_precise}] [{bar:40}] {pos}/{len} files — building chain index")?
            .progress_chars("=> "),
    );

    // Maps prev_hash → first child seen with that prev_hash.
    // Capacity hint: slightly more than end_height to avoid rehashing.
    let mut prev_to_child: HashMap<BlockHash, BlockHash> =
        HashMap::with_capacity(end_height as usize + 1024);

    for path in &files {
        match blk_file::scan_headers(path) {
            Ok(pairs) => {
                for (hash, prev) in pairs {
                    // or_insert keeps the first-seen child, ignoring orphans
                    prev_to_child.entry(prev).or_insert(hash);
                }
            }
            Err(e) => eprintln!("Warning: error scanning {:?}: {}", path, e),
        }
        pb.inc(1);
    }
    pb.finish_with_message("chain index built");

    // Walk from genesis, assigning heights
    let genesis: BlockHash = GENESIS.parse().map_err(|_| anyhow!("invalid genesis constant"))?;
    let mut height_map: HashMap<BlockHash, u32> =
        HashMap::with_capacity(end_height as usize + 1);

    let mut current = genesis;
    for height in 0..=end_height {
        height_map.insert(current, height);
        if height == end_height {
            break;
        }
        match prev_to_child.get(&current) {
            Some(&next) => current = next,
            None => {
                eprintln!(
                    "Warning: chain ended at height {} (target was {}). \
                     Check that all .blk files are present.",
                    height, end_height
                );
                break;
            }
        }
    }

    Ok(height_map)
}
