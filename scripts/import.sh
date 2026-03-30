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
# The script expects these files in CSV_DIR:
#   From btc-csv Go parser:  blocks.csv  transactions.csv  addresses.csv
#                            before_rel.csv  belongs_to_rel.csv
#   From btc-csv-fast Rust:  outputs.csv  inputs.csv
#                            has_output_rel.csv  locked_to_rel.csv
#                            has_input_rel.csv  spends_rel.csv
# =============================================================================
set -euo pipefail

CSV_DIR="${CSV_DIR:?Set CSV_DIR to the directory containing the CSV files}"
DATABASE="${DATABASE:-neo4j}"
NEO4J_ADMIN="${NEO4J_ADMIN:-neo4j-admin}"

echo "CSV_DIR    : $CSV_DIR"
echo "DATABASE   : $DATABASE"
echo "neo4j-admin: $(command -v "$NEO4J_ADMIN" || echo 'NOT FOUND — set NEO4J_ADMIN')"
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
    if [[ ! -f "$CSV_DIR/$f" ]]; then
        echo "ERROR: missing $CSV_DIR/$f"
        missing=1
    fi
done
[[ $missing -eq 0 ]] || { echo "Aborting — fix missing files above."; exit 1; }

# ---------------------------------------------------------------------------
# The Go-parser CSV files have no header row.
# Create small header-only files in a temp directory so neo4j-admin can
# use the pattern:  --nodes=Label="header.csv,data.csv"
# ---------------------------------------------------------------------------
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

printf 'hash:ID(Block),height:int\n'                     > "$TMP/blocks_hdr.csv"
printf 'txid:ID(Transaction)\n'                          > "$TMP/txs_hdr.csv"
printf 'address:ID(Address)\n'                           > "$TMP/addrs_hdr.csv"
printf ':START_ID(Block),:END_ID(Block)\n'               > "$TMP/before_hdr.csv"
printf ':START_ID(Transaction),:END_ID(Block)\n'         > "$TMP/belongs_hdr.csv"

# ---------------------------------------------------------------------------
# Run the import
# ---------------------------------------------------------------------------
# Note: --overwrite-destination replaces an existing database.
#       Remove that flag if you want the import to abort instead.
# ---------------------------------------------------------------------------
"$NEO4J_ADMIN" database import full "$DATABASE" \
    \
    --nodes=Block="$TMP/blocks_hdr.csv,$CSV_DIR/blocks.csv" \
    --nodes=Transaction="$TMP/txs_hdr.csv,$CSV_DIR/transactions.csv" \
    --nodes=Address="$TMP/addrs_hdr.csv,$CSV_DIR/addresses.csv" \
    --nodes=Output="$CSV_DIR/outputs.csv" \
    --nodes=Input="$CSV_DIR/inputs.csv" \
    \
    --relationships=NEXT_BLOCK="$TMP/before_hdr.csv,$CSV_DIR/before_rel.csv" \
    --relationships=INCLUDED_IN="$TMP/belongs_hdr.csv,$CSV_DIR/belongs_to_rel.csv" \
    --relationships=HAS_OUTPUT="$CSV_DIR/has_output_rel.csv" \
    --relationships=LOCKED_TO="$CSV_DIR/locked_to_rel.csv" \
    --relationships=HAS_INPUT="$CSV_DIR/has_input_rel.csv" \
    --relationships=SPENDS="$CSV_DIR/spends_rel.csv" \
    \
    --overwrite-destination \
    --skip-duplicate-nodes \
    --skip-bad-relationships \
    --high-io

echo
echo "Import complete. Start Neo4j and run scripts/schema.cypher to create"
echo "constraints, indexes, and the derived PERFORMS / BENEFITS_TO relationships."
