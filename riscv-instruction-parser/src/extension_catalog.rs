//! Unified DB extension metadata and source-identity parsing.
//!
//! Requirement expressions are normalized into the schema's satisfiable
//! `all_of`/`none_of` branches per ISA base. The parser records the checkout's
//! Git remote, branch and exact commit so generated assets are reproducible.

use riscv_instruction_schema::{
    ExtensionCatalog, ExtensionMetadata, ExtensionRequirementBranch, ISABase, ISAExtension,
    UnifiedDbSource,
};
use serde::Deserialize;
use serde_yaml::{Mapping, Value};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug, Deserialize)]
struct YamlExtension {
    name: String,
    #[serde(rename = "type")]
    extension_type: Option<String>,
    #[serde(default)]
    requirements: Option<Value>,
    #[serde(default)]
    versions: Vec<YamlExtensionVersion>,
}

#[derive(Debug, Clone, Deserialize)]
struct YamlExtensionVersion {
    version: String,
    state: Option<String>,
    #[serde(default)]
    requirements: Option<Value>,
}

/// Parse the complete extension catalog from a Unified DB checkout.
pub fn parse_extension_catalog(
    unified_db_root: &Path,
) -> Result<ExtensionCatalog, Box<dyn std::error::Error>> {
    let ext_root = resolve_ext_path(unified_db_root)?;
    let mut files = fs::read_dir(ext_root)?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("yaml"))
        .collect::<Vec<_>>();
    files.sort();

    let mut extensions = Vec::with_capacity(files.len() + 2);
    for path in files {
        let yaml: YamlExtension = serde_yaml::from_str(&fs::read_to_string(path)?)?;
        let selected_version = yaml
            .versions
            .iter()
            .rev()
            .find(|version| version.state.as_deref() == Some("ratified"))
            .or_else(|| yaml.versions.last())
            .cloned();

        let mut requirements = std::collections::BTreeMap::new();
        let mut supported_bases = Vec::new();
        for isa_base in [ISABase::RV32, ISABase::RV64] {
            let mut branches = vec![ExtensionRequirementBranch::default()];
            if let Some(value) = yaml.requirements.as_ref() {
                branches = combine_all(branches, requirement_branches(value, isa_base));
            }
            if let Some(value) = selected_version
                .as_ref()
                .and_then(|version| version.requirements.as_ref())
            {
                branches = combine_all(branches, requirement_branches(value, isa_base));
            }
            canonicalize_branches(&mut branches, &yaml.name);
            if !branches.is_empty() {
                supported_bases.push(isa_base);
                requirements.insert(isa_base, branches);
            }
        }

        extensions.push(ExtensionMetadata {
            name: ISAExtension::new(yaml.name),
            extension_type: yaml.extension_type,
            version: selected_version
                .as_ref()
                .map(|version| version.version.clone()),
            state: selected_version.and_then(|version| version.state),
            supported_bases,
            requirements,
        });
    }

    apply_ratified_relationship_overrides(&mut extensions);
    extensions.sort_by(|left, right| left.name.cmp(&right.name));

    Ok(ExtensionCatalog {
        source: unified_db_source(unified_db_root)?,
        extensions,
    })
}

fn resolve_ext_path(root: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    for candidate in [root.join("arch/ext"), root.join("spec/std/isa/ext")] {
        if candidate.is_dir() {
            return Ok(candidate);
        }
    }
    Err(format!(
        "extension metadata directory not found under {}",
        root.display()
    )
    .into())
}

pub(crate) fn unified_db_source(
    root: &Path,
) -> Result<UnifiedDbSource, Box<dyn std::error::Error>> {
    fn git(root: &Path, args: &[&str]) -> Option<String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
            .filter(|value| !value.is_empty())
    }

    let commit = git(root, &["rev-parse", "HEAD"])
        .ok_or("Unified DB input must be a Git checkout so its commit can be recorded")?;
    let branch = git(root, &["branch", "--show-current"])
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "detached".to_string());
    let repository = git(root, &["remote", "get-url", "origin"])
        .unwrap_or_else(|| "https://github.com/riscv-software-src/riscv-unified-db.git".into());
    Ok(UnifiedDbSource {
        repository,
        branch,
        commit,
    })
}

