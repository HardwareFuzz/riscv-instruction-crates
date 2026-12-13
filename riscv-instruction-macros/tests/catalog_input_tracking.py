#!/usr/bin/env python3
"""Check that a standalone macro caller tracks BOTH catalogs without help from other code."""

import json
from pathlib import Path
import shutil
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[2]


def main():
    target = ROOT / "target/catalog-input-test"
    target.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="consumer-", dir=target) as directory:
        consumer = Path(directory)
        (consumer / "src").mkdir()
        instructions = json.loads((ROOT / "assets/riscv_instructions.json").read_text())
        addi = next(instruction for instruction in instructions if instruction["name"] == "addi")
        extensions = json.loads((ROOT / "assets/riscv_extensions.json").read_text())
        extensions["extensions"] = [e for e in extensions["extensions"] if e["name"] == "I"]
        (consumer / "instructions.json").write_text(json.dumps([addi]))
        (consumer / "extensions.json").write_text(json.dumps(extensions))
        dependencies = "\n".join(
            f'{name} = {{ path = {json.dumps(str(ROOT / name))} }}'
            for name in ("riscv-instruction-macros", "riscv-instruction-types", "riscv-instruction-schema")
        )
        (consumer / "Cargo.toml").write_text('''[package]
name = "catalog-input-consumer"
version = "0.0.0"
edition = "2024"
[workspace]
[dependencies]
''' + dependencies + '''
serde = { version = "1", features = ["derive"] }
rand = "0.9"
enum-iterator = "2"
[profile.dev]
debug = 0
incremental = true
[profile.dev.package.riscv-instruction-macros]
opt-level = 3
''')
        # Prefer the workspace's already-resolved versions during the initial
        # offline resolution; subsequent builds must not change this lockfile.
        shutil.copy2(ROOT / "Cargo.lock", consumer / "Cargo.lock")
        (consumer / "src/lib.rs").write_text('''pub mod march_util {
    pub struct ExtensionRequirement {
        pub all_of: &'static [&'static str],
        pub none_of: &'static [&'static str],
    }
    pub trait MarchExtension {
        fn requirement_branches(&self) -> &'static [ExtensionRequirement];
    }
    pub fn expand_enabled_rv32_extension_names<T: std::fmt::Display>(extensions: &[T]) -> std::collections::BTreeSet<String> {
        extensions.iter().map(ToString::to_string).collect()
    }
    pub fn expand_enabled_rv64_extension_names<T: std::fmt::Display>(extensions: &[T]) -> std::collections::BTreeSet<String> {
        expand_enabled_rv32_extension_names(extensions)
    }
}
riscv_instruction_macros::generate_separated_riscv_instructions!("instructions.json", "extensions.json");
''')

        def build(label, *, locked=True, success=True, fresh=False):
            command = ["cargo", "build", "--offline", "-vv", "--target-dir", str(target / "artifacts")]
            if locked:
                command.append("--locked")
            result = subprocess.run(command, cwd=consumer, text=True, capture_output=True)
            if (result.returncode == 0) != success:
                raise AssertionError(f"{label}: unexpected build result\n{result.stderr}")
            if not success and "proc macro panicked" not in result.stderr:
                raise AssertionError(f"{label}: failure was not from parsing the changed catalog\n{result.stderr}")
            if fresh and any(line.lstrip().startswith("Running `") for line in result.stderr.splitlines()):
                raise AssertionError(f"{label}: unchanged consumer rebuilt\n{result.stderr}")
            print(f"PASS: {label}", flush=True)

        build("initial consumer", locked=False)
        build("unchanged consumer", fresh=True)
        for name in ("instructions.json", "extensions.json"):
            path = consumer / name
            original = path.read_bytes()
            try:
                path.write_text("{ invalid catalog input")
                build(f"{name} invalidates compilation", success=False)
            finally:
                path.write_bytes(original)
            build(f"restored {name}")
        build("final unchanged consumer", fresh=True)


if __name__ == "__main__":
    main()
