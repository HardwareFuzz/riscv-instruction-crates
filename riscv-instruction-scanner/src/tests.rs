use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::{catalog, lookup, scan, verdict};

fn write_fixture(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    fs::create_dir_all(
        path.parent()
            .expect("fixture paths must have a parent directory"),
    )
    .expect("create fixture directory");
    fs::write(path, contents).expect("write fixture source");
}

#[test]
fn path_classification_prefers_vendor_and_recognizes_common_source_roots() {
    assert_eq!(
        scan::classify_path(Path::new("vendor/riscv-tests/asm.S")),
        scan::PathClass::Vendor
    );
    assert_eq!(
        scan::classify_path(Path::new("tests/decoder.sv")),
        scan::PathClass::Tests
    );
    assert_eq!(
        scan::classify_path(Path::new("rtl/core/decoder.sv")),
        scan::PathClass::Core
    );
    assert_eq!(
        scan::classify_path(Path::new("firmware/start.S")),
        scan::PathClass::Software
    );
    assert_eq!(
        scan::classify_path(Path::new("notes/readme.txt")),
        scan::PathClass::Other
    );
}

#[test]
fn catalog_and_lookup_export_the_checked_in_typed_catalog() {
    let temp = TempDir::new().expect("catalog test directory");
    let catalog_dir = temp.path().join("catalog");
    let (extensions, instructions) = catalog::run(&catalog_dir).expect("export catalog CSVs");

    let extension_csv = fs::read_to_string(extensions).expect("read extension CSV");
    let instruction_csv = fs::read_to_string(instructions).expect("read instruction CSV");
    assert!(extension_csv.starts_with("extension,instruction_count"));
    assert!(instruction_csv.starts_with("name,extension,isa_bases"));
    assert!(instruction_csv.contains("vabd.vv,"));
    assert!(instruction_csv.contains("csrrw,"));

    let lookup_csv = temp.path().join("lookup.csv");
    let report = lookup::run(
        vec!["ADD".into(), "fcvt_lu_s".into(), "not.an.opcode".into()],
        Some(&lookup_csv),
    )
    .expect("lookup catalog mnemonics");
    assert_eq!(report.queried, 3);
    assert_eq!(report.matched, 2);

    let lookup_csv = fs::read_to_string(lookup_csv).expect("read lookup CSV");
    assert!(lookup_csv.contains("ADD,add,true"));
    assert!(lookup_csv.contains("fcvt_lu_s,fcvt.lu.s,true"));
    assert!(lookup_csv.contains("not.an.opcode,not.an.opcode,false"));
}

#[test]
fn scan_collects_asm_hdl_and_march_evidence_without_scanning_excluded_noise() {
    let temp = TempDir::new().expect("scan fixture directory");
    let source = temp.path().join("source");
    let output = temp.path().join("output");

    write_fixture(
        &source,
        "rtl/start.S",
        "add x1, x2, x3\nfcvt.lu.s x4, f5\n# -march=rv64im_zba\n",
    );
    write_fixture(
        &source,
        "software/demo.c",
        "void demo(void) { __asm__(\"c.add x8, x9\\n\"); }\n",
    );
    write_fixture(
        &source,
        "rtl/decode.sv",
        "localparam INST_CLMUL = 1;\nADD -> List();\ndecode_r_insn(\"bclr\");\n",
    );
    write_fixture(&source, "tests/noise.S", "sub x1, x2, x3\n");

    let report = scan::run(
        &source,
        &output,
        scan::ScanOptions {
            include_hdl: true,
            exclude: vec!["tests/**".into()],
        },
    )
    .expect("scan mixed source fixture");

    assert_eq!(report.files_scanned, 3);
    assert_eq!(report.hdl_files_scanned, 1);
    assert!(report.instruction_hits >= 5, "expected ASM and HDL hits");

    let instructions = fs::read_to_string(&report.instructions_csv).expect("instruction report");
    assert!(instructions.contains("add,"));
    assert!(instructions.contains("fcvt.lu.s,"));
    assert!(instructions.contains("c.add,"));
    assert!(instructions.contains("clmul,"));
    assert!(instructions.contains("bclr,"));
    assert!(!instructions.contains("sub,"));

    let march = fs::read_to_string(&report.march_csv).expect("march report");
    assert!(march.contains("rv64im_zba"));
    assert!(march.contains("zba"));

    let evidence = fs::read_to_string(&report.evidence_jsonl).expect("evidence JSONL");
    assert!(evidence.contains("\"instruction\":\"add\""));
    assert!(evidence.contains("\"kind\":\"hdl-decode\""));
}

#[test]
fn verdict_merges_scan_evidence_with_manual_override_and_notes() {
    let temp = TempDir::new().expect("verdict fixture directory");
    let scan_dir = temp.path().join("scan");
    fs::create_dir_all(&scan_dir).expect("create scan directory");
    fs::write(
        scan_dir.join("extensions_found.csv"),
        concat!(
            "extension,isa_bases,distinct_instructions,asm_occurrences,hdl_occurrences,core_hits,tests_hits,vendor_hits,evidence_kind,instructions,sample_files\n",
            "M,RV32;RV64,2,2,0,2,0,0,asm,add;mul,rtl/start.S\n"
        ),
    )
    .expect("write scan extension fixture");
    fs::write(
        scan_dir.join("march_flags.csv"),
        concat!(
            "march_string,base,declared_extensions,sample_files\n",
            "rv64im_zba,rv64,m;zba,rtl/start.S\n"
        ),
    )
    .expect("write march fixture");

    let report = verdict::run(verdict::VerdictOptions {
        scan_dir: scan_dir.clone(),
        out_file: None,
        set_specs: vec!["Zba=declared:enabled by platform profile".into()],
    })
    .expect("merge verdict");
    assert_eq!(report.used, 1);
    assert_eq!(report.declared, 1);

    let supported = fs::read_to_string(report.written_to).expect("supported CSV");
    assert!(supported.contains("M,used"));
    assert!(supported.contains("Zba,declared"));
    assert!(supported.contains("enabled by platform profile"));
}