fn requirement_branches(value: &Value, isa_base: ISABase) -> Vec<ExtensionRequirementBranch> {
    match value {
        Value::Mapping(mapping) => requirement_mapping_branches(mapping, isa_base),
        Value::Sequence(sequence) => sequence.iter().fold(
            vec![ExtensionRequirementBranch::default()],
            |branches, child| combine_all(branches, requirement_branches(child, isa_base)),
        ),
        _ => vec![ExtensionRequirementBranch::default()],
    }
}

fn requirement_mapping_branches(
    mapping: &Mapping,
    isa_base: ISABase,
) -> Vec<ExtensionRequirementBranch> {
    // Profile properties and implementation parameters are not ISA
    // extensions. Their nested `allOf`/`oneOf` operators constrain the
    // parameter value, so interpreting them as extension formulas would
    // create false dependencies (or even make an extension unsatisfiable).
    if mapping_value(mapping, "param").is_some() {
        return vec![ExtensionRequirementBranch::default()];
    }
    if let (Some(condition), Some(consequence)) =
        (mapping_value(mapping, "if"), mapping_value(mapping, "then"))
    {
        let mut branches = complement_branches(condition, isa_base);
        branches.extend(combine_all(
            requirement_branches(condition, isa_base),
            requirement_branches(consequence, isa_base),
        ));
        return branches;
    }
    if let Some(children) = mapping_sequence(mapping, "allOf") {
        return children.iter().fold(
            vec![ExtensionRequirementBranch::default()],
            |branches, child| combine_all(branches, requirement_branches(child, isa_base)),
        );
    }
    if let Some(children) = mapping_sequence(mapping, "anyOf") {
        return children
            .iter()
            .flat_map(|child| requirement_branches(child, isa_base))
            .collect();
    }
    if let Some(children) = mapping_sequence(mapping, "oneOf") {
        return exactly_one_branches(children, isa_base);
    }
    if let Some(child) = mapping_value(mapping, "not") {
        return complement_branches(child, isa_base);
    }
    if let Some(child) = mapping_value(mapping, "extension") {
        return requirement_branches(child, isa_base);
    }
    if let Some(name) = extension_name(mapping) {
        return vec![ExtensionRequirementBranch {
            all_of: vec![ISAExtension::new(name)],
            none_of: Vec::new(),
        }];
    }
    if let Some(xlen) = mapping_value(mapping, "xlen") {
        return if xlen_matches(xlen, isa_base) {
            vec![ExtensionRequirementBranch::default()]
        } else {
            Vec::new()
        };
    }

    mapping.values().fold(
        vec![ExtensionRequirementBranch::default()],
        |branches, child| combine_all(branches, requirement_branches(child, isa_base)),
    )
}

fn complement_branches(value: &Value, isa_base: ISABase) -> Vec<ExtensionRequirementBranch> {
    let Value::Mapping(mapping) = value else {
        return vec![ExtensionRequirementBranch::default()];
    };
    if let Some(child) = mapping_value(mapping, "not") {
        return requirement_branches(child, isa_base);
    }
    if let Some(child) = mapping_value(mapping, "extension") {
        return complement_branches(child, isa_base);
    }
    if let Some(name) = extension_name(mapping) {
        return vec![ExtensionRequirementBranch {
            all_of: Vec::new(),
            none_of: vec![ISAExtension::new(name)],
        }];
    }
    if let Some(xlen) = mapping_value(mapping, "xlen") {
        return if xlen_matches(xlen, isa_base) {
            Vec::new()
        } else {
            vec![ExtensionRequirementBranch::default()]
        };
    }
    if let Some(children) = mapping_sequence(mapping, "allOf") {
        return children
            .iter()
            .flat_map(|child| complement_branches(child, isa_base))
            .collect();
    }
    if let Some(children) = mapping_sequence(mapping, "anyOf") {
        return children.iter().fold(
            vec![ExtensionRequirementBranch::default()],
            |branches, child| combine_all(branches, complement_branches(child, isa_base)),
        );
    }
    if let Some(children) = mapping_sequence(mapping, "oneOf") {
        // NOT(exactly one) is true when either none of the children are true,
        // or at least two children are true.
        let mut result = children.iter().fold(
            vec![ExtensionRequirementBranch::default()],
            |branches, child| combine_all(branches, complement_branches(child, isa_base)),
        );
        for left in 0..children.len() {
            for right in (left + 1)..children.len() {
                result.extend(combine_all(
                    requirement_branches(&children[left], isa_base),
                    requirement_branches(&children[right], isa_base),
                ));
            }
        }
        return result;
    }
    vec![ExtensionRequirementBranch::default()]
}

