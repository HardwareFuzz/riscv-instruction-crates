use crate::{
    extension_requirements::{
        ExtensionRequirementClosure, ExtensionSupportedBases, load_extension_metadata_index,
        resolve_instruction_required_extensions,
    },
    instruction_semantics::infer_instruction_semantics,
    operand_extractor::extract_operands_from_asm_without_name,
    operand_inference::{infer_operand_bit_length, is_synthesizable_operand_name},
};
use riscv_instruction_schema::*;
use std::{
    collections::{HashMap, HashSet}, // 确保 HashSet 已导入
    fs,
    path::{Path, PathBuf},
};

pub fn parse_insts_from_riscv_unified_db<P: AsRef<Path>>(
    riscv_unified_db_repo_path: P,
) -> Result<Vec<Instruction>, Box<dyn std::error::Error>> {
    let inst_path = resolve_inst_path(riscv_unified_db_repo_path.as_ref())?;
    let extension_metadata_index =
        load_extension_metadata_index(riscv_unified_db_repo_path.as_ref())?;

    let mut all_instructions = Vec::new();
    let mut extension_dirs = fs::read_dir(&inst_path)?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect::<Vec<_>>();
    extension_dirs.sort();

    // 读取所有扩展文件夹
    for path in extension_dirs {
        let extension_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let fallback_extension = ISAExtension::new(extension_name);
        let mut instruction_files = fs::read_dir(&path)?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .map(|entry| entry.path())
            .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("yaml"))
            .collect::<Vec<_>>();
        instruction_files.sort();

        // 读取扩展文件夹中的所有YAML文件
        for inst_path in instruction_files {
            let instruction = parse_instruction_file(
                &inst_path,
                &fallback_extension,
                &extension_metadata_index.requirement_closure,
                &extension_metadata_index.supported_bases,
            )?;
            all_instructions.push(instruction);
        }
    }

    Ok(all_instructions)
}

fn resolve_inst_path(root: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let candidates = [
        root.join("arch/inst"),
        root.join("spec/std/isa/inst"),
        root.to_path_buf(),
    ];

    for candidate in candidates {
        if looks_like_inst_root(&candidate)? {
            return Ok(candidate);
        }
    }

    Err(format!(
        "未找到指令定义目录，尝试过: {}",
        [
            root.join("arch/inst"),
            root.join("spec/std/isa/inst"),
            root.to_path_buf(),
        ]
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(" | ")
    )
    .into())
}

fn looks_like_inst_root(path: &Path) -> Result<bool, Box<dyn std::error::Error>> {
    if !path.is_dir() {
        return Ok(false);
    }

    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let child = entry.path();
        if !child.is_dir() {
            continue;
        }

        let has_yaml = fs::read_dir(&child)?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .any(|file| file.path().extension().and_then(|s| s.to_str()) == Some("yaml"));

        if has_yaml {
            return Ok(true);
        }
    }

    Ok(false)
}

fn parse_instruction_file(
    file_path: &Path,
    fallback_extension: &ISAExtension,
    extension_requirement_closure: &ExtensionRequirementClosure,
    extension_supported_bases: &ExtensionSupportedBases,
) -> Result<Instruction, Box<dyn std::error::Error>> {
    let content = fs::read_to_string(file_path)?;
    let yaml_inst: YamlInstruction = serde_yaml::from_str(&content)?;
    let extension = resolve_instruction_extension(&yaml_inst, fallback_extension);

    // 确定支持的ISA基础架构
    let isa_bases = determine_isa_bases(&yaml_inst, &extension, extension_supported_bases);
    let required_extensions = resolve_instruction_required_extensions(
        &yaml_inst,
        &extension,
        &isa_bases,
        extension_requirement_closure,
    );

    // 解析操作数
    let operands = parse_operands(&yaml_inst, &isa_bases, file_path)?;
    let semantics = infer_instruction_semantics(&yaml_inst, &operands);

    // 如果汇编语法与指令名称相同，或者与指令名称中点号替换为下划线后相同，则设置为空
    let name_with_underscores = yaml_inst.name.replace('.', "_");
    let assembly_syntax =
        if yaml_inst.assembly == yaml_inst.name || yaml_inst.assembly == name_with_underscores {
            AssemblySyntax::Format(String::new())
        } else {
            AssemblySyntax::Format(yaml_inst.assembly.clone())
        };

    let instruction = Instruction {
        name: yaml_inst.name,
        extension,
        isa_bases,
        required_extensions,
        operands,
        assembly_syntax,
        memory_access: None,
        semantics,
    };

    Ok(instruction)
}

