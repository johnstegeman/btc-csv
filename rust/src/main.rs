use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

mod blk_file;
mod chain;
mod derive_outputs;
mod parse_inputs;

#[derive(Parser)]
#[command(name = "btc-csv-fast", about = "Extract Bitcoin data to CSV for Neo4j import")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Reshape receives_rel.csv into Output node CSV files.
    ///
    /// Reads the existing receives_rel.csv produced by btc-csv and writes:
    ///   outputs.csv, has_output_rel.csv, locked_to_rel.csv
    DeriveOutputs {
        /// Path to the existing receives_rel.csv
        #[arg(short, long)]
        receives_csv: PathBuf,

        /// Directory to write output CSV files
        #[arg(short, long, default_value = ".")]
        output_dir: PathBuf,
    },

    /// Parse .blk files to produce Input node CSV files.
    ///
    /// Does two sequential passes over the block files:
    ///   Pass 1 (fast): reads only 80-byte headers to build the chain index.
    ///   Pass 2: full block parse for blocks on the main chain up to end_height.
    ///
    /// Writes: inputs.csv, has_input_rel.csv, spends_rel.csv
    ParseInputs {
        /// Directory containing Bitcoin .blk files (e.g. ~/.bitcoin/blocks)
        #[arg(short = 'd', long)]
        blocks_dir: PathBuf,

        /// Process blocks up to and including this height (inclusive)
        #[arg(short = 'e', long)]
        end_height: u32,

        /// Directory to write output CSV files
        #[arg(short, long, default_value = ".")]
        output_dir: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::DeriveOutputs { receives_csv, output_dir } => {
            std::fs::create_dir_all(&output_dir)?;
            derive_outputs::run(&receives_csv, &output_dir)
        }
        Commands::ParseInputs { blocks_dir, end_height, output_dir } => {
            std::fs::create_dir_all(&output_dir)?;
            parse_inputs::run(&blocks_dir, end_height, &output_dir)
        }
    }
}