fn exactly_one_branches(children: &[Value], isa_base: ISABase) -> Vec<ExtensionRequirementBranch> {
    let mut result = Vec::new();
    for selected in 0..children.len() {
        let mut branches = requirement_branches(&children[selected], isa_base);
        for (index, child) in children.iter().enumerate() {
            if index != selected {
                branches = combine_all(branches, complement_branches(child, isa_base));
            }
        }
        result.extend(branches);
    }
    result
}

fn combine_all(
    left: Vec<ExtensionRequirementBranch>,
    right: Vec<ExtensionRequirementBranch>,
) -> Vec<ExtensionRequirementBranch> {
    let mut combined = Vec::new();
    for left_branch in &left {
        for right_branch in &right {
            let mut branch = left_branch.clone();
            branch.all_of.extend(right_branch.all_of.iter().cloned());
            branch.none_of.extend(right_branch.none_of.iter().cloned());
            combined.push(branch);
        }
    }
    combined
}

fn canonicalize_branches(branches: &mut Vec<ExtensionRequirementBranch>, own_name: &str) {
    for branch in branches.iter_mut() {
        branch.all_of.retain(|name| name.as_str() != own_name);
        branch.none_of.retain(|name| name.as_str() != own_name);
        branch.all_of.sort();
        branch.all_of.dedup();
        branch.none_of.sort();
        branch.none_of.dedup();
    }
    branches.retain(|branch| {
        let forbidden = branch.none_of.iter().collect::<BTreeSet<_>>();
        branch
            .all_of
            .iter()
            .all(|required| !forbidden.contains(required))
    });
    branches.sort();
    branches.dedup();

    // In DNF, a less restrictive branch subsumes every stricter branch that
    // contains all of its positive and negative literals. Removing those
    // redundant branches is important after evaluating XLEN-dependent
    // `oneOf` formulas: the complement of an impossible XLEN arm is `true`,
    // and the mechanical expansion also produces stricter but equivalent
    // alternatives.
    let canonical = branches.clone();
    branches.retain(|candidate| {
        !canonical.iter().any(|other| {
            other != candidate
                && branch_literals_are_subset(&other.all_of, &candidate.all_of)
                && branch_literals_are_subset(&other.none_of, &candidate.none_of)
        })
    });
}

fn branch_literals_are_subset(subset: &[ISAExtension], superset: &[ISAExtension]) -> bool {
    subset
        .iter()
        .all(|literal| superset.binary_search(literal).is_ok())
}

fn mapping_value<'a>(mapping: &'a Mapping, key: &str) -> Option<&'a Value> {
    mapping.get(Value::String(key.to_string()))
}

fn mapping_sequence<'a>(mapping: &'a Mapping, key: &str) -> Option<&'a Vec<Value>> {
    mapping_value(mapping, key).and_then(Value::as_sequence)
}

