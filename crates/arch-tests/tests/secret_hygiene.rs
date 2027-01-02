#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-10`: Secret hygiene and `jiff`/`chrono_tz` isolation to `tf-core::time` (`tf-p0-f3-t4`).

#[path = "common/mod.rs"]
mod common;

use std::fs;

use quote::ToTokens;
use syn::visit::{self, Visit};
use syn::{ItemMod, ItemStruct};

const SECRET_FIELD_NAMES: &[&str] = &[
    "api_key",
    "api_secret",
    "client_secret",
    "password",
    "current_password",
    "new_password",
    "recovery_code",
    "passphrase",
    "mpin",
    "totp_seed",
    "totp_secret",
    "access_token",
    "refresh_token",
    "webhook_secret",
    "bot_token",
    "share",
    "root_token",
];

// Existing CLI config structs explicitly documented outside tf-* crates.
const ALLOWLISTED_STRUCTS: &[(&str, &str)] = &[("crates/xtask/src/main.rs", "Cli")];

#[derive(Default)]
struct SecretFieldVisitor {
    rel_path: String,
    violations: Vec<String>,
}

impl<'ast> Visit<'ast> for SecretFieldVisitor {
    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        if common::is_cfg_test(&node.attrs) {
            return;
        }
        visit::visit_item_mod(self, node);
    }

    fn visit_item_struct(&mut self, node: &'ast ItemStruct) {
        if common::is_cfg_test(&node.attrs) {
            return;
        }
        let sname = node.ident.to_string();
        if ALLOWLISTED_STRUCTS
            .iter()
            .any(|(p, s)| self.rel_path == *p && sname == *s)
        {
            return;
        }
        for field in &node.fields {
            if let Some(ident) = &field.ident {
                let fname = ident.to_string();
                let ty = field.ty.to_token_stream().to_string().replace(' ', "");
                let is_raw_string = ty == "String" || ty == "Option<String>";
                if is_raw_string && SECRET_FIELD_NAMES.contains(&fname.as_str()) {
                    self.violations.push(format!(
                        "struct `{sname}` field `{fname}` uses raw `{ty}` instead of SecretString"
                    ));
                }
            }
        }
    }
}

#[test]
fn arch_10_secrets_and_timezone_deps_hygienic() {
    let root = common::workspace_root();
    let mut errors = Vec::new();

    for dir in ["crates", "services"] {
        let mut files = Vec::new();
        common::collect_rs_files(&root.join(dir), &mut files);
        for file in files {
            let rel = file
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if rel.starts_with("crates/arch-tests/") || rel.starts_with("crates/xtask/") {
                continue;
            }
            let src = fs::read_to_string(&file).unwrap();
            if !rel.starts_with("crates/tf-core/src/time.rs")
                && (src.contains("use jiff::") || src.contains("use chrono_tz::"))
            {
                errors.push(format!(
                    "{rel}: direct jiff/chrono_tz import outside tf-core::time"
                ));
            }
            let parsed = syn::parse_file(&src).unwrap();
            let mut v = SecretFieldVisitor {
                rel_path: rel.clone(),
                violations: Vec::new(),
            };
            v.visit_file(&parsed);
            for err in v.violations {
                errors.push(format!("{rel}: {err}"));
            }
        }
    }

    assert!(
        errors.is_empty(),
        "ARCH-10 secret/time hygiene violations:\n{}",
        errors.join("\n")
    );
}

#[test]
fn arch_10_negative_fixture_catches_raw_secret_field() {
    let bad = syn::parse_file("pub struct BrokerCfg { pub api_secret: String }").unwrap();
    let mut v = SecretFieldVisitor {
        rel_path: "crates/tf-brokers/src/lib.rs".to_owned(),
        violations: Vec::new(),
    };
    v.visit_file(&bad);
    assert_eq!(v.violations.len(), 1, "got {:?}", v.violations);
}