fn resolve_instruction_extension(
    yaml_inst: &YamlInstruction,
    fallback_extension: &ISAExtension,
) -> ISAExtension {
    yaml_inst
        .defined_by
        .as_mapping()
        .and_then(|mapping| mapping.get(serde_yaml::Value::String("extension".to_string())))
        .and_then(|value| value.as_mapping())
        .and_then(|mapping| mapping.get(serde_yaml::Value::String("name".to_string())))
        .and_then(|value| value.as_str())
        .map(ISAExtension::new)
        .unwrap_or_else(|| fallback_extension.clone())
}

fn parse_operands(
    yaml_inst: &YamlInstruction,
    isa_bases: &[ISABase], // 新增参数
    file_path: &Path,
) -> Result<Vec<Operand>, Box<dyn std::error::Error>> {
    let mut operands = Vec::new();

    if let Some(encoding) = &yaml_inst.encoding {
        match encoding {
            Encoding::Simple { variables, .. } => {
                if let Some(variables) = variables {
                    for var in variables {
                        // 对于简单编码，所有ISA使用相同的位长度
                        // 但现在我们根据指令实际支持的ISA来填充
                        let bit_lengths_map = parse_bit_range_simple(&var.location, isa_bases)?;
                        let operand_bit_length =
                            bit_lengths_map.values().next().copied().unwrap_or(0);
                        let max_value_for_operand =
                            if operand_bit_length > 0 && operand_bit_length < 8 {
                                ((1u16 << operand_bit_length) - 1) as u64
                            } else if operand_bit_length == 8 {
                                u64::MAX
                            } else if operand_bit_length > 8 {
                                u64::MAX
                            } else {
                                0
                            };

                        let restrictions = parse_restrictions(var, max_value_for_operand);

                        let operand = Operand {
                            name: var.name.clone(),
                            kind: OperandKind::Unknown,
                            bit_lengths: bit_lengths_map,
                            restrictions,
                        };

                        operands.push(operand);
                    }
                }
            }
            Encoding::PerISA { rv32, rv64 } => {
                // 收集所有变量名
                let mut all_variables: HashMap<String, HashMap<ISABase, String>> = HashMap::new();

                if let Some(rv32_enc) = rv32 {
                    if let Some(vars) = &rv32_enc.variables {
                        for var in vars {
                            all_variables
                                .entry(var.name.clone())
                                .or_insert_with(HashMap::new)
                                .insert(ISABase::RV32, var.location.clone());
                        }
                    }
                }

                if let Some(rv64_enc) = rv64 {
                    if let Some(vars) = &rv64_enc.variables {
                        for var in vars {
                            all_variables
                                .entry(var.name.clone())
                                .or_insert_with(HashMap::new)
                                .insert(ISABase::RV64, var.location.clone());
                        }
                    }
                }

                // 为每个变量创建操作数
                for (var_name, locations) in all_variables {
                    let mut bit_lengths_map = HashMap::new();
                    let mut max_bit_length = 0u8;

                    // 为每个ISA计算位长度
                    for (isa_base, location) in locations {
                        let bit_length = calculate_bit_length(&location)?;
                        bit_lengths_map.insert(isa_base, bit_length);
                        max_bit_length = max_bit_length.max(bit_length);
                    }

                    let max_value_for_operand = if max_bit_length > 0 && max_bit_length < 8 {
                        ((1u16 << max_bit_length) - 1) as u64
                    } else if max_bit_length == 8 {
                        u64::MAX
                    } else if max_bit_length > 8 {
                        u64::MAX
                    } else {
                        0
                    };

                    // 获取约束信息（从任一ISA的变量中获取）
                    let restrictions = if let Some(rv32_enc) = rv32 {
                        if let Some(vars) = &rv32_enc.variables {
                            if let Some(var) = vars.iter().find(|v| v.name == var_name) {
                                parse_restrictions(var, max_value_for_operand)
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    } else if let Some(rv64_enc) = rv64 {
                        if let Some(vars) = &rv64_enc.variables {
                            if let Some(var) = vars.iter().find(|v| v.name == var_name) {
                                parse_restrictions(var, max_value_for_operand)
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    let operand = Operand {
                        name: var_name,
                        kind: OperandKind::Unknown,
                        bit_lengths: bit_lengths_map,
                        restrictions,
                    };

                    operands.push(operand);
                }
            }
        }
    } else if let Some(format_value) = &yaml_inst.format {
        operands = parse_operands_from_format(format_value, isa_bases, file_path)?;
    }

    if operands.is_empty() {
        operands = infer_operands_from_assembly(&yaml_inst.assembly, isa_bases);
    }

    Ok(operands)
}

fn infer_operands_from_assembly(assembly: &str, isa_bases: &[ISABase]) -> Vec<Operand> {
    let mut inferred: Vec<String> = extract_operands_from_asm_without_name(assembly)
        .into_iter()
        .filter(|name| is_synthesizable_operand_name(name))
        .collect();
    inferred.sort();

    inferred
        .into_iter()
        .map(|name| Operand {
            bit_lengths: isa_bases
                .iter()
                .copied()
                .map(|base| (base, infer_operand_bit_length(&name)))
                .collect(),
            name,
            kind: OperandKind::Unknown,
            restrictions: None,
        })
        .collect()
}

fn parse_operands_from_format(
    format_value: &serde_yaml::Value,
    isa_bases: &[ISABase],
    file_path: &Path,
) -> Result<Vec<Operand>, Box<dyn std::error::Error>> {
    let isa_root = resolve_isa_definition_root(file_path)?;
    let Some(inherits_value) = format_value
        .as_mapping()
        .and_then(|mapping| mapping.get(serde_yaml::Value::String("$inherits".to_string())))
    else {
        return Ok(Vec::new());
    };

    let inherit_refs = match inherits_value {
        serde_yaml::Value::String(value) => vec![value.clone()],
        serde_yaml::Value::Sequence(values) => values
            .iter()
            .filter_map(|value| value.as_str().map(str::to_owned))
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    };

    let Some(subtype_ref) = inherit_refs
        .iter()
        .find(|inherit_ref| inherit_ref.starts_with("inst_subtype/"))
    else {
        return Ok(Vec::new());
    };

    let subtype_data = load_yaml_ref_value(&isa_root, subtype_ref)?;
    let Some(variables_mapping) = subtype_data
        .as_mapping()
        .and_then(|mapping| mapping.get(serde_yaml::Value::String("variables".to_string())))
        .and_then(|value| value.as_mapping())
    else {
        return Ok(Vec::new());
    };

    let mut operands = Vec::new();

    for (operand_name_value, variable_ref_value) in variables_mapping {
        let Some(operand_name) = operand_name_value.as_str() else {
            continue;
        };

        let Some(variable_ref) = variable_ref_value
            .as_mapping()
            .and_then(|mapping| mapping.get(serde_yaml::Value::String("$inherits".to_string())))
            .and_then(|value| value.as_str())
        else {
            continue;
        };

        let variable_data = load_yaml_ref_value(&isa_root, variable_ref)?;
        let inherited_variable_ref = variable_data
            .as_mapping()
            .and_then(|mapping| mapping.get(serde_yaml::Value::String("$inherits".to_string())))
            .and_then(|value| value.as_str())
            .ok_or_else(|| {
                format!(
                    "格式继承变量 {} 缺少 $inherits: {}",
                    operand_name, variable_ref
                )
            })?;

        let inst_type_variable_data = load_yaml_ref_value(&isa_root, inherited_variable_ref)?;
        let location = inst_type_variable_data
            .as_mapping()
            .and_then(|mapping| mapping.get(serde_yaml::Value::String("location".to_string())))
            .and_then(|value| match value {
                serde_yaml::Value::String(s) => Some(s.clone()),
                serde_yaml::Value::Number(n) => Some(n.to_string()),
                _ => None,
            })
            .ok_or_else(|| {
                format!(
                    "无法从格式继承解析 location: {} -> {}",
                    variable_ref, inherited_variable_ref
                )
            })?;

        let bit_lengths_map = parse_bit_range_simple(&location, isa_bases)?;
        let operand_bit_length = bit_lengths_map.values().next().copied().unwrap_or(0);
        let max_value_for_operand = if operand_bit_length > 0 && operand_bit_length < 8 {
            ((1u16 << operand_bit_length) - 1) as u64
        } else if operand_bit_length >= 8 {
            u64::MAX
        } else {
            0
        };

        let restrictions = parse_restrictions_from_mapping(&variable_data, max_value_for_operand);

        operands.push(Operand {
            name: operand_name.to_string(),
            kind: OperandKind::Unknown,
            bit_lengths: bit_lengths_map,
            restrictions,
        });
    }

    Ok(operands)
}

fn resolve_isa_definition_root(file_path: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    for ancestor in file_path.ancestors() {
        if ancestor.join("inst_subtype").is_dir() && ancestor.join("inst_type").is_dir() {
            return Ok(ancestor.to_path_buf());
        }
    }

    Err(format!("无法从路径推导 ISA 定义根目录: {}", file_path.display()).into())
}

fn load_yaml_ref_value(
    isa_root: &Path,
    reference: &str,
) -> Result<serde_yaml::Value, Box<dyn std::error::Error>> {
    let (relative_path, fragment) = reference
        .split_once('#')
        .map(|(path, fragment)| (path, Some(fragment)))
        .unwrap_or((reference, None));
    let full_path = isa_root.join(relative_path);
    let yaml_value: serde_yaml::Value = serde_yaml::from_str(&fs::read_to_string(&full_path)?)?;

    if let Some(fragment) = fragment {
        resolve_yaml_fragment(&yaml_value, fragment)
            .cloned()
            .ok_or_else(|| {
                format!(
                    "无法解析 YAML 引用片段 {}#{}",
                    full_path.display(),
                    fragment
                )
            })
            .map_err(Into::into)
    } else {
        Ok(yaml_value)
    }
}

fn resolve_yaml_fragment<'a>(
    value: &'a serde_yaml::Value,
    fragment: &str,
) -> Option<&'a serde_yaml::Value> {
    let mut current = value;
    for segment in fragment.trim_start_matches('/').split('/') {
        if segment.is_empty() {
            continue;
        }
        current = current
            .as_mapping()?
            .get(serde_yaml::Value::String(segment.to_string()))?;
    }
    Some(current)
}

fn parse_restrictions_from_mapping(
    mapping_value: &serde_yaml::Value,
    max_value_for_operand: u64,
) -> Option<OperandRestriction> {
    let Some(mapping) = mapping_value.as_mapping() else {
        return None;
    };

    let variable = Variable {
        name: String::new(),
        location: String::new(),
        sign_extend: None,
        left_shift: mapping
            .get(serde_yaml::Value::String("left_shift".to_string()))
            .and_then(|value| value.as_u64())
            .and_then(|value| u8::try_from(value).ok()),
        alias: mapping
            .get(serde_yaml::Value::String("alias".to_string()))
            .and_then(|value| value.as_str())
            .map(str::to_owned),
        not_values: mapping
            .get(serde_yaml::Value::String("not".to_string()))
            .cloned(),
    };

    parse_restrictions(&variable, max_value_for_operand)
}
fn parse_bit_range_simple(
    location: &str,
    isa_bases: &[ISABase], // 新增参数
) -> Result<HashMap<ISABase, u8>, Box<dyn std::error::Error>> {
    let bit_length = calculate_bit_length(location)?;

    let mut bit_lengths = HashMap::new();
    for base in isa_bases {
        bit_lengths.insert(*base, bit_length);
    }

    Ok(bit_lengths)
}

fn calculate_bit_length(location: &str) -> Result<u8, Box<dyn std::error::Error>> {
    let mut total_length = 0u8;

    // 处理用"|"分隔的多个位范围，例如 "31-25|11-7" 或 "12|6-2"
    for part in location.split('|') {
        let part = part.trim();

        if let Some((high_str, low_str)) = part.split_once('-') {
            // 位范围格式：high-low
            let high: u8 = high_str
                .trim()
                .parse()
                .map_err(|e| format!("无法解析高位 '{}': {}", high_str.trim(), e))?;
            let low: u8 = low_str
                .trim()
                .parse()
                .map_err(|e| format!("无法解析低位 '{}': {}", low_str.trim(), e))?;

            if high < low {
                return Err(format!("位范围无效: {} < {}", high, low).into());
            }

            let range_length = high - low + 1;
            total_length += range_length;
        } else {
            total_length += 1;
        }
    }

    Ok(total_length)
}

fn parse_restrictions(var: &Variable, max_value_for_operand: u64) -> Option<OperandRestriction> {
    let mut restriction = OperandRestriction::default();
    let mut has_any_restriction_field_set = false;

    // 解析 "left_shift" 约束
    if let Some(left_shift_yaml) = &var.left_shift {
        has_any_restriction_field_set = true;
        let multiple_of_value = 1u16 << left_shift_yaml; // 2^shift_amount
        if multiple_of_value <= u16::MAX {
            restriction.multiple_of = Some(multiple_of_value.try_into().unwrap());
        }
    }

    // 解析 "not" 约束
    if let Some(not_values_yaml) = &var.not_values {
        has_any_restriction_field_set = true;
        let mut temp_forbidden_values = HashSet::new();

        match not_values_yaml {
            serde_yaml::Value::Number(n) => {
                if let Some(val_u64) = n.as_u64() {
                    if val_u64 <= i64::MAX as u64 {
                        let val_i64 = val_u64 as i64;
                        temp_forbidden_values.insert(val_i64);
                    }
                }
            }
            serde_yaml::Value::Sequence(seq) => {
                for item in seq {
                    if let Some(n_u64) = item.as_u64() {
                        if n_u64 <= i64::MAX as u64 {
                            let val_i64 = n_u64 as i64;
                            temp_forbidden_values.insert(val_i64);
                        }
                    }
                }
            }
            _ => {} // 其他类型的值不处理
        }

        // 如果已经有multiple_of约束，检查forbidden_values是否与其冲突
        if let Some(multiple_of) = restriction.multiple_of {
            // 过滤掉那些不符合multiple_of约束但被forbidden的值（它们本来就是无效的）
            temp_forbidden_values.retain(|&val| val % (multiple_of as i64) == 0);

            // 直接设置过滤后的forbidden_values
            if !temp_forbidden_values.is_empty() {
                let mut forbidden_values: Vec<i64> = temp_forbidden_values.into_iter().collect();
                forbidden_values.sort_unstable();
                restriction.forbidden_values = forbidden_values;
            }
        } else {
            // 检查是否所有奇数都被禁止（暗示 multiple_of: 2）
            let all_odd_numbers_in_range: HashSet<i64> =
                (1..=max_value_for_operand as i64).step_by(2).collect();

            if !all_odd_numbers_in_range.is_empty()
                && all_odd_numbers_in_range.is_subset(&temp_forbidden_values)
            {
                restriction.multiple_of = Some(2);

                // 计算被此模式解释的值
                let mut explained_by_pattern = all_odd_numbers_in_range;
                // 如果0本身也被禁止 (通过检查temp_forbidden_values)
                if temp_forbidden_values.contains(&0) {
                    explained_by_pattern.insert(0);
                }

                // 剩余的禁止值（不被 multiple_of:2 和 (可能的) forbidden 0 覆盖的）
                let remaining_forbidden: Vec<i64> = temp_forbidden_values
                    .difference(&explained_by_pattern)
                    .cloned()
                    .collect();

                let mut sorted_remaining: Vec<i64> = remaining_forbidden;
                sorted_remaining.sort_unstable(); // 保持一致性
                restriction.forbidden_values = sorted_remaining;
            } else {
                // 如果不符合 "multiple_of: 2" 模式，则直接使用收集到的禁止值
                let mut all_forbidden_from_yaml: Vec<_> =
                    temp_forbidden_values.into_iter().collect();
                all_forbidden_from_yaml.sort_unstable(); // 保持一致性
                restriction.forbidden_values = all_forbidden_from_yaml;
            }
        }
    }

    // 如果 restriction 结构中的任何字段被设置（即不等于默认值），则返回 Some
    if restriction != OperandRestriction::default() || has_any_restriction_field_set {
        if restriction != OperandRestriction::default() {
            Some(restriction)
        } else if has_any_restriction_field_set {
            // 例如 not: [] 的情况
            Some(OperandRestriction::default()) // 返回一个空的（默认的）约束
        } else {
            None
        }
    } else {
        None
    }
}

fn determine_isa_bases(
    yaml_inst: &YamlInstruction,
    extension: &ISAExtension,
    extension_supported_bases: &ExtensionSupportedBases,
) -> Vec<ISABase> {
    // 首先检查是否有明确的 base 字段
    if let Some(base_value) = &yaml_inst.base {
        match base_value {
            32 => return vec![ISABase::RV32],
            64 => return vec![ISABase::RV64],
            _ => {}
        }
    }

    let mut xlen_constraints = HashSet::new();
    collect_defined_by_xlens(&yaml_inst.defined_by, &mut xlen_constraints);

    if xlen_constraints.len() == 1 {
        if xlen_constraints.contains(&32) {
            return vec![ISABase::RV32];
        }
        if xlen_constraints.contains(&64) {
            return vec![ISABase::RV64];
        }
    }

    let mut isa_bases = if !xlen_constraints.is_empty() {
        let mut isa_bases = Vec::new();
        if xlen_constraints.contains(&32) {
            isa_bases.push(ISABase::RV32);
        }
        if xlen_constraints.contains(&64) {
            isa_bases.push(ISABase::RV64);
        }
        if isa_bases.is_empty() {
            vec![ISABase::RV32, ISABase::RV64]
        } else {
            isa_bases
        }
    } else {
        vec![ISABase::RV32, ISABase::RV64]
    };

    if let Some(supported_bases) = extension_supported_bases.get(extension.as_str()) {
        let filtered = isa_bases
            .iter()
            .copied()
            .filter(|isa_base| supported_bases.contains(isa_base))
            .collect::<Vec<_>>();
        if !filtered.is_empty() {
            isa_bases = filtered;
        }
    }

    isa_bases
}

fn collect_defined_by_xlens(value: &serde_yaml::Value, xlens: &mut HashSet<u8>) {
    match value {
        serde_yaml::Value::Mapping(mapping) => {
            if let Some(xlen_value) = mapping.get(serde_yaml::Value::String("xlen".to_string())) {
                let parsed_xlen = xlen_value
                    .as_u64()
                    .and_then(|value| u8::try_from(value).ok())
                    .or_else(|| {
                        xlen_value
                            .as_i64()
                            .and_then(|value| u8::try_from(value).ok())
                    });

                if let Some(xlen) = parsed_xlen {
                    if matches!(xlen, 32 | 64) {
                        xlens.insert(xlen);
                    }
                }
            }

            for child in mapping.values() {
                collect_defined_by_xlens(child, xlens);
            }
        }
        serde_yaml::Value::Sequence(sequence) => {
            for child in sequence {
                collect_defined_by_xlens(child, xlens);
            }
        }
        _ => {}
    }
}