fn extension_name(mapping: &Mapping) -> Option<String> {
    if mapping
        .keys()
        .any(|key| !matches!(key.as_str(), Some("name" | "version")))
    {
        return None;
    }
    mapping_value(mapping, "name")
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn xlen_matches(value: &Value, isa_base: ISABase) -> bool {
    let expected = match isa_base {
        ISABase::RV32 => 32,
        ISABase::RV64 => 64,
    };
    value.as_u64() == Some(expected)
        || value.as_i64().and_then(|number| u64::try_from(number).ok()) == Some(expected)
}

fn apply_ratified_relationship_overrides(extensions: &mut Vec<ExtensionMetadata>) {
    // Unified DB is the primary source. These overlays fill metadata gaps and
    // correct relationships whose architectural meaning is more precise than
    // the current YAML (notably aliases/supersets and CFI dependencies).
    set_requirements(extensions, "M", &["Zmmul"], &[]);
    set_requirements(extensions, "Zihpm", &["Zicsr"], &[]);
    set_requirements(extensions, "Zicfiss", &["Zicsr", "Zimop", "Zaamo"], &[]);
    set_requirements(extensions, "Zicfilp", &["Zicsr"], &[]);
    add_requirement(extensions, "Zcb", "Zca");
    set_requirements(extensions, "Zfbfmin", &["F"], &[]);
    set_requirements(extensions, "Zhinx", &["Zfinx"], &[]);
    set_requirements(extensions, "Zhinxmin", &["Zfinx"], &[]);
    set_requirements(extensions, "Zvfhmin", &["Zve32f"], &[]);
    set_requirements(extensions, "Zvfh", &["Zve32f", "Zfhmin"], &[]);
    set_requirement_alternatives(
        extensions,
        "Zvfbfmin",
        &[(&["F", "V"], &[]), (&["F", "Zve32f"], &[])],
    );
    set_requirement_alternatives(extensions, "Zvl32b", &[(&["V"], &[]), (&["Zve32x"], &[])]);
    set_requirements(extensions, "Zvfbfwma", &["Zfbfmin", "Zvfbfmin"], &[]);
    add_requirement(extensions, "Zvbb", "Zvkb");

    for name in ["Zvknhb", "Zvbc"] {
        add_requirement(extensions, name, "Zve64x");
    }
    for name in [
        "Zvbb", "Zvkb", "Zvkg", "Zvkned", "Zvknha", "Zvksed", "Zvksh", "Zvkt",
    ] {
        add_requirement(extensions, name, "Zve32x");
    }

    for name in ["Smmpm", "Smnpm", "Ssnpm", "Supm", "Sspm"] {
        restrict_to_rv64(extensions, name);
    }

    // Ziccid was ratified after the current consolidated manual and has no
    // instruction encodings. Keep it in the capability catalog even while the
    // upstream repository has not yet acquired an extension YAML file.
    if !extensions
        .iter()
        .any(|extension| extension.name.as_str() == "Ziccid")
    {
        extensions.push(metadata(
            "Ziccid",
            Some("unprivileged"),
            Some("1.0.0"),
            Some("ratified"),
            &[ISABase::RV32, ISABase::RV64],
            &[],
            &[],
        ));
    }

    // G is a standardized abbreviation rather than a leaf extension, but it
    // belongs in selection validation because callers may use it explicitly.
    if !extensions
        .iter()
        .any(|extension| extension.name.as_str() == "G")
    {
        extensions.push(metadata(
            "G",
            Some("unprivileged"),
            None,
            Some("ratified"),
            &[ISABase::RV32, ISABase::RV64],
            &["I", "M", "A", "F", "D", "Zicsr", "Zifencei"],
            &[],
        ));
    }
}

fn metadata(
    name: &str,
    extension_type: Option<&str>,
    version: Option<&str>,
    state: Option<&str>,
    bases: &[ISABase],
    required: &[&str],
    forbidden: &[&str],
) -> ExtensionMetadata {
    let branch = ExtensionRequirementBranch {
        all_of: required.iter().copied().map(ISAExtension::new).collect(),
        none_of: forbidden.iter().copied().map(ISAExtension::new).collect(),
    };
    ExtensionMetadata {
        name: ISAExtension::new(name),
        extension_type: extension_type.map(str::to_string),
        version: version.map(str::to_string),
        state: state.map(str::to_string),
        supported_bases: bases.to_vec(),
        requirements: bases
            .iter()
            .copied()
            .map(|base| (base, vec![branch.clone()]))
            .collect(),
    }
}

fn set_requirements(
    extensions: &mut [ExtensionMetadata],
    name: &str,
    required: &[&str],
    forbidden: &[&str],
) {
    let Some(extension) = extensions
        .iter_mut()
        .find(|extension| extension.name.as_str() == name)
    else {
        return;
    };
    let branch = ExtensionRequirementBranch {
        all_of: required.iter().copied().map(ISAExtension::new).collect(),
        none_of: forbidden.iter().copied().map(ISAExtension::new).collect(),
    };
    for base in &extension.supported_bases {
        extension.requirements.insert(*base, vec![branch.clone()]);
    }
}

fn add_requirement(extensions: &mut [ExtensionMetadata], name: &str, required: &str) {
    let Some(extension) = extensions
        .iter_mut()
        .find(|extension| extension.name.as_str() == name)
    else {
        return;
    };
    for branches in extension.requirements.values_mut() {
        for branch in branches.iter_mut() {
            if !branch.all_of.iter().any(|item| item.as_str() == required) {
                branch.all_of.push(ISAExtension::new(required));
                branch.all_of.sort();
            }
        }
    }
}

fn set_requirement_alternatives(
    extensions: &mut [ExtensionMetadata],
    name: &str,
    alternatives: &[(&[&str], &[&str])],
) {
    let Some(extension) = extensions
        .iter_mut()
        .find(|extension| extension.name.as_str() == name)
    else {
        return;
    };
    let branches = alternatives
        .iter()
        .map(|(required, forbidden)| ExtensionRequirementBranch {
            all_of: required.iter().copied().map(ISAExtension::new).collect(),
            none_of: forbidden.iter().copied().map(ISAExtension::new).collect(),
        })
        .collect::<Vec<_>>();
    for base in &extension.supported_bases {
        extension.requirements.insert(*base, branches.clone());
    }
}

fn restrict_to_rv64(extensions: &mut [ExtensionMetadata], name: &str) {
    let Some(extension) = extensions
        .iter_mut()
        .find(|extension| extension.name.as_str() == name)
    else {
        return;
    };
    extension
        .supported_bases
        .retain(|base| *base == ISABase::RV64);
    extension.requirements.remove(&ISABase::RV32);
}

#[cfg(test)]
mod tests {
    use super::{combine_all, complement_branches, requirement_branches};
    use riscv_instruction_schema::{ExtensionRequirementBranch, ISABase, ISAExtension};

    #[test]
    fn mixed_positive_negative_and_xlen_requirements_are_preserved() {
        let yaml = serde_yaml::from_str(
            r#"
allOf:
  - xlen: 32
  - extension: { name: Zca }
  - not:
      extension: { name: Zcf }
"#,
        )
        .unwrap();
        assert_eq!(
            requirement_branches(&yaml, ISABase::RV32),
            vec![ExtensionRequirementBranch {
                all_of: vec![ISAExtension::new("Zca")],
                none_of: vec![ISAExtension::new("Zcf")],
            }]
        );
        assert!(requirement_branches(&yaml, ISABase::RV64).is_empty());
    }

    #[test]
    fn implication_is_encoded_as_not_condition_or_condition_and_consequence() {
        let yaml = serde_yaml::from_str(
            r#"
if:
  extension: { name: S }
then:
  extension: { name: Ssnpm }
"#,
        )
        .unwrap();
        let mut branches = requirement_branches(&yaml, ISABase::RV64);
        branches.sort();
        assert_eq!(branches.len(), 2);
        assert!(
            branches
                .iter()
                .any(|branch| branch.none_of == [ISAExtension::new("S")])
        );
        assert!(branches.iter().any(|branch| {
            branch.all_of == [ISAExtension::new("S"), ISAExtension::new("Ssnpm")]
        }));

        // Exercise helpers directly so future formula refactors retain their
        // cartesian-product and complement semantics.
        assert_eq!(
            combine_all(
                vec![ExtensionRequirementBranch::default()],
                complement_branches(
                    &serde_yaml::from_str("extension: { name: S }").unwrap(),
                    ISABase::RV64,
                ),
            )
            .len(),
            1
        );
    }

    #[test]
    fn one_of_preserves_exactly_one_extension_semantics() {
        let yaml = serde_yaml::from_str(
            r#"
oneOf:
  - extension: { name: A }
  - extension: { name: B }
"#,
        )
        .unwrap();
        let mut branches = requirement_branches(&yaml, ISABase::RV64);
        for branch in &mut branches {
            branch.all_of.sort();
            branch.none_of.sort();
        }
        branches.sort();

        assert_eq!(
            branches,
            vec![
                ExtensionRequirementBranch {
                    all_of: vec![ISAExtension::new("A")],
                    none_of: vec![ISAExtension::new("B")],
                },
                ExtensionRequirementBranch {
                    all_of: vec![ISAExtension::new("B")],
                    none_of: vec![ISAExtension::new("A")],
                },
            ]
        );
    }

    #[test]
    fn parameter_one_of_is_not_misread_as_an_extension_formula() {
        let yaml = serde_yaml::from_str(
            r#"
param:
  name: U_MODE_ENDIANNESS
  oneOf: [big, dynamic]
"#,
        )
        .unwrap();
        assert_eq!(
            requirement_branches(&yaml, ISABase::RV64),
            vec![ExtensionRequirementBranch::default()]
        );
    }
}
