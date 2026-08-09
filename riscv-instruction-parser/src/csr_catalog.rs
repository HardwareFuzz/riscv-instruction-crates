//! Parsing and serialization of the standard CSR catalog.
//!
//! CSR records retain their Unified DB source identity and expose the fields
//! needed by runtime readable/writable CSR selectors. Unknown or malformed
//! upstream records are errors; catalog generation does not invent addresses.

use riscv_instruction_schema::UnifiedDbSource;
use serde::{Deserialize, Serialize};
use serde_yaml::Value;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use crate::extension_catalog::unified_db_source;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Complete CSR catalog and its exact upstream revision.
pub struct CsrCatalog {
    pub source: UnifiedDbSource,
    pub csrs: Vec<CsrCatalogEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// One normalized CSR definition.
pub struct CsrCatalogEntry {
    pub name: String,
    pub address: u16,
    pub writable: bool,
    pub privilege_mode: String,
    pub length: String,
    pub defined_by_extensions: Vec<String>,
}

/// Parse all standard CSR YAML definitions under a Unified DB checkout.
pub fn parse_csr_catalog(unified_db_root: &Path) -> Result<CsrCatalog, Box<dyn std::error::Error>> {
    let root = unified_db_root.join("spec/std/isa/csr");
    if !root.is_dir() {
        return Err(format!(
            "CSR metadata directory not found under {}",
            unified_db_root.display()
        )
        .into());
    }
    let mut files = Vec::new();
    collect_yaml_files(&root, &mut files)?;
    files.sort();

    let mut csrs = Vec::with_capacity(files.len());
    for path in files {
        let yaml: Value = serde_yaml::from_str(&fs::read_to_string(&path)?)?;
        let Some(mapping) = yaml.as_mapping() else {
            return Err(format!("CSR YAML root is not a mapping: {}", path.display()).into());
        };
        if mapping
            .get(Value::String("kind".to_string()))
            .and_then(Value::as_str)
            != Some("csr")
        {
            continue;
        }
        let get = |key: &str| mapping.get(Value::String(key.to_string()));
        let name = get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("CSR is missing name: {}", path.display()))?
            .to_string();
        let address_u64 = get("address")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("CSR {name} is missing numeric address"))?;
        let address = u16::try_from(address_u64)
            .map_err(|_| format!("CSR {name} address {address_u64:#x} exceeds u16"))?;
        if address > 0x0fff {
            return Err(format!("CSR {name} address {address:#x} exceeds 12 bits").into());
        }
        let writable = get("writable").and_then(Value::as_bool).unwrap_or(false);
        let privilege_mode = get("priv_mode")
            .and_then(Value::as_str)
            .unwrap_or("UNKNOWN")
            .to_string();
        let length = get("length").map(value_text).unwrap_or_default();
        let mut defined_by_extensions = BTreeSet::new();
        if let Some(defined_by) = get("definedBy") {
            collect_extension_names(defined_by, &mut defined_by_extensions);
        }
        csrs.push(CsrCatalogEntry {
            name,
            address,
            writable,
            privilege_mode,
            length,
            defined_by_extensions: defined_by_extensions.into_iter().collect(),
        });
    }
    csrs.sort_by(|left, right| {
        left.address
            .cmp(&right.address)
            .then_with(|| left.name.cmp(&right.name))
    });
    let mut seen_names = BTreeSet::new();
    let mut seen_addresses = BTreeSet::new();
    for csr in &csrs {
        if !seen_names.insert(csr.name.as_str()) {
            return Err(format!("duplicate CSR name `{}`", csr.name).into());
        }
        if !seen_addresses.insert(csr.address) {
            let first = csrs
                .iter()
                .find(|candidate| candidate.address == csr.address && candidate.name != csr.name)
                .map(|candidate| candidate.name.as_str())
                .unwrap_or("<unknown>");
            return Err(format!(
                "duplicate CSR address {:#x}: `{}` and `{}`",
                csr.address, first, csr.name
            )
            .into());
        }
    }

    Ok(CsrCatalog {
        source: unified_db_source(unified_db_root)?,
        csrs,
    })
}

pub fn save_csr_catalog(
    catalog: &CsrCatalog,
    path: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    fs::write(path, serde_json::to_vec_pretty(catalog)?)?;
    Ok(())
}

fn collect_yaml_files(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), std::io::Error> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_yaml_files(&path, files)?;
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("yaml") {
            files.push(path);
        }
    }
    Ok(())
}

fn collect_extension_names(value: &Value, names: &mut BTreeSet<String>) {
    match value {
        Value::Mapping(mapping) => {
            if let Some(extension) = mapping.get(Value::String("extension".to_string())) {
                collect_names_in_extension_predicate(extension, names);
            }
            for (key, child) in mapping {
                if key.as_str() == Some("extension") {
                    continue;
                }
                collect_extension_names(child, names);
            }
        }
        Value::Sequence(sequence) => {
            for child in sequence {
                collect_extension_names(child, names);
            }
        }
        _ => {}
    }
}

fn collect_names_in_extension_predicate(value: &Value, names: &mut BTreeSet<String>) {
    match value {
        Value::Mapping(mapping) => {
            if let Some(name) = mapping
                .get(Value::String("name".to_string()))
                .and_then(Value::as_str)
            {
                names.insert(name.to_string());
            }
            for child in mapping.values() {
                collect_names_in_extension_predicate(child, names);
            }
        }
        Value::Sequence(sequence) => {
            for child in sequence {
                collect_names_in_extension_predicate(child, names);
            }
        }
        _ => {}
    }
}

fn value_text(value: &Value) -> String {
    match value {
        Value::String(value) => value.clone(),
        Value::Number(value) => value.to_string(),
        _ => serde_yaml::to_string(value)
            .unwrap_or_default()
            .trim()
            .to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frozen_unified_db_csr_catalog_is_complete_and_unique() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/riscv-unified-db");
        let catalog = parse_csr_catalog(&root).expect("parse frozen CSR catalog");
        assert_eq!(catalog.csrs.len(), 396);
        assert_eq!(
            catalog.source.commit,
            "79922bb4fdf987be018cd3279a0bef1052ca67ad"
        );
        let mstatus = catalog
            .csrs
            .iter()
            .find(|csr| csr.name == "mstatus")
            .expect("mstatus");
        assert_eq!(mstatus.address, 0x300);
        assert!(mstatus.writable);
        assert!(mstatus.defined_by_extensions.contains(&"Sm".to_string()));
        let mvendorid = catalog
            .csrs
            .iter()
            .find(|csr| csr.name == "mvendorid")
            .expect("mvendorid");
        assert_eq!(mvendorid.address, 0xf11);
        assert!(!mvendorid.writable);

        let mcountinhibit = catalog
            .csrs
            .iter()
            .find(|csr| csr.name == "mcountinhibit")
            .expect("mcountinhibit");
        assert_eq!(mcountinhibit.defined_by_extensions, ["Sm"]);
        assert!(
            catalog
                .csrs
                .iter()
                .flat_map(|csr| &csr.defined_by_extensions)
                .all(|name| name != "HPM_COUNTER_EN" && name != "MCOUNTINHIBIT_IMPLEMENTED"),
            "configuration-parameter names must not leak into extension metadata"
        );
    }
}
