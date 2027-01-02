//! Headless Indian ITR Tax CA Pack CLI (`tf-cli tax export` & `tf-cli tax verify-zip`).
//! Enables offline SHA-256 + Ed25519 signature verification of CA export archives without a server.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::Subcommand;
use ed25519_dalek::{SigningKey, VerifyingKey};
use tf_tax::advance_tax::{AdvanceTaxInput, estimate_advance_tax_and_interest};
use tf_tax::business::compute_business_income;
use tf_tax::export::{CaExportPackInput, build_signed_ca_zip_pack, decode_hex, verify_ca_zip_pack};
use tf_tax::grandfather_112a::{CapitalGainsCalculator, TaxRuleWindow, compute_fy_capital_gains};
use tf_tax::math::validate_fy_label;
use tf_tax::setoff::{CurrentYearHeadIncomes, compute_loss_setoff};
use uuid::Uuid;

/// Subcommands under `tf-cli tax`.
#[derive(Clone, Debug, Subcommand)]
pub enum TaxSubcommand {
    /// Export a signed 8-file CA ZIP pack template/snapshot offline for verification.
    Export {
        /// Financial year label (e.g. `FY2025-26`).
        #[arg(long, default_value = "FY2025-26")]
        fy: String,
        /// Masked PAN label (`ABCDE****F`; raw PANs are rejected).
        #[arg(long, default_value = "ABCDE****F")]
        pan_masked: String,
        /// Output ZIP file path.
        #[arg(long)]
        out: PathBuf,
        /// Optional signing key seed (32-byte hex or passphrase derived via BLAKE3).
        #[arg(long)]
        sign_seed: Option<String>,
    },
    /// Verify SHA-256 digests and optional Ed25519 signature of a downloaded CA ZIP pack.
    VerifyZip {
        /// Path to the `.zip` archive exported from TrueFill.
        #[arg(long)]
        zip: PathBuf,
        /// Optional 64-char hex Ed25519 verifying (public) key.
        #[arg(long)]
        pubkey_hex: Option<String>,
    },
}

/// Runs `tf-cli tax ...` subcommands.
pub fn run(sub: TaxSubcommand, json_out: bool) -> Result<()> {
    match sub {
        TaxSubcommand::Export {
            fy,
            pan_masked,
            out,
            sign_seed,
        } => {
            validate_fy_label(&fy).map_err(|e| anyhow::anyhow!("{e}"))?;
            let fy_start_year = fy
                .strip_prefix("FY")
                .and_then(|s| s.split('-').next())
                .and_then(|y| y.parse::<i32>().ok())
                .unwrap_or(2025);
            let cg = compute_fy_capital_gains(
                &[],
                &CapitalGainsCalculator::default(),
                TaxRuleWindow::Budget2024,
            )
            .map_err(|e| anyhow::anyhow!("{e}"))?;
            let biz = compute_business_income(&[], &[], false, false)
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            let setoff = compute_loss_setoff(
                CurrentYearHeadIncomes {
                    fy_start_year,
                    stcg_paise: 0,
                    ltcg_paise: 0,
                    speculative_paise: 0,
                    non_speculative_paise: 0,
                    current_fy_filed_within_sec_139_1: true,
                },
                &[],
            );
            let adv = estimate_advance_tax_and_interest(&AdvanceTaxInput {
                non_cg_tax_paise: 0,
                cg_tax_by_quarter_paise: [0; 4],
                cg_tax_after_mar15_paise: 0,
                tds_tcs_credit_paise: 0,
                cumulative_paid_by_due_date_paise: [0; 4],
                total_paid_by_mar31_paise: 0,
                sec_234b_months: 0,
            })
            .map_err(|e| anyhow::anyhow!("{e}"))?;

            let signer = sign_seed.map(|seed| {
                let key =
                    blake3::derive_key("truefill tax ca pack ed25519 signer v1", seed.as_bytes());
                SigningKey::from_bytes(&key)
            });

            let input = CaExportPackInput {
                pan_entity_id: Uuid::from_u128(0x0195_0000_0000_7000_8000_0000_0000_0001),
                pan_masked,
                fy_label: fy.clone(),
                version_num: 1,
                rules_hash_hex: blake3::hash(b"truefill-rules-v1").to_hex().to_string(),
                capital_gains: cg,
                business_trades: Vec::new(),
                business_expenses: Vec::new(),
                business_summary: biz,
                setoff,
                advance_tax: adv,
                recon_diffs: Vec::new(),
            };
            let pack = build_signed_ca_zip_pack(&input, signer.as_ref(), false)
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            fs::write(&out, &pack.zip_bytes)
                .with_context(|| format!("failed writing {}", out.display()))?;

            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "status": "exported",
                        "fy_label": fy,
                        "path": out.display().to_string(),
                        "bytes": pack.zip_bytes.len(),
                        "manifest_sha256": pack.manifest.pack_digest_sha256_hex,
                        "ed25519_signature_hex": pack.manifest.ed25519_signature_hex,
                    }))?
                );
            } else {
                println!(
                    "Exported CA ZIP pack {} ({} bytes, manifest={})",
                    out.display(),
                    pack.zip_bytes.len(),
                    pack.manifest.pack_digest_sha256_hex
                );
            }
            Ok(())
        }
        TaxSubcommand::VerifyZip { zip, pubkey_hex } => {
            let bytes =
                fs::read(&zip).with_context(|| format!("failed reading {}", zip.display()))?;
            let verifying_key = match pubkey_hex {
                Some(hex) => {
                    let raw = decode_hex(hex.trim())
                        .ok_or_else(|| anyhow::anyhow!("invalid pubkey_hex"))?;
                    if raw.len() != 32 {
                        bail!(
                            "pubkey_hex must decode to exactly 32 bytes (got {})",
                            raw.len()
                        );
                    }
                    let mut arr = [0u8; 32];
                    arr.copy_from_slice(&raw);
                    Some(
                        VerifyingKey::from_bytes(&arr)
                            .map_err(|e| anyhow::anyhow!("invalid Ed25519 pubkey: {e}"))?,
                    )
                }
                None => None,
            };

            let report = verify_ca_zip_pack(&bytes, None, verifying_key.as_ref())
                .map_err(|e| anyhow::anyhow!("CA ZIP verification failed: {e}"))?;
            if json_out {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!(
                    "VERIFIED {}: files={}, digest_ok={}, ed25519_valid={:?}",
                    zip.display(),
                    report.file_count,
                    report.all_digests_valid,
                    report.ed25519_valid
                );
            }
            Ok(())
        }
    }
}
