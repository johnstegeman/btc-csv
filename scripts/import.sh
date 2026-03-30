#!/usr/bin/env bash
# =============================================================================
# Neo4j bulk import for the btc-csv graph.
#
# IMPORTANT: Neo4j must NOT be running when this script executes.
# Stop it first:  sudo systemctl stop neo4j   (or equivalent)
#
# Usage:
#   CSV_DIR=/path/to/csvs [DATABASE=neo4j] [NEO4J_ADMIN=neo4j-admin] ./import.sh
#
# File expectations:
#   Go parser output  (NO header rows):
#     blocks.csv  transactions.csv  addresses.csv
#     before_rel.csv  belongs_to_rel.csv
#
#   Rust btc-csv-fast output (HAS a header row as its first line):
#     outputs.csv  inputs.csv
#     has_output_rel.csv  locked_to_rel.csv
#     has_input_rel.csv  spends_rel.csv
#
# This script always provides a separate header file for every CSV.
# neo4j-admin uses the pattern:  --nodes=Label="header.csv,data.csv"
# where the header file supplies the column definitions and the data
# file supplies all data rows.
#
# For the Rust-generated files the embedded first-row header becomes a bad
# record (the type values such as "amount:long" are not valid longs) and is
# automatically skipped. --bad-tolerance=10 is enough headroom for the 6
# header rows across those files plus any genuine data problems.
# =============================================================================
set -euo pipefail

CSV_DIR="${CSV_DIR:?Set CSV_DIR to the directory containing the CSV files}"
DATABASE="${DATABASE:-neo4j}"
NEO4J_ADMIN="${NEO4J_ADMIN:-neo4j-admin}"

echo "CSV_DIR    : $CSV_DIR"
echo "DATABASE   : $DATABASE"
echo "neo4j-admin: $(command -v "$NEO4J_ADMIN" 2>/dev/null || echo 'NOT FOUND — set NEO4J_ADMIN')"
echo

# ---------------------------------------------------------------------------
# Verify all required CSV files are present
# ---------------------------------------------------------------------------
required=(
    blocks.csv transactions.csv addresses.csv
    before_rel.csv belongs_to_rel.csv
    outputs.csv inputs.csv
    has_output_rel.csv locked_to_rel.csv
    has_input_rel.csv spends_rel.csv
)
missing=0
for f in "${required[@]}"; do
    [[ -f "$CSV_DIR/$f" ]] || { echo "ERROR: missing $CSV_DIR/$f"; missing=1; }
done
[[ $missing -eq 0 ]] || { echo "Aborting — fix missing files above."; exit 1; }

# ---------------------------------------------------------------------------
# Create header files in a temp directory
# ---------------------------------------------------------------------------
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

# Node headers
printf 'hash:ID(Block),height:int\n'               > "$TMP/blocks_hdr.csv"
printf 'txid:ID(Transaction)\n'                    > "$TMP/txs_hdr.csv"
printf 'address:ID(Address)\n'                     > "$TMP/addrs_hdr.csv"
printf 'outputId:ID(Output),amount:long\n'         > "$TMP/outputs_hdr.csv"
printf 'inputId:ID(Input),is_coinbase:boolean\n'   > "$TMP/inputs_hdr.csv"

# Relationship headers
printf ':START_ID(Block),:END_ID(Block)\n'               > "$TMP/before_hdr.csv"
printf ':START_ID(Transaction),:END_ID(Block)\n'         > "$TMP/belongs_hdr.csv"
printf ':START_ID(Transaction),:END_ID(Output)\n'        > "$TMP/has_output_hdr.csv"
printf ':START_ID(Output),:END_ID(Address)\n'            > "$TMP/locked_hdr.csv"
printf ':START_ID(Transaction),:END_ID(Input)\n'         > "$TMP/has_input_hdr.csv"
printf ':START_ID(Input),:END_ID(Output)\n'              > "$TMP/spends_hdr.csv"

# ---------------------------------------------------------------------------
# Run the import
# ---------------------------------------------------------------------------
# --overwrite-destination  replaces an existing database; remove if you want
#                          the command to abort when the database exists.
# --bad-tolerance=10       allows up to 10 unparseable rows to be skipped;
#                          covers the 6 header rows in Rust-generated files.
# ---------------------------------------------------------------------------
"$NEO4J_ADMIN" database import full "$DATABASE" \
    \
    --nodes=Block="$TMP/blocks_hdr.csv,$CSV_DIR/blocks.csv" \
    --nodes=Transaction="$TMP/txs_hdr.csv,$CSV_DIR/transactions.csv" \
    --nodes=Address="$TMP/addrs_hdr.csv,$CSV_DIR/addresses.csv" \
    --nodes=Output="$TMP/outputs_hdr.csv,$CSV_DIR/outputs.csv" \
    --nodes=Input="$TMP/inputs_hdr.csv,$CSV_DIR/inputs.csv" \
    \
    --relationships=NEXT_BLOCK="$TMP/before_hdr.csv,$CSV_DIR/before_rel.csv" \
    --relationships=INCLUDED_IN="$TMP/belongs_hdr.csv,$CSV_DIR/belongs_to_rel.csv" \
    --relationships=HAS_OUTPUT="$TMP/has_output_hdr.csv,$CSV_DIR/has_output_rel.csv" \
    --relationships=LOCKED_TO="$TMP/locked_hdr.csv,$CSV_DIR/locked_to_rel.csv" \
    --relationships=HAS_INPUT="$TMP/has_input_hdr.csv,$CSV_DIR/has_input_rel.csv" \
    --relationships=SPENDS="$TMP/spends_hdr.csv,$CSV_DIR/spends_rel.csv" \
    \
    --overwrite-destination \
    --skip-duplicate-nodes \
    --skip-bad-relationships \
    --bad-tolerance=10 \
    --high-io

echo
echo "Import complete. Start Neo4j and run scripts/schema.cypher to create"
echo "constraints, indexes, and the derived PERFORMS / BENEFITS_TO relationships."
