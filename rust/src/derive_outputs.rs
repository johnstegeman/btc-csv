use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::Path;

use anyhow::Result;
use csv::WriterBuilder;
use indicatif::{ProgressBar, ProgressStyle};

pub fn run(receives_csv: &Path, output_dir: &Path) -> Result<()> {
    println!("Reading {:?}...", receives_csv);

    let file = File::open(receives_csv)
        .map_err(|e| anyhow::anyhow!("Cannot open {:?}: {}", receives_csv, e))?;
    let file_size = file.metadata()?.len();

    // Progress bar advances by bytes read
    let pb = ProgressBar::new(file_size);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("[{elapsed_precise}] [{bar:40}] {bytes}/{total_bytes} | {msg}")?
            .progress_chars("=> "),
    );

    let mut w_outputs = make_writer(output_dir, "outputs.csv")?;
    let mut w_has_out = make_writer(output_dir, "has_output_rel.csv")?;
    let mut w_locked  = make_writer(output_dir, "locked_to_rel.csv")?;

    // Neo4j admin import headers
    w_outputs.write_record(&["outputId:ID(Output)", "amount:long"])?;
    w_has_out.write_record(&[":START_ID(Transaction)", ":END_ID(Output)"])?;
    w_locked.write_record(&[":START_ID(Output)", ":END_ID(Address)"])?;

    // receives_rel.csv has no header row; columns are: txid, value, output_nr, address
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(pb.wrap_read(BufReader::with_capacity(16 * 1024 * 1024, file)));

    let mut rows: u64 = 0;
    for result in reader.records() {
        let record = result?;

        let txid      = record.get(0).unwrap_or("");
        let value     = record.get(1).unwrap_or("");
        let output_nr = record.get(2).unwrap_or("");
        let address   = record.get(3).unwrap_or("");

        // outputId must match the format used by parse-inputs:  "{txid}:{output_nr}"
        let output_id = format!("{}:{}", txid, output_nr);

        // outputs.csv
        w_outputs.write_record(&[output_id.as_str(), value])?;

        // has_output_rel.csv  (Transaction → Output)
        w_has_out.write_record(&[txid, output_id.as_str()])?;

        // locked_to_rel.csv  (Output → Address)
        // The original receives_rel.csv includes OP_RETURN / unknown outputs with an
        // empty address string; skip those to avoid importing empty Address nodes.
        if !address.is_empty() {
            w_locked.write_record(&[output_id.as_str(), address])?;
        }

        rows += 1;
        if rows % 1_000_000 == 0 {
            pb.set_message(format!("{} rows", rows));
        }
    }

    pb.finish_with_message(format!("{} rows processed", rows));

    w_outputs.flush()?;
    w_has_out.flush()?;
    w_locked.flush()?;

    println!();
    println!("Done. Written to {:?}:", output_dir);
    println!("  outputs.csv");
    println!("  has_output_rel.csv");
    println!("  locked_to_rel.csv");

    Ok(())
}

fn make_writer(dir: &Path, name: &str) -> Result<csv::Writer<BufWriter<File>>> {
    let file = File::create(dir.join(name))?;
    Ok(WriterBuilder::new().from_writer(BufWriter::with_capacity(16 * 1024 * 1024, file)))
}
