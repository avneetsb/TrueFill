//! Embedded DataFusion `56.0.0` read-only SQL query engine with AST-level `SELECT`-only guard
//! (`ERR_UNSAFE_SQL`), `15 s` query timeout, and partitioned Parquet registration (`tf-p1-f6-t5`).

use std::path::Path;
use std::time::Duration;

use arrow::array::RecordBatch;
use datafusion::execution::context::{SessionConfig, SessionContext};
use datafusion::prelude::ParquetReadOptions;
use datafusion::sql::sqlparser::ast::{SetExpr, Statement};
use datafusion::sql::sqlparser::dialect::GenericDialect;
use datafusion::sql::sqlparser::parser::Parser;
use thiserror::Error;

/// Default maximum query execution time (`15 s`).
pub const DEFAULT_QUERY_TIMEOUT: Duration = Duration::from_secs(15);

/// Errors emitted by [`LakehouseQueryEngine`].
#[derive(Debug, Error)]
pub enum QueryError {
    /// SQL statement rejected by AST `SELECT`-only guard (`400 ERR_UNSAFE_SQL`).
    #[error("ERR_UNSAFE_SQL: only a single read-only SELECT query is permitted")]
    UnsafeSql,
    /// SQL failed to parse.
    #[error("ERR_UNSAFE_SQL: sql parse failure: {0}")]
    ParseFailed(String),
    /// Query exceeded configured wall-clock timeout.
    #[error("query execution exceeded timeout ({} ms)", .0.as_millis())]
    TimedOut(Duration),
    /// DataFusion execution or registration failure.
    #[error("datafusion error: {0}")]
    DataFusion(#[from] datafusion::error::DataFusionError),
}

/// AST-level verification ensuring `sql` parses into strictly one read-only `SELECT` query
/// (no DDL/DML, no `COPY`, no `EXPLAIN ANALYZE` write side-effects, no stacked statements).
pub fn verify_select_only_ast(sql: &str) -> Result<(), QueryError> {
    let dialect = GenericDialect {};
    let stmts =
        Parser::parse_sql(&dialect, sql).map_err(|e| QueryError::ParseFailed(e.to_string()))?;
    if stmts.len() != 1 {
        return Err(QueryError::UnsafeSql);
    }
    let Some(Statement::Query(query)) = stmts.first() else {
        return Err(QueryError::UnsafeSql);
    };
    if !query.locks.is_empty() {
        return Err(QueryError::UnsafeSql);
    }
    match query.body.as_ref() {
        SetExpr::Select(_) | SetExpr::SetOperation { .. } | SetExpr::Values(_) => Ok(()),
        _ => Err(QueryError::UnsafeSql),
    }
}

/// Read-only embedded DataFusion query engine for Silver/Gold Parquet tables.
pub struct LakehouseQueryEngine {
    ctx: SessionContext,
    timeout: Duration,
}

impl Default for LakehouseQueryEngine {
    fn default() -> Self {
        Self::new(DEFAULT_QUERY_TIMEOUT)
    }
}

impl LakehouseQueryEngine {
    /// Construct a read-only DataFusion engine with Parquet predicate pushdown and `timeout`.
    #[must_use]
    pub fn new(timeout: Duration) -> Self {
        let cfg = SessionConfig::new()
            .with_parquet_pruning(true)
            .with_repartition_file_scans(true);
        Self {
            ctx: SessionContext::new_with_config(cfg),
            timeout,
        }
    }

    /// Register a Silver or Gold Parquet file or partitioned directory as a read-only SQL table.
    pub async fn register_parquet_table(
        &self,
        table_name: &str,
        parquet_path: &Path,
    ) -> Result<(), QueryError> {
        let path_str = parquet_path.to_string_lossy();
        self.ctx
            .register_parquet(table_name, path_str.as_ref(), ParquetReadOptions::default())
            .await?;
        Ok(())
    }

    /// Execute a validated read-only `SELECT` query bounded by [`Self::timeout`].
    pub async fn query_select(&self, sql: &str) -> Result<Vec<RecordBatch>, QueryError> {
        verify_select_only_ast(sql)?;
        let df = tokio::time::timeout(self.timeout, self.ctx.sql(sql))
            .await
            .map_err(|_| QueryError::TimedOut(self.timeout))??;
        let batches = tokio::time::timeout(self.timeout, df.collect())
            .await
            .map_err(|_| QueryError::TimedOut(self.timeout))??;
        Ok(batches)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::silver::{SILVER_NIGHTLY_ZSTD_LEVEL, write_silver_parquet_atomic};
    use chrono::NaiveDate;
    use std::fs;
    use tf_core::market_data::{Provenance, TickL5};
    use uuid::Uuid;

    #[tokio::test]
    async fn reject_non_select() {
        for bad in [
            "DROP TABLE ticks",
            "DELETE FROM ticks WHERE 1=1",
            "INSERT INTO ticks VALUES (1)",
            "UPDATE ticks SET ltp_1e4 = 0",
            "CREATE TABLE evil (x INT)",
            "COPY ticks TO '/tmp/leak.parquet'",
            "SELECT * FROM ticks; DROP TABLE ticks",
            "SELECT * FROM ticks FOR UPDATE",
        ] {
            let err = verify_select_only_ast(bad).expect_err("must reject non-SELECT");
            assert!(
                err.to_string().contains("ERR_UNSAFE_SQL"),
                "unexpected error for `{bad}`: {err}"
            );
        }

        // Verify positive SELECT against real registered Silver Parquet file.
        let root = std::env::temp_dir().join(format!("tf-query-test-{}", Uuid::now_v7()));
        fs::create_dir_all(&root).expect("mkdir");
        let day = NaiveDate::from_ymd_opt(2026, 12, 30).expect("day");
        let tick = TickL5 {
            instrument_key: 42,
            exchange_ts_ns: 1_735_000_000_000_000_000,
            ltp: 2_450_000,
            provenance: Provenance::LiveReal as u8,
            ..TickL5::default()
        };
        let silver = write_silver_parquet_atomic(
            &root,
            "silver/ticks.parquet",
            day,
            "NIFTY",
            &[tick],
            SILVER_NIGHTLY_ZSTD_LEVEL,
        )
        .expect("write silver");

        let engine = LakehouseQueryEngine::default();
        engine
            .register_parquet_table("silver_ticks", &silver.output_path)
            .await
            .expect("register");
        let batches = engine
            .query_select(
                "SELECT instrument_key, ltp_1e4 FROM silver_ticks WHERE instrument_key = 42",
            )
            .await
            .expect("select");
        let total_rows: usize = batches.iter().map(RecordBatch::num_rows).sum();
        assert_eq!(total_rows, 1);

        let _ = fs::remove_dir_all(&root);
    }
}
