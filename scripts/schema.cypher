// =============================================================================
// Schema: constraints, indexes, and derived relationships
//
// Run this AFTER the neo4j-admin import and AFTER Neo4j has started.
//
// Usage (cypher-shell):
//   cypher-shell -u neo4j -p <password> -f scripts/schema.cypher
//
// Sections:
//   1. Uniqueness constraints  (also create the primary lookup index)
//   2. Additional range indexes  (for filtering / ordering queries)
//   3. Derived relationships  (PERFORMS, BENEFITS_TO)
// =============================================================================


// =============================================================================
// 1. UNIQUENESS CONSTRAINTS
// =============================================================================

CREATE CONSTRAINT block_hash        IF NOT EXISTS FOR (b:Block)       REQUIRE b.hash      IS UNIQUE;
CREATE CONSTRAINT block_height      IF NOT EXISTS FOR (b:Block)       REQUIRE b.height    IS UNIQUE;
CREATE CONSTRAINT tx_txid           IF NOT EXISTS FOR (t:Transaction) REQUIRE t.txid      IS UNIQUE;
CREATE CONSTRAINT address_address   IF NOT EXISTS FOR (a:Address)     REQUIRE a.address   IS UNIQUE;
CREATE CONSTRAINT output_id         IF NOT EXISTS FOR (o:Output)      REQUIRE o.outputId  IS UNIQUE;
CREATE CONSTRAINT input_id          IF NOT EXISTS FOR (i:Input)       REQUIRE i.inputId   IS UNIQUE;


// =============================================================================
// 2. ADDITIONAL INDEXES
// =============================================================================

// Filter outputs by value (e.g. find large outputs)
CREATE INDEX output_amount      IF NOT EXISTS FOR (o:Output)  ON (o.amount);

// Quickly find coinbase inputs
CREATE INDEX input_is_coinbase  IF NOT EXISTS FOR (i:Input)   ON (i.is_coinbase);


// =============================================================================
// 3. DERIVED RELATIONSHIPS
// =============================================================================
//
// BENEFITS_TO  (Transaction)-[:BENEFITS_TO]->(Address)
//   A transaction benefits an address when it has an output locked to that address.
//   Derived from: (tx)-[:HAS_OUTPUT]->(o)-[:LOCKED_TO]->(a)
//
// PERFORMS  (Address)-[:PERFORMS]->(Transaction)
//   An address performs a transaction when it owns an output that is spent
//   as an input to that transaction.
//   Derived from: (tx)-[:HAS_INPUT]->(i)-[:SPENDS]->(o)-[:LOCKED_TO]->(a)
//
// WARNING: At full blockchain scale (~500M transactions) these queries will
// take many hours. Run them in batches using apoc.periodic.iterate if
// the APOC library is available, or accept the long runtime.
// They are optional — the core graph is fully queryable without them.
// =============================================================================

// --- BENEFITS_TO ---
// Batched with APOC (recommended at scale):
//
// CALL apoc.periodic.iterate(
//   "MATCH (tx:Transaction)-[:HAS_OUTPUT]->(o:Output)-[:LOCKED_TO]->(a:Address) RETURN tx, a",
//   "MERGE (tx)-[:BENEFITS_TO]->(a)",
//   {batchSize: 10000, parallel: false}
// );
//
// Without APOC:
MATCH (tx:Transaction)-[:HAS_OUTPUT]->(o:Output)-[:LOCKED_TO]->(a:Address)
MERGE (tx)-[:BENEFITS_TO]->(a);

// --- PERFORMS ---
// Batched with APOC (recommended at scale):
//
// CALL apoc.periodic.iterate(
//   "MATCH (tx:Transaction)-[:HAS_INPUT]->(i:Input)-[:SPENDS]->(o:Output)-[:LOCKED_TO]->(a:Address) RETURN tx, a",
//   "MERGE (a)-[:PERFORMS]->(tx)",
//   {batchSize: 10000, parallel: false}
// );
//
// Without APOC:
MATCH (tx:Transaction)-[:HAS_INPUT]->(i:Input)-[:SPENDS]->(o:Output)-[:LOCKED_TO]->(a:Address)
MERGE (a)-[:PERFORMS]->(tx);
