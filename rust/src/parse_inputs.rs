use std::fs::File;
use std::io::{BufWriter, Cursor};
use std::path::Path;

use anyhow::Result;
use bitcoin::{consensus::Decodable, Block};
use csv::WriterBuilder;
use indicatif::{ProgressBar, ProgressStyle};

use crate::{blk_file, chain};

pub fn run(blocks_dir: &Path, end_height: u32, output_dir: &Path) -> Result<()> {
    println!("Pass 1/2: scanning block headers to build chain index...");
    let height_map = chain::build_height_map(blocks_dir, end_height)?;
    println!("  {} blocks indexed on main chain", height_map.len());
    println!();

    println!("Pass 2/2: extracting input data from blocks...");

    let mut w_inputs = make_writer(output_dir, "inputs.csv")?;
    let mut w_has_in = make_writer(output_dir, "has_input_rel.csv")?;
    let mut w_spends = make_writer(output_dir, "spends_rel.csv")?;

    // Neo4j admin import headers
    w_inputs.write_record(&["inputId:ID(Input)", "is_coinbase:boolean"])?;
    w_has_in.write_record(&[":START_ID(Transaction)", ":END_ID(Input)"])?;
    w_spends.write_record(&[":START_ID(Input)", ":END_ID(Output)"])?;

    let files = blk_file::list_blk_files(blocks_dir)?;
    let pb = ProgressBar::new(files.len() as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("[{elapsed_precise}] [{bar:40}] {pos}/{len} files | {msg}")?
            .progress_chars("=> "),
    );

    let mut blocks_processed: u64 = 0;
    let mut inputs_written: u64 = 0;

    for path in &files {
        let mut iter = blk_file::BlkBlockIter::open(path)?;

        while let Some(bytes) = iter.next_block()? {
            let block = match Block::consensus_decode(&mut Cursor::new(&bytes)) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("Warning: failed to parse block: {}", e);
                    continue;
                }
            };

            // Skip blocks not on the main chain or above end_height
            if !height_map.contains_key(&block.block_hash()) {
                continue;
            }

            for tx in &block.txdata {
                let txid = tx.txid().to_string();

                for (i, input) in tx.input.iter().enumerate() {
                    let input_id = format!("{}:{}", txid, i);
                    let is_coinbase = input.previous_output.is_null();

                    // inputs.csv
                    w_inputs.write_record(&[
                        input_id.as_str(),
                        if is_coinbase { "true" } else { "false" },
                    ])?;

                    // has_input_rel.csv  (Transaction → Input)
                    w_has_in.write_record(&[txid.as_str(), input_id.as_str()])?;

                    // spends_rel.csv  (Input → Output) — coinbase inputs have no previous output
                    if !is_coinbase {
                        let output_id = format!(
                            "{}:{}",
                            input.previous_output.txid,
                            input.previous_output.vout
                        );
                        w_spends.write_record(&[input_id.as_str(), output_id.as_str()])?;
                    }

                    inputs_written += 1;
                }
            }
            blocks_processed += 1;
        }

        pb.set_message(format!("{} blocks, {} inputs", blocks_processed, inputs_written));
        pb.inc(1);
    }

    pb.finish_with_message(format!(
        "{} blocks processed, {} inputs written",
        blocks_processed, inputs_written
    ));

    w_inputs.flush()?;
    w_has_in.flush()?;
    w_spends.flush()?;

    println!();
    println!("Done. Written to {:?}:", output_dir);
    println!("  inputs.csv");
    println!("  has_input_rel.csv");
    println!("  spends_rel.csv");

    Ok(())
}

fn make_writer(dir: &Path, name: &str) -> Result<csv::Writer<BufWriter<File>>> {
    let file = File::create(dir.join(name))?;
    Ok(WriterBuilder::new().from_writer(BufWriter::with_capacity(16 * 1024 * 1024, file)))
}
