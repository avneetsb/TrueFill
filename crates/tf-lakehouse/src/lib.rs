#![forbid(unsafe_code)]
//! TrueFill Medallion lakehouse (Bronze/Silver/Gold Parquet + DataFusion).

use std::sync::Arc;

use arrow::datatypes::{DataType, Field, Metadata, Schema};
use datafusion::execution::context::{SessionConfig, SessionContext};
use datafusion::sql::sqlparser::ast::Statement;
use datafusion::sql::sqlparser::dialect::GenericDialect;
use datafusion::sql::sqlparser::parser::Parser;
use half as _;
use parquet::basic::{Compression, Encoding, ZstdLevel};
use parquet::file::properties::{EnabledStatistics, WriterProperties};
use parquet::schema::types::ColumnPath;
use thiserror::Error;
use tokio as _;
use zstd as _;

/// Errors returned by lakehouse schema, Parquet writer, or read-only query guards.
#[derive(Debug, Error)]
pub enum LakehouseError {
    /// Non-`SELECT` or multi-statement SQL was rejected by the read-only AST guard.
    #[error("only a single SELECT query is permitted")]
    ReadOnlyQueryViolation,
    /// SQL parsing failed.
    #[error("sql parse error: {0}")]
    SqlParse(String),
    /// Parquet writer configuration failed.
    #[error("parquet error: {0}")]
    Parquet(#[from] parquet::errors::ParquetError),
    /// DataFusion query execution failed.
    #[error("datafusion error: {0}")]
    Engine(#[from] datafusion::error::DataFusionError),
}

/// Deterministic Silver L5 option-chain schema using Arrow `60.x` `Metadata`.
#[must_use]
pub fn silver_tick_l5_schema(schema_version: &str, provenance: &str) -> Arc<Schema> {
    let mut field_meta = Metadata::new();
    field_meta.insert("scale", "1e-4");
    field_meta.insert("unit", "INR");

    let mut schema_meta = Metadata::new();
    schema_meta.insert("tf.schema_version", schema_version);
    schema_meta.insert("tf.provenance", provenance);

    let fields = vec![
        Field::new("instrument_key", DataType::UInt64, false),
        Field::new("event_ts_ns", DataType::Int64, false),
        Field::new("bid_px_0", DataType::Int64, false).with_metadata(field_meta.clone()),
        Field::new("ask_px_0", DataType::Int64, false).with_metadata(field_meta),
        Field::new("bid_qty_0", DataType::UInt32, false),
        Field::new("ask_qty_0", DataType::UInt32, false),
    ];

    Arc::new(Schema::new_with_metadata(fields, schema_meta))
}

/// Build Silver Parquet writer properties (Zstd, `DELTA_BINARY_PACKED`, Bloom filter).
pub fn build_silver_writer_props(zstd_level: i32) -> Result<WriterProperties, LakehouseError> {
    let level = ZstdLevel::try_new(zstd_level)?;
    Ok(WriterProperties::builder()
        .set_compression(Compression::ZSTD(level))
        .set_max_row_group_row_count(Some(500_000))
        .set_statistics_enabled(EnabledStatistics::Page)
        .set_bloom_filter_enabled(false)
        .set_column_bloom_filter_enabled(ColumnPath::from("instrument_key"), true)
        .set_column_bloom_filter_fpp(ColumnPath::from("instrument_key"), 0.01)
        .set_column_bloom_filter_max_ndv(ColumnPath::from("instrument_key"), 4_096)
        .set_column_encoding(
            ColumnPath::from("event_ts_ns"),
            Encoding::DELTA_BINARY_PACKED,
        )
        .set_column_encoding(ColumnPath::from("bid_px_0"), Encoding::DELTA_BINARY_PACKED)
        .set_column_encoding(ColumnPath::from("ask_px_0"), Encoding::DELTA_BINARY_PACKED)
        .set_dictionary_enabled(true)
        .set_created_by("truefill-c13-compact-l5-v2".to_owned())
        .build())
}

/// Verify that `sql` parses as strictly one read-only `SELECT` query statement.
pub fn validate_read_only_select(sql: &str) -> Result<(), LakehouseError> {
    let dialect = GenericDialect {};
    let stmts =
        Parser::parse_sql(&dialect, sql).map_err(|e| LakehouseError::SqlParse(e.to_string()))?;
    if stmts.len() != 1 || !matches!(stmts.first(), Some(Statement::Query(_))) {
        return Err(LakehouseError::ReadOnlyQueryViolation);
    }
    Ok(())
}

/// Construct a DataFusion `SessionContext` with Parquet pruning enabled.
#[must_use]
pub fn new_query_context() -> SessionContext {
    let cfg = SessionConfig::new()
        .with_parquet_pruning(true)
        .with_repartition_file_scans(true);
    SessionContext::new_with_config(cfg)
}

/// Execute a validated single `SELECT` query against a registered Parquet table.
pub async fn query_select_row_count(
    ctx: &SessionContext,
    sql: &str,
) -> Result<usize, LakehouseError> {
    validate_read_only_select(sql)?;
    let batches = ctx.sql(sql).await?.collect().await?;
    Ok(batches.iter().map(|b| b.num_rows()).sum())
}

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-lakehouse"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_and_readonly_guard() {
        assert_eq!(crate_name(), "tf-lakehouse");
        let schema = silver_tick_l5_schema("v2", "HIST_REAL");
        assert_eq!(schema.fields().len(), 6);
        assert!(validate_read_only_select("SELECT count(*) FROM ticks").is_ok());
        assert!(validate_read_only_select("DROP TABLE ticks").is_err());
        assert!(validate_read_only_select("SELECT 1; SELECT 2").is_err());
    }
}
