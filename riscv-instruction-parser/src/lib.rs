pub mod instruction_fixer;
pub mod operand_extractor;
pub mod parser;
pub mod report_generator;
pub mod types;

#[cfg(test)]
mod tests {
    use super::types::{AssemblySyntax, Instruction, MemoryAddressInfo}; // 确保引入新类型
    use regex::Regex;
    use std::fs::File;
    use std::io::Write;
    use std::path::Path;

    #[test]
    fn generate_new_json_with_memory_access_info() -> Result<(), Box<dyn std::error::Error>> {
        // --- 文件加载部分，与之前相同 ---
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let candidates = [
            "assets/riscv_instructions.json",
            "../assets/riscv_instructions.json",
            "../../assets/riscv_instructions.json",
        ];
        let mut found_path = None;
        for rel in candidates.iter() {
            let p = Path::new(manifest_dir).join(rel);
            if p.exists() {
                found_path = Some(p);
                break;
            }
        }
        let path = found_path.ok_or_else(|| {
            let tried = candidates
                .iter()
                .map(|r| format!("{}", Path::new(manifest_dir).join(r).display()))
                .collect::<Vec<_>>()
                .join(" | ");
            format!("未找到 riscv_instructions.json，尝试的路径: {}", tried)
        })?;
        let data = std::fs::read_to_string(&path)?;
        let instructions: Vec<Instruction> = serde_json::from_str(&data)?;
        let total_instructions = instructions.len();

        // --- 过滤与提取逻辑开始 ---

        // 更强大的正则表达式，使用命名捕获组
        // (?P<name>...) 定义了一个名为 'name' 的捕获组
        let addr_re = Regex::new(
            r"(?x) # 开启自由间距模式，允许注释和空格
            # 可选的偏移量部分
            (?P<offset>\{[^}]+\})?
            \s*
            # 括号和基址寄存器部分
            \(
            \s*
            (?P<base>sp|\{[^}]+\})
            \s*
            \)
            ",
        )?;

        println!("\n内存访问指令及其地址构成 (新逻辑):");
        println!(
            "{:<22} | {:<15} | {:<15}",
            "指令名称", "基址寄存器", "偏移量操作数"
        );
        println!("{:-<22}-+-{:-<15}-+-{:-<15}", "", "", "");

        let mut mem_instruction_count = 0;
        let mut new_instructions = Vec::with_capacity(instructions.len());

        for mut inst in instructions {
            let syntax_str = match &inst.assembly_syntax {
                AssemblySyntax::Format(s) => s.as_str(),
                AssemblySyntax::RustCode(s) => s.as_str(),
            };

            let mut mem_info: Option<MemoryAddressInfo> = None;

            // 1. 特殊情况处理
            if inst.name == "lpad" {
                mem_info = Some(MemoryAddressInfo {
                    base_register_fixed: Some("PC".to_string()),
                    base_register_operand: None,
                    offset_operand: Some("uimm".to_string()),
                });
            } else if inst.name == "c.addi4spn" || inst.name == "c.addi16sp" {
                // 这类指令虽然不完全是内存访问，但是是地址计算，也处理一下
                mem_info = Some(MemoryAddressInfo {
                    base_register_fixed: Some("sp".to_string()),
                    base_register_operand: None,
                    offset_operand: inst
                        .operands
                        .iter()
                        .find(|o| o.name == "uimm" || o.name == "imm")
                        .map(|o| o.name.clone()),
                });
            } else if let Some(caps) = addr_re.captures(syntax_str) {
                // 2. 通用模式匹配
                let mut base_op = None;
                let mut base_fix = None;

                if let Some(base_match) = caps.name("base") {
                    let base_str = base_match.as_str();
                    if base_str == "sp" {
                        base_fix = Some("sp".to_string());
                    } else if base_str.starts_with('{') && base_str.ends_with('}') {
                        base_op = Some(base_str[1..base_str.len() - 1].to_string());
                    }
                }

                // 只有成功解析出基址时才认为是内存访问
                if base_op.is_some() || base_fix.is_some() {
                    let offset_op = caps
                        .name("offset")
                        .map(|m| m.as_str())
                        .map(|s| s[1..s.len() - 1].to_string()); // 去掉花括号

                    mem_info = Some(MemoryAddressInfo {
                        base_register_operand: base_op,
                        base_register_fixed: base_fix,
                        offset_operand: offset_op,
                    });
                }
            }

            if let Some(info) = mem_info {
                mem_instruction_count += 1;

                let base_disp = info
                    .base_register_operand
                    .as_deref()
                    .or(info.base_register_fixed.as_deref())
                    .unwrap_or("?");

                let off_disp = info.offset_operand.as_deref().unwrap_or("N/A (zero)");

                println!("{:<22} | {:<15} | {:<15}", inst.name, base_disp, off_disp);

                inst.memory_access = Some(info);
            }

            new_instructions.push(inst);
        }

        println!("\n--- 总结 ---");
        println!(
            "从 {} 读取到 {} 条指令，共找到 {} 条内存访问指令。",
            path.display(),
            total_instructions,
            mem_instruction_count
        );

        // 将带有内存访问信息的新指令集写回同目录的新文件
        let out_path = path.with_file_name("riscv_instructions_new.json");
        let json = serde_json::to_string_pretty(&new_instructions)?;
        std::fs::write(&out_path, json)?;
        println!("已生成新文件: {}", out_path.display());

        // 断言检查
        assert!(
            mem_instruction_count > 0,
            "未识别到任何内存访问指令，内存访问提取逻辑可能失效"
        );
        assert!(
            mem_instruction_count <= total_instructions,
            "内存访问指令数量异常，超过了总指令数量"
        );

        let lw_inst = new_instructions.iter().find(|i| i.name == "lw").unwrap();
        assert_eq!(
            lw_inst
                .memory_access
                .as_ref()
                .unwrap()
                .base_register_operand,
            Some("xs1".to_string())
        );
        assert_eq!(
            lw_inst.memory_access.as_ref().unwrap().offset_operand,
            Some("imm".to_string())
        );

        let c_lwsp_inst = new_instructions
            .iter()
            .find(|i| i.name == "c.lwsp")
            .unwrap();
        assert_eq!(
            c_lwsp_inst
                .memory_access
                .as_ref()
                .unwrap()
                .base_register_fixed,
            Some("sp".to_string())
        );
        assert_eq!(
            c_lwsp_inst.memory_access.as_ref().unwrap().offset_operand,
            Some("uimm".to_string())
        );

        let amoswap_w_inst = new_instructions
            .iter()
            .find(|i| i.name == "amoswap.w")
            .unwrap();
        assert_eq!(
            amoswap_w_inst
                .memory_access
                .as_ref()
                .unwrap()
                .base_register_operand,
            Some("xs1".to_string())
        );
        assert_eq!(
            amoswap_w_inst
                .memory_access
                .as_ref()
                .unwrap()
                .offset_operand,
            None
        );

        Ok(())
    }
}
