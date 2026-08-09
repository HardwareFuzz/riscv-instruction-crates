//! Extension selection, catalog lookup and exact toolchain `-march` construction.
//!
//! The generated [`crate::RV32Extensions`] and [`crate::RV64Extensions`] enums
//! implement [`MarchExtension`]. Validation evaluates the caller's original set
//! against Unified DB requirement branches; it never mutates that set by adding
//! dependencies. GNU and Spike flavors share architectural requirements while
//! retaining explicit provider compatibility checks.
//!
//! This module also exposes normalized per-instruction metadata used by typed
//! factories, audit planners and execution-policy selection.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Display;
use std::sync::OnceLock;

use riscv_instruction_schema::{
    AtomicOperationKind as CatalogAtomicOperation, ISABase as CatalogIsaBase,
    Instruction as CatalogInstruction, InstructionConcurrencySemantics,
    MemoryOrdering as CatalogMemoryOrdering,
};
use riscv_instruction_types::{
    AtomicInstructionProfile, AtomicMemoryOrdering, AtomicSequenceOperation,
    LrScInstructionProfile, LrScSequenceOperation,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// One satisfiable extension requirement branch.
///
/// Every name in [`all_of`](Self::all_of) must be present and every name in
/// [`none_of`](Self::none_of) must be absent.
pub struct ExtensionRequirement {
    pub all_of: &'static [&'static str],
    pub none_of: &'static [&'static str],
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Owned form of [`ExtensionRequirement`] used by runtime catalog queries.
pub struct OwnedExtensionRequirement {
    pub all_of: Vec<String>,
    pub none_of: Vec<String>,
}

/// Metadata interface generated from the Unified DB extension catalog.
pub trait MarchExtension {
    /// Return the alternative requirement branches for this extension.
    fn requirement_branches(&self) -> &'static [ExtensionRequirement] {
        &[ExtensionRequirement {
            all_of: &[],
            none_of: &[],
        }]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// External tool whose capability overlay is being validated.
pub enum MarchValidationFlavor {
    /// GNU assembler `-march` validation.
    Gnu,
    /// Spike ISA-string validation.
    Spike,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Exact extension-selection validation failure.
pub enum MarchValidationError {
    ExtensionRequires {
        ext: String,
        required: String,
    },
    ExtensionsConflict {
        left: String,
        right: String,
    },
    ExtensionOnlyForXlen {
        ext: String,
        required_xlen: u32,
    },
    UnsatisfiedExtensionRequirements {
        ext: String,
        alternatives: Vec<OwnedExtensionRequirement>,
    },
}

fn is_vector_extension_name(name: &str) -> bool {
    name == "V" || name.starts_with("Zv") || name.starts_with("Zve")
}

fn normalized_enabled_extension_names_for_xlen<T>(_xlen: u32, extensions: &[T]) -> BTreeSet<String>
where
    T: Display + MarchExtension,
{
    extensions.iter().map(ToString::to_string).collect()
}

fn validate_tool_specific_extension_names(
    xlen: u32,
    names: &BTreeSet<String>,
    _flavor: MarchValidationFlavor,
) -> Result<(), MarchValidationError> {
    let has = |name: &str| names.contains(name);

    if xlen == 64 && has("Zcf") {
        return Err(MarchValidationError::ExtensionOnlyForXlen {
            ext: "Zcf".into(),
            required_xlen: 32,
        });
    }

    if has("Xtheadvector")
        && let Some(conflict) = names
            .iter()
            .find(|name| name.as_str() != "Xtheadvector" && is_vector_extension_name(name))
    {
        return Err(MarchValidationError::ExtensionsConflict {
            left: "Xtheadvector".into(),
            right: conflict.clone(),
        });
    }

    Ok(())
}

/// Validate the caller's original extension set for an XLEN and external tool.
pub fn validate_extension_selection<T>(
    xlen: u32,
    extensions: &[T],
    flavor: MarchValidationFlavor,
) -> Result<(), MarchValidationError>
where
    T: Display + MarchExtension,
{
    let names = extensions
        .iter()
        .map(ToString::to_string)
        .collect::<BTreeSet<_>>();

    for extension in extensions {
        let extension_name = extension.to_string();
        let branches = extension.requirement_branches();
        if branches.iter().any(|branch| {
            branch
                .all_of
                .iter()
                .all(|required| names.contains(*required))
                && branch
                    .none_of
                    .iter()
                    .all(|forbidden| !names.contains(*forbidden))
        }) {
            continue;
        }

        // A conflict is definitive only when every alternative branch is
        // blocked by an explicitly selected forbidden extension. If any
        // branch remains viable after adding its missing positive
        // requirements, report the complete alternatives instead. This is
        // important for conditional bundles such as RV32 C+F: the Zca-only
        // branch is blocked by F, but the Zca+Zcf branch is still satisfiable.
        let blocking_forbidden = branches
            .iter()
            .map(|branch| {
                branch
                    .none_of
                    .iter()
                    .find(|forbidden| names.contains(**forbidden))
            })
            .collect::<Option<Vec<_>>>();
        if let Some(forbidden) = blocking_forbidden.and_then(|values| values.first().copied()) {
            return Err(MarchValidationError::ExtensionsConflict {
                left: extension_name,
                right: (*forbidden).to_string(),
            });
        }

        let alternatives = branches
            .iter()
            .map(|branch| OwnedExtensionRequirement {
                all_of: branch
                    .all_of
                    .iter()
                    .map(|name| (*name).to_string())
                    .collect(),
                none_of: branch
                    .none_of
                    .iter()
                    .map(|name| (*name).to_string())
                    .collect(),
            })
            .collect();
        return Err(MarchValidationError::UnsatisfiedExtensionRequirements {
            ext: extension_name,
            alternatives,
        });
    }

    validate_tool_specific_extension_names(xlen, &names, flavor)
}

/// ISA base used when querying embedded instruction metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstructionBase {
    /// RV32 metadata projection.
    RV32,
    /// RV64 metadata projection.
    RV64,
}

/// Runtime metadata for a concrete instruction mnemonic from the embedded catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstructionMetadata {
    mnemonic: String,
    extension: String,
    rv32_required_extensions: Vec<String>,
    rv64_required_extensions: Vec<String>,
    reads_csr: bool,
    writes_csr: bool,
    branches: bool,
    jumps: bool,
    touches_floating_point: bool,
    touches_vector_registers: bool,
    concurrency: Option<InstructionConcurrencySemantics>,
}

impl InstructionMetadata {
    /// Canonical lowercase instruction mnemonic, for example `fli.d`.
    pub fn mnemonic(&self) -> &str {
        &self.mnemonic
    }

    /// Canonical extension name, for example `Zfa`.
    pub fn extension_name(&self) -> &str {
        &self.extension
    }

    /// Encoded instruction size for the current checked-in catalog.
    ///
    /// Unified DB currently contributes 16-bit Zc-family instructions and
    /// 32-bit instructions for every other catalog family.  Consumers that
    /// emit GNU assembly use this value to prevent the assembler from silently
    /// replacing a requested 32-bit instruction with a compressed alias (or a
    /// requested compressed instruction with a non-compressed spelling).
    pub fn encoding_length_bytes(&self) -> u8 {
        if self.mnemonic.starts_with("c.")
            || self.mnemonic.starts_with("cm.")
            || matches!(
                self.extension.as_str(),
                "Zca" | "Zcb" | "Zcd" | "Zcf" | "Zclsd" | "Zcmop" | "Zcmp" | "Zcmt"
            )
        {
            2
        } else {
            4
        }
    }

    pub fn is_compressed_encoding(&self) -> bool {
        self.encoding_length_bytes() == 2
    }

    /// Unified-db-derived companion / required extensions for the given ISA base.
    pub fn required_extensions_for(&self, isa_base: InstructionBase) -> &[String] {
        match isa_base {
            InstructionBase::RV32 => &self.rv32_required_extensions,
            InstructionBase::RV64 => &self.rv64_required_extensions,
        }
    }

    pub fn reads_csr(&self) -> bool {
        self.reads_csr
    }

    pub fn writes_csr(&self) -> bool {
        self.writes_csr
    }

    pub fn branches(&self) -> bool {
        self.branches
    }

    pub fn jumps(&self) -> bool {
        self.jumps
    }

    pub fn has_control_flow(&self) -> bool {
        self.branches || self.jumps
    }

    pub fn touches_floating_point(&self) -> bool {
        self.touches_floating_point
    }

    pub fn touches_vector_registers(&self) -> bool {
        self.touches_vector_registers
    }

    /// Typed atomic/ordering/cache/translation behavior carried by the frozen
    /// catalog.  `None` means the instruction is outside the currently modeled
    /// concurrency families; consumers must not recover these semantics by
    /// parsing rendered assembly.
    pub fn concurrency_semantics(&self) -> Option<&InstructionConcurrencySemantics> {
        self.concurrency.as_ref()
    }

    /// Runtime atomic family profile for the selected XLEN. Non-RMW concurrency
    /// classes such as fences, Zalasr loads/stores, waits, and CBOs return
    /// `None` and retain their typed catalog classification separately.
    pub fn atomic_profile(&self, isa_base: InstructionBase) -> Option<AtomicInstructionProfile> {
        let semantics = self.concurrency.as_ref()?;
        let operation = match semantics.atomic_operation? {
            CatalogAtomicOperation::Swap => AtomicSequenceOperation::Swap,
            CatalogAtomicOperation::Add => AtomicSequenceOperation::Add,
            CatalogAtomicOperation::Xor => AtomicSequenceOperation::Xor,
            CatalogAtomicOperation::And => AtomicSequenceOperation::And,
            CatalogAtomicOperation::Or => AtomicSequenceOperation::Or,
            CatalogAtomicOperation::SignedMin => AtomicSequenceOperation::SignedMin,
            CatalogAtomicOperation::SignedMax => AtomicSequenceOperation::SignedMax,
            CatalogAtomicOperation::UnsignedMin => AtomicSequenceOperation::UnsignedMin,
            CatalogAtomicOperation::UnsignedMax => AtomicSequenceOperation::UnsignedMax,
            CatalogAtomicOperation::CompareAndSwap => AtomicSequenceOperation::CompareAndSwap,
            CatalogAtomicOperation::LoadReserved | CatalogAtomicOperation::StoreConditional => {
                return None;
            }
        };
        let ordering = semantics.fixed_ordering.map(|ordering| match ordering {
            CatalogMemoryOrdering::Relaxed => AtomicMemoryOrdering::Relaxed,
            CatalogMemoryOrdering::Acquire => AtomicMemoryOrdering::Acquire,
            CatalogMemoryOrdering::Release => AtomicMemoryOrdering::Release,
            CatalogMemoryOrdering::AcquireRelease => AtomicMemoryOrdering::AcquireRelease,
        });
        let catalog_base = match isa_base {
            InstructionBase::RV32 => CatalogIsaBase::RV32,
            InstructionBase::RV64 => CatalogIsaBase::RV64,
        };
        let spans = semantics.register_spans.get(&catalog_base);
        let data_register_span = semantics
            .data_operand
            .as_ref()
            .and_then(|operand| spans.and_then(|spans| spans.get(operand)))
            .copied()
            .unwrap_or(1);
        let destination_register_span = semantics
            .result_operand
            .as_ref()
            .and_then(|operand| spans.and_then(|spans| spans.get(operand)))
            .copied()
            .unwrap_or(1);
        Some(AtomicInstructionProfile {
            operation,
            access_width_bytes: semantics.access_width_bytes?,
            ordering,
            data_register_span,
            destination_register_span,
            release_on_success_only: semantics.release_on_success_only,
        })
    }

    /// Runtime profile for the typed Zalrsc LR/SC family.  This deliberately
    /// exposes the status destination of SC separately from the result
    /// destination of LR, so execution adapters do not infer that distinction
    /// from rendered assembly.
    pub fn lr_sc_profile(&self, isa_base: InstructionBase) -> Option<LrScInstructionProfile> {
        let semantics = self.concurrency.as_ref()?;
        let operation = match semantics.atomic_operation? {
            CatalogAtomicOperation::LoadReserved => match semantics.access_width_bytes? {
                4 => LrScSequenceOperation::LoadReservedWord,
                8 => LrScSequenceOperation::LoadReservedDoubleword,
                _ => return None,
            },
            CatalogAtomicOperation::StoreConditional => match semantics.access_width_bytes? {
                4 => LrScSequenceOperation::StoreConditionalWord,
                8 => LrScSequenceOperation::StoreConditionalDoubleword,
                _ => return None,
            },
            _ => return None,
        };
        let ordering = match semantics.fixed_ordering? {
            CatalogMemoryOrdering::Relaxed => AtomicMemoryOrdering::Relaxed,
            CatalogMemoryOrdering::Acquire => AtomicMemoryOrdering::Acquire,
            CatalogMemoryOrdering::Release => AtomicMemoryOrdering::Release,
            CatalogMemoryOrdering::AcquireRelease => AtomicMemoryOrdering::AcquireRelease,
        };
        let catalog_base = match isa_base {
            InstructionBase::RV32 => CatalogIsaBase::RV32,
            InstructionBase::RV64 => CatalogIsaBase::RV64,
        };
        let span = |operand: &str| {
            semantics
                .register_spans
                .get(&catalog_base)
                .and_then(|spans| spans.get(operand))
                .copied()
                .unwrap_or(1)
        };
        let address_operand = semantics.address_operand.clone()?;
        let data_operand = semantics.data_operand.clone();
        let result_operand = match operation {
            LrScSequenceOperation::LoadReservedWord
            | LrScSequenceOperation::LoadReservedDoubleword => semantics.result_operand.clone()?,
            LrScSequenceOperation::StoreConditionalWord
            | LrScSequenceOperation::StoreConditionalDoubleword => {
                semantics.status_operand.clone()?
            }
        };
        Some(LrScInstructionProfile {
            operation,
            access_width_bytes: semantics.access_width_bytes?,
            ordering,
            address_operand,
            data_register_span: data_operand.as_deref().map_or(0, span),
            result_register_span: span(&result_operand),
            data_operand,
            result_operand,
        })
    }

    /// Returns true when the primary extension and all required companion
    /// extensions are present in `allowed_extension_names`.
    pub fn is_supported_by_extensions(
        &self,
        allowed_extension_names: &BTreeSet<String>,
        isa_base: InstructionBase,
    ) -> bool {
        allowed_extension_names.contains(self.extension_name())
            && self
                .required_extensions_for(isa_base)
                .iter()
                .all(|required| allowed_extension_names.contains(required))
    }
}

/// Return exactly the extension names selected by the caller.
///
/// This function intentionally performs no dependency completion. Use
/// `validate_extension_selection` to reject incomplete selections.
pub fn expand_extension_names<T>(extensions: &[T]) -> BTreeSet<String>
where
    T: Display + MarchExtension,
{
    extensions.iter().map(ToString::to_string).collect()
}

/// Return exactly the explicitly selected extension names.
///
/// Kept as a separate API for callers that distinguish "selected" from
/// "instruction metadata supported", but it deliberately performs no
/// architectural dependency completion.
pub fn expand_enabled_extension_names<T>(extensions: &[T]) -> BTreeSet<String>
where
    T: Display,
{
    extensions.iter().map(ToString::to_string).collect()
}

pub fn expand_enabled_rv32_extension_names(
    extensions: &[crate::RV32Extensions],
) -> BTreeSet<String> {
    normalized_enabled_extension_names_for_xlen(32, extensions)
}

pub fn expand_enabled_rv64_extension_names(
    extensions: &[crate::RV64Extensions],
) -> BTreeSet<String> {
    normalized_enabled_extension_names_for_xlen(64, extensions)
}

pub fn validate_rv32_gnu_extensions(
    extensions: &[crate::RV32Extensions],
) -> Result<(), MarchValidationError> {
    validate_extension_selection(32, extensions, MarchValidationFlavor::Gnu)
}

pub fn validate_rv64_gnu_extensions(
    extensions: &[crate::RV64Extensions],
) -> Result<(), MarchValidationError> {
    validate_extension_selection(64, extensions, MarchValidationFlavor::Gnu)
}

pub fn validate_rv32_spike_extensions(
    extensions: &[crate::RV32Extensions],
) -> Result<(), MarchValidationError> {
    validate_extension_selection(32, extensions, MarchValidationFlavor::Spike)
}

pub fn validate_rv64_spike_extensions(
    extensions: &[crate::RV64Extensions],
) -> Result<(), MarchValidationError> {
    validate_extension_selection(64, extensions, MarchValidationFlavor::Spike)
}

pub fn try_build_rv32_gnu_march(
    extensions: &[crate::RV32Extensions],
) -> Result<String, MarchValidationError> {
    validate_rv32_gnu_extensions(extensions)?;
    Ok(crate::build_rv32_march(extensions))
}

pub fn try_build_rv64_gnu_march(
    extensions: &[crate::RV64Extensions],
) -> Result<String, MarchValidationError> {
    validate_rv64_gnu_extensions(extensions)?;
    Ok(crate::build_rv64_march(extensions))
}

/// Trait that resolves generated instruction enums back to the embedded instruction catalog.
pub trait InstructionMetadataLookup: Display {
    /// Returns the canonical lowercase mnemonic for this instruction value.
    fn canonical_mnemonic(&self) -> String {
        self.to_string()
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
    }

    /// Returns the embedded instruction-catalog metadata when the mnemonic
    /// corresponds to a real ISA instruction. Pseudo instructions return `None`.
    fn instruction_metadata(&self) -> Option<&'static InstructionMetadata> {
        lookup_instruction_metadata(&self.canonical_mnemonic())
    }
}

impl InstructionMetadataLookup for crate::RiscvInstruction {}
impl InstructionMetadataLookup for crate::RV32Instruction {}
impl InstructionMetadataLookup for crate::RV64Instruction {}

/// Lookup catalog metadata by canonical mnemonic. The lookup is case-insensitive.
pub fn lookup_instruction_metadata(mnemonic: &str) -> Option<&'static InstructionMetadata> {
    instruction_metadata_index().get(&mnemonic.to_ascii_lowercase())
}

fn instruction_metadata_index() -> &'static HashMap<String, InstructionMetadata> {
    static INDEX: OnceLock<HashMap<String, InstructionMetadata>> = OnceLock::new();

    INDEX.get_or_init(|| {
        let catalog = serde_json::from_str::<Vec<CatalogInstruction>>(include_str!(
            "../../assets/riscv_instructions.json"
        ))
        .expect("parse embedded riscv instruction catalog");

        let mut index = HashMap::with_capacity(catalog.len());
        for instruction in catalog {
            let mnemonic = instruction.name.to_ascii_lowercase();
            let metadata = InstructionMetadata {
                mnemonic: mnemonic.clone(),
                extension: instruction.extension.to_string(),
                rv32_required_extensions: instruction
                    .required_extensions_for(CatalogIsaBase::RV32)
                    .iter()
                    .map(ToString::to_string)
                    .collect(),
                rv64_required_extensions: instruction
                    .required_extensions_for(CatalogIsaBase::RV64)
                    .iter()
                    .map(ToString::to_string)
                    .collect(),
                reads_csr: instruction
                    .semantics
                    .csr
                    .as_ref()
                    .map(|csr| csr.reads)
                    .unwrap_or(false),
                writes_csr: instruction
                    .semantics
                    .csr
                    .as_ref()
                    .map(|csr| csr.writes)
                    .unwrap_or(false),
                branches: instruction
                    .semantics
                    .control_flow
                    .as_ref()
                    .map(|control_flow| control_flow.branches)
                    .unwrap_or(false),
                jumps: instruction
                    .semantics
                    .control_flow
                    .as_ref()
                    .map(|control_flow| control_flow.jumps)
                    .unwrap_or(false),
                touches_floating_point: instruction.uses_floating_point_registers(),
                touches_vector_registers: instruction.uses_vector_registers(),
                concurrency: instruction.semantics.concurrency.clone(),
            };

            assert!(
                index.insert(mnemonic, metadata).is_none(),
                "duplicate mnemonic in embedded riscv instruction catalog"
            );
        }

        index
    })
}

#[macro_export]
macro_rules! generate_assemble_march {
    () => {
        use riscv_instruction_types::CsrSelectionConfig as TypesCsrSelectionConfig;
        use std::collections::BTreeSet;

        #[derive(Default)]
        struct CsrDomainFlags {
            supervisor: bool,
            indirect: bool,
            hypervisor: bool,
            virtual_supervisor: bool,
            rnmi: bool,
            floating: bool,
            vector: bool,
            debug: bool,
            table_jump: bool,
        }

        impl CsrDomainFlags {
            fn finalize(mut self) -> TypesCsrSelectionConfig {
                if self.hypervisor {
                    self.supervisor = true;
                    self.virtual_supervisor = true;
                }
                TypesCsrSelectionConfig {
                    catalog_read_probes_enabled: false,
                    machine_csr_operands_enabled: true,
                    // Baseline PMP implementation/count is a platform
                    // capability, not implied by an ISA extension name.
                    pmp_csr_operands_enabled: false,
                    supervisor_csr_operands_enabled: self.supervisor,
                    indirect_csr_operands_enabled: self.indirect,
                    hypervisor_csr_operands_enabled: self.hypervisor,
                    virtual_supervisor_csr_operands_enabled: self.virtual_supervisor,
                    rnmi_csr_operands_enabled: self.rnmi,
                    floating_csr_operands_enabled: self.floating,
                    vector_csr_operands_enabled: self.vector,
                    debug_csr_operands_enabled: self.debug,
                    table_jump_csr_operands_enabled: self.table_jump,
                }
            }
        }

        /// Primary representation only models how the extension itself should appear in `-march`.
        #[derive(Clone, Copy)]
        enum PrimaryMarchAction {
            SelfLowercase,
            IntegerBase,
            FloatingF,
            FloatingD,
            FloatingQ,
            BaseCompressed,
            VectorBase,
            InsertStd(char),
            InsertOther(&'static str),
            Ignore,
            CompressedFamilyLowercase,
        }

        /// CSR hints describe side effects that do not necessarily appear in the textual `-march`.
        #[derive(Clone, Copy)]
        struct CsrDomainHint {
            supervisor: bool,
            indirect: bool,
            hypervisor: bool,
            rnmi: bool,
            debug: bool,
            table_jump: bool,
        }

        impl CsrDomainHint {
            const NONE: Self = Self {
                supervisor: false,
                indirect: false,
                hypervisor: false,
                rnmi: false,
                debug: false,
                table_jump: false,
            };

            const SUPERVISOR: Self = Self {
                supervisor: true,
                indirect: false,
                hypervisor: false,
                rnmi: false,
                debug: false,
                table_jump: false,
            };

            const HYPERVISOR: Self = Self {
                supervisor: false,
                indirect: false,
                hypervisor: true,
                rnmi: false,
                debug: false,
                table_jump: false,
            };

            const RNMI: Self = Self {
                supervisor: false,
                indirect: false,
                hypervisor: false,
                rnmi: true,
                debug: false,
                table_jump: false,
            };

            const SUPERVISOR_DEBUG: Self = Self {
                supervisor: true,
                indirect: false,
                hypervisor: false,
                rnmi: false,
                debug: true,
                table_jump: false,
            };

            const TABLE_JUMP: Self = Self {
                supervisor: false,
                indirect: false,
                hypervisor: false,
                rnmi: false,
                debug: false,
                table_jump: true,
            };

            const SUPERVISOR_INDIRECT: Self = Self {
                supervisor: true,
                indirect: true,
                hypervisor: false,
                rnmi: false,
                debug: false,
                table_jump: false,
            };
        }

        /// Textual representation and CSR-domain behavior for a named extension.
        struct NamedExtensionRule {
            extension: &'static str,
            primary_action: PrimaryMarchAction,
            csr_hint: CsrDomainHint,
        }

        const NAMED_EXTENSION_RULES: &[NamedExtensionRule] = &[
            NamedExtensionRule {
                extension: "I",
                primary_action: PrimaryMarchAction::IntegerBase,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "M",
                primary_action: PrimaryMarchAction::InsertStd('m'),
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "A",
                primary_action: PrimaryMarchAction::InsertStd('a'),
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "F",
                primary_action: PrimaryMarchAction::FloatingF,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "D",
                primary_action: PrimaryMarchAction::FloatingD,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "Q",
                primary_action: PrimaryMarchAction::FloatingQ,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "C",
                primary_action: PrimaryMarchAction::BaseCompressed,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "V",
                primary_action: PrimaryMarchAction::VectorBase,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "U",
                primary_action: PrimaryMarchAction::Ignore,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "S",
                primary_action: PrimaryMarchAction::Ignore,
                csr_hint: CsrDomainHint::SUPERVISOR,
            },
            NamedExtensionRule {
                extension: "Sm",
                primary_action: PrimaryMarchAction::Ignore,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "B",
                primary_action: PrimaryMarchAction::Ignore,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "G",
                primary_action: PrimaryMarchAction::Ignore,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "Sdext",
                primary_action: PrimaryMarchAction::Ignore,
                csr_hint: CsrDomainHint::SUPERVISOR_DEBUG,
            },
            NamedExtensionRule {
                extension: "Zalrsc",
                primary_action: PrimaryMarchAction::Ignore,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "H",
                primary_action: PrimaryMarchAction::InsertOther("h"),
                csr_hint: CsrDomainHint::HYPERVISOR,
            },
            NamedExtensionRule {
                extension: "Zaamo",
                primary_action: PrimaryMarchAction::InsertOther("zaamo"),
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "Zacas",
                primary_action: PrimaryMarchAction::InsertOther("zacas"),
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "Zalasr",
                primary_action: PrimaryMarchAction::InsertOther("zalasr"),
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "Zabha",
                primary_action: PrimaryMarchAction::InsertOther("zabha"),
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "Zcb",
                primary_action: PrimaryMarchAction::CompressedFamilyLowercase,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "Zcmp",
                primary_action: PrimaryMarchAction::CompressedFamilyLowercase,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "Zcmt",
                primary_action: PrimaryMarchAction::CompressedFamilyLowercase,
                csr_hint: CsrDomainHint::TABLE_JUMP,
            },
            NamedExtensionRule {
                extension: "Zcmop",
                primary_action: PrimaryMarchAction::CompressedFamilyLowercase,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "Zcd",
                primary_action: PrimaryMarchAction::CompressedFamilyLowercase,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "Zcf",
                primary_action: PrimaryMarchAction::CompressedFamilyLowercase,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "Zihintntl",
                primary_action: PrimaryMarchAction::SelfLowercase,
                csr_hint: CsrDomainHint::NONE,
            },
            NamedExtensionRule {
                extension: "Svinval",
                primary_action: PrimaryMarchAction::SelfLowercase,
                csr_hint: CsrDomainHint::SUPERVISOR,
            },
            NamedExtensionRule {
                extension: "Smdbltrp",
                primary_action: PrimaryMarchAction::SelfLowercase,
                csr_hint: CsrDomainHint::SUPERVISOR,
            },
            NamedExtensionRule {
                extension: "Sscsrind",
                primary_action: PrimaryMarchAction::SelfLowercase,
                csr_hint: CsrDomainHint::SUPERVISOR_INDIRECT,
            },
            NamedExtensionRule {
                extension: "Smrnmi",
                primary_action: PrimaryMarchAction::SelfLowercase,
                csr_hint: CsrDomainHint::RNMI,
            },
        ];

        fn lookup_named_extension_rule(ext_name: &str) -> Option<&'static NamedExtensionRule> {
            NAMED_EXTENSION_RULES
                .iter()
                .find(|rule| rule.extension == ext_name)
        }

        /// Shared accumulator that derives both `-march` pieces and CSR domains in one pass.
        struct ExtensionBuildState {
            std_exts: BTreeSet<char>,
            other_exts: BTreeSet<String>,
            csr_flags: CsrDomainFlags,
        }

        impl ExtensionBuildState {
            fn new(_xlen: u32) -> Self {
                Self {
                    std_exts: BTreeSet::new(),
                    other_exts: BTreeSet::new(),
                    csr_flags: CsrDomainFlags::default(),
                }
            }

            fn insert_std(&mut self, ext: char) {
                self.std_exts.insert(ext);
            }

            fn insert_other(&mut self, extension: &str) {
                self.other_exts.insert(extension.to_string());
            }

            fn insert_other_lowercase(&mut self, extension: &str) {
                self.other_exts.insert(extension.to_ascii_lowercase());
            }

            fn enable_integer_base(&mut self) {
                self.insert_std('i');
            }

            /// Base `C` itself only contributes the compressed ISA marker; companion subsets come from data-driven metadata.
            fn enable_base_compressed(&mut self) {
                self.insert_std('c');
            }

            fn enable_floating_f(&mut self) {
                self.insert_std('f');
                self.csr_flags.floating = true;
            }

            fn enable_floating_d(&mut self) {
                self.insert_std('d');
                self.csr_flags.floating = true;
            }

            fn enable_floating_q(&mut self) {
                self.insert_std('q');
                self.csr_flags.floating = true;
            }

            fn enable_vector(&mut self) {
                self.insert_std('v');
                self.csr_flags.vector = true;
            }

            fn supervisor_csr_operands_enabled(&mut self) {
                self.csr_flags.supervisor = true;
            }

            fn indirect_csr_operands_enabled(&mut self) {
                self.csr_flags.indirect = true;
            }

            fn hypervisor_csr_operands_enabled(&mut self) {
                self.csr_flags.hypervisor = true;
            }

            fn rnmi_csr_operands_enabled(&mut self) {
                self.csr_flags.rnmi = true;
            }

            fn debug_csr_operands_enabled(&mut self) {
                self.csr_flags.debug = true;
            }

            fn apply_primary_action(&mut self, action: PrimaryMarchAction, ext_name: &str) {
                match action {
                    PrimaryMarchAction::SelfLowercase => self.insert_other_lowercase(ext_name),
                    PrimaryMarchAction::IntegerBase => self.enable_integer_base(),
                    PrimaryMarchAction::FloatingF => self.enable_floating_f(),
                    PrimaryMarchAction::FloatingD => self.enable_floating_d(),
                    PrimaryMarchAction::FloatingQ => self.enable_floating_q(),
                    PrimaryMarchAction::BaseCompressed => self.enable_base_compressed(),
                    PrimaryMarchAction::VectorBase => self.enable_vector(),
                    PrimaryMarchAction::InsertStd(std_ext) => self.insert_std(std_ext),
                    PrimaryMarchAction::InsertOther(other_ext) => self.insert_other(other_ext),
                    PrimaryMarchAction::Ignore => {}
                    PrimaryMarchAction::CompressedFamilyLowercase => {
                        self.insert_other_lowercase(ext_name);
                    }
                }
            }

            /// Applies only the extension names explicitly selected by the caller.
            fn apply_primary_extension_representation(&mut self, ext_name: &str) {
                if let Some(rule) = lookup_named_extension_rule(ext_name) {
                    self.apply_primary_action(rule.primary_action, ext_name);
                    return;
                }

                if ext_name.starts_with("Zv") || ext_name.starts_with("Zve") {
                    self.csr_flags.vector = true;
                    self.insert_other_lowercase(ext_name);
                    return;
                }

                self.insert_other_lowercase(ext_name);
            }

            /// Applies CSR-domain side effects that are orthogonal to the textual `-march` pieces.
            fn apply_csr_domain_hints(&mut self, ext_name: &str) {
                let Some(rule) = lookup_named_extension_rule(ext_name) else {
                    return;
                };

                if rule.csr_hint.supervisor {
                    self.supervisor_csr_operands_enabled();
                }
                if rule.csr_hint.indirect {
                    self.indirect_csr_operands_enabled();
                }
                if rule.csr_hint.hypervisor {
                    self.hypervisor_csr_operands_enabled();
                }
                if rule.csr_hint.rnmi {
                    self.rnmi_csr_operands_enabled();
                }
                if rule.csr_hint.debug {
                    self.debug_csr_operands_enabled();
                }
                if rule.csr_hint.table_jump {
                    self.csr_flags.table_jump = true;
                }
            }

            fn apply_extension(&mut self, ext_name: &str) {
                self.apply_primary_extension_representation(ext_name);
                self.apply_csr_domain_hints(ext_name);
            }
        }

        /// Apply each explicitly selected extension at most once.
        fn apply_extension_once(
            state: &mut ExtensionBuildState,
            applied_extensions: &mut BTreeSet<String>,
            extension_name: &str,
        ) {
            if applied_extensions.insert(extension_name.to_string()) {
                state.apply_extension(extension_name);
            }
        }

        impl ExtensionBuildState {
            fn into_march(self, base: &str) -> String {
                assemble_march(base, self.std_exts, self.other_exts)
            }

            fn into_csr_config(self) -> TypesCsrSelectionConfig {
                self.csr_flags.finalize()
            }
        }

        /// Assemble the collected extension components into the final `-march` string.
        fn assemble_march(
            base: &str,
            mut std_exts: BTreeSet<char>,
            other_exts: BTreeSet<String>,
        ) -> String {
            // If no extensions were requested, return only the base integer ISA marker `i`.
            if std_exts.is_empty() && other_exts.is_empty() {
                return format!("{}i", base);
            }

            // Any non-empty extension set still requires the base `i` extension.
            std_exts.insert('i');

            // Build the standard-extension segment in canonical order (IMAFDQCV).
            let mut std_str = String::new();
            let canonical_order = "imafdqcv";

            for ext_char in canonical_order.chars() {
                if std_exts.remove(&ext_char) {
                    std_str.push(ext_char);
                }
            }
            // Append any remaining standard extensions outside canonical order in sorted order.
            for ext_char in std_exts {
                std_str.push(ext_char);
            }

            let mut result = format!("{}{}", base, std_str);

            // Append all other extensions separated by underscores. `BTreeSet` keeps them sorted.
            if !other_exts.is_empty() {
                let other_str = other_exts.into_iter().collect::<Vec<String>>().join("_");
                result.push('_');
                result.push_str(&other_str);
            }

            result
        }

        fn collect_extension_state<T: std::fmt::Display + crate::march_util::MarchExtension>(
            xlen: u32,
            extensions: &[T],
        ) -> ExtensionBuildState {
            let mut state = ExtensionBuildState::new(xlen);
            let mut applied_extensions = BTreeSet::new();

            for ext in extensions {
                let extension_name = ext.to_string();
                apply_extension_once(&mut state, &mut applied_extensions, &extension_name);
            }

            state
        }

        fn build_march_from_extensions<T: std::fmt::Display + crate::march_util::MarchExtension>(
            base: &str,
            xlen: u32,
            extensions: &[T],
        ) -> String {
            collect_extension_state(xlen, extensions).into_march(base)
        }

        fn csr_config_from_extensions<T: std::fmt::Display + crate::march_util::MarchExtension>(
            xlen: u32,
            extensions: &[T],
        ) -> TypesCsrSelectionConfig {
            collect_extension_state(xlen, extensions).into_csr_config()
        }

        /// Build a RISC-V `-march` string from the given `RV32Extensions` slice.
        pub fn build_rv32_march(extensions: &[RV32Extensions]) -> String {
            build_march_from_extensions("rv32", 32, extensions)
        }

        /// Derive the CSR-domain configuration implied by an `RV32Extensions` set.
        pub fn csr_config_from_rv32_extensions(
            extensions: &[RV32Extensions],
        ) -> TypesCsrSelectionConfig {
            csr_config_from_extensions(32, extensions)
        }

        /// Build a RISC-V `-march` string from the given `RV64Extensions` slice.
        pub fn build_rv64_march(extensions: &[RV64Extensions]) -> String {
            build_march_from_extensions("rv64", 64, extensions)
        }

        /// Derive the CSR-domain configuration implied by an `RV64Extensions` set.
        pub fn csr_config_from_rv64_extensions(
            extensions: &[RV64Extensions],
        ) -> TypesCsrSelectionConfig {
            csr_config_from_extensions(64, extensions)
        }
    };
}

#[cfg(test)]
mod tests {
    use std::fmt;

    use crate::march_util::{
        ExtensionRequirement, InstructionBase, InstructionMetadataLookup, MarchValidationError,
        expand_enabled_extension_names, expand_enabled_rv64_extension_names,
        expand_extension_names, lookup_instruction_metadata, try_build_rv64_gnu_march,
        validate_rv32_gnu_extensions, validate_rv64_gnu_extensions, validate_rv64_spike_extensions,
    };
    use riscv_instruction_types::ValidatedValue;

    #[derive(Clone, Copy)]
    pub(crate) enum RV32Extensions {
        Dummy,
    }

    impl fmt::Display for RV32Extensions {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Dummy => write!(f, "I"),
            }
        }
    }

    impl super::MarchExtension for RV32Extensions {}

    #[derive(Clone, Copy)]
    pub(crate) enum RV64Extensions {
        Dummy,
    }

    impl fmt::Display for RV64Extensions {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Dummy => write!(f, "I"),
            }
        }
    }

    impl super::MarchExtension for RV64Extensions {}

    crate::generate_assemble_march!();

    #[derive(Clone, Copy)]
    enum FakeMarchExtension {
        WeirdVector,
    }

    impl fmt::Display for FakeMarchExtension {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::WeirdVector => write!(f, "Zve32x-test"),
            }
        }
    }

    impl fmt::Debug for FakeMarchExtension {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::WeirdVector => write!(f, "Zve32x_test"),
            }
        }
    }

    impl super::MarchExtension for FakeMarchExtension {}

    #[derive(Clone, Copy)]
    enum FakeCsrExtension {
        DebugSupervisor,
    }

    impl fmt::Display for FakeCsrExtension {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::DebugSupervisor => write!(f, "Sdext"),
            }
        }
    }

    impl fmt::Debug for FakeCsrExtension {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::DebugSupervisor => write!(f, "Sdext_sanitized"),
            }
        }
    }

    impl super::MarchExtension for FakeCsrExtension {}

    fn build_fake_march(extensions: &[FakeMarchExtension]) -> String {
        build_march_from_extensions("rv32", 32, extensions)
    }

    fn build_fake_csr_march(extensions: &[FakeCsrExtension]) -> String {
        build_march_from_extensions("rv64", 64, extensions)
    }

    fn build_fake_csr_config(
        extensions: &[FakeCsrExtension],
    ) -> riscv_instruction_types::CsrSelectionConfig {
        csr_config_from_extensions(64, extensions)
    }

    #[derive(Clone, Copy)]
    enum FakeExtension {
        B,
        F,
        Q,
        Zaamo,
        Zabha,
        Zcb,
        Zcmop,
        Zalasr,
        H,
        Sm,
        Smdbltrp,
        Sscsrind,
        Zvfbfmin,
    }

    impl fmt::Display for FakeExtension {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::B => write!(f, "B"),
                Self::F => write!(f, "F"),
                Self::Q => write!(f, "Q"),
                Self::Zaamo => write!(f, "Zaamo"),
                Self::Zabha => write!(f, "Zabha"),
                Self::Zcb => write!(f, "Zcb"),
                Self::Zcmop => write!(f, "Zcmop"),
                Self::Zalasr => write!(f, "Zalasr"),
                Self::H => write!(f, "H"),
                Self::Sm => write!(f, "Sm"),
                Self::Smdbltrp => write!(f, "Smdbltrp"),
                Self::Sscsrind => write!(f, "Sscsrind"),
                Self::Zvfbfmin => write!(f, "Zvfbfmin"),
            }
        }
    }

    impl fmt::Debug for FakeExtension {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::B => write!(f, "B_sanitized"),
                Self::F => write!(f, "F_sanitized"),
                Self::Q => write!(f, "Q_sanitized"),
                Self::Zaamo => write!(f, "Zaamo_sanitized"),
                Self::Zabha => write!(f, "Zabha_sanitized"),
                Self::Zcb => write!(f, "Zcb_sanitized"),
                Self::Zcmop => write!(f, "Zcmop_sanitized"),
                Self::Zalasr => write!(f, "Zalasr_sanitized"),
                Self::H => write!(f, "H_sanitized"),
                Self::Sm => write!(f, "Sm_sanitized"),
                Self::Smdbltrp => write!(f, "Smdbltrp_sanitized"),
                Self::Sscsrind => write!(f, "Sscsrind_sanitized"),
                Self::Zvfbfmin => write!(f, "Zvfbfmin_sanitized"),
            }
        }
    }

    impl super::MarchExtension for FakeExtension {
        fn requirement_branches(&self) -> &'static [ExtensionRequirement] {
            match self {
                Self::Zvfbfmin => &[ExtensionRequirement {
                    all_of: &["F"],
                    none_of: &[],
                }],
                _ => &[ExtensionRequirement {
                    all_of: &[],
                    none_of: &[],
                }],
            }
        }
    }

    #[derive(Clone, Copy)]
    enum FakeDataDrivenExtension {
        Demo,
    }

    impl fmt::Display for FakeDataDrivenExtension {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Demo => write!(f, "Zdemo"),
            }
        }
    }

    impl super::MarchExtension for FakeDataDrivenExtension {
        fn requirement_branches(&self) -> &'static [ExtensionRequirement] {
            match self {
                Self::Demo => &[ExtensionRequirement {
                    all_of: &["M", "Zbb"],
                    none_of: &[],
                }],
            }
        }
    }

    fn build_fake_rv32_march(extensions: &[FakeExtension]) -> String {
        build_march_from_extensions("rv32", 32, extensions)
    }

    fn build_fake_rv64_march(extensions: &[FakeExtension]) -> String {
        build_march_from_extensions("rv64", 64, extensions)
    }

    fn build_fake_rv64_csr_config(
        extensions: &[FakeExtension],
    ) -> riscv_instruction_types::CsrSelectionConfig {
        csr_config_from_extensions(64, extensions)
    }

    fn build_fake_data_driven_march(extensions: &[FakeDataDrivenExtension]) -> String {
        build_march_from_extensions("rv64", 64, extensions)
    }

    #[test]
    fn build_march_from_extensions_uses_display_names() {
        assert_eq!(
            build_fake_march(&[FakeMarchExtension::WeirdVector]),
            "rv32i_zve32x-test"
        );
    }

    #[test]
    fn csr_config_from_extensions_uses_display_names() {
        let config = build_fake_csr_config(&[FakeCsrExtension::DebugSupervisor]);

        assert!(config.machine_csr_operands_enabled);
        assert!(config.supervisor_csr_operands_enabled);
        assert!(config.debug_csr_operands_enabled);
        assert_eq!(
            build_fake_csr_march(&[FakeCsrExtension::DebugSupervisor]),
            "rv64i"
        );
    }

    #[test]
    fn zcmt_enables_the_table_jump_csr_domain() {
        let config = crate::csr_config_from_rv64_extensions(&[crate::RV64Extensions::Zcmt]);

        assert!(config.machine_csr_operands_enabled);
        assert!(config.table_jump_csr_operands_enabled);
        assert!(!config.supervisor_csr_operands_enabled);
        assert!(!config.debug_csr_operands_enabled);
    }

    #[test]
    fn generated_wrapper_functions_smoke_test() {
        assert_eq!(build_rv32_march(&[RV32Extensions::Dummy]), "rv32i");
        assert_eq!(build_rv64_march(&[RV64Extensions::Dummy]), "rv64i");

        let rv32_csr = csr_config_from_rv32_extensions(&[RV32Extensions::Dummy]);
        let rv64_csr = csr_config_from_rv64_extensions(&[RV64Extensions::Dummy]);

        assert!(rv32_csr.machine_csr_operands_enabled);
        assert!(rv64_csr.machine_csr_operands_enabled);
        assert!(!rv32_csr.supervisor_csr_operands_enabled);
        assert!(!rv64_csr.supervisor_csr_operands_enabled);
    }

    #[test]
    fn build_march_from_extensions_does_not_complete_dependencies() {
        assert_eq!(
            build_fake_data_driven_march(&[FakeDataDrivenExtension::Demo]),
            "rv64i_zdemo"
        );
    }

    #[test]
    fn zcb_keeps_base_c_extras_separate() {
        assert_eq!(build_fake_rv32_march(&[FakeExtension::Zcb]), "rv32i_zcb");
        assert_eq!(build_fake_rv64_march(&[FakeExtension::Zcb]), "rv64i_zcb");
    }

    #[test]
    fn march_builder_never_adds_compatibility_extensions() {
        assert_eq!(build_fake_rv64_march(&[FakeExtension::B]), "rv64i");
        assert_eq!(
            build_fake_rv64_march(&[FakeExtension::Zaamo]),
            "rv64i_zaamo"
        );
        assert_eq!(
            build_fake_rv64_march(&[FakeExtension::Zabha]),
            "rv64i_zabha"
        );
        assert_eq!(
            build_fake_rv64_march(&[FakeExtension::Zalasr]),
            "rv64i_zalasr"
        );
        assert_eq!(
            build_fake_rv64_march(&[FakeExtension::Smdbltrp]),
            "rv64i_smdbltrp"
        );
    }

    #[test]
    fn compressed_extensions_do_not_enable_c_or_other_extensions() {
        assert_eq!(
            build_fake_rv32_march(&[FakeExtension::Zcmop]),
            "rv32i_zcmop"
        );
        assert_eq!(
            build_fake_rv64_march(&[FakeExtension::Zcmop]),
            "rv64i_zcmop"
        );
    }

    #[test]
    fn hypervisor_and_vector_floating_extensions_drive_csr_domains() {
        let hypervisor = build_fake_rv64_csr_config(&[FakeExtension::H]);
        assert!(hypervisor.machine_csr_operands_enabled);
        assert!(hypervisor.supervisor_csr_operands_enabled);
        assert!(hypervisor.hypervisor_csr_operands_enabled);
        assert!(hypervisor.virtual_supervisor_csr_operands_enabled);

        let vector_floating =
            build_fake_rv64_csr_config(&[FakeExtension::Zvfbfmin, FakeExtension::F]);
        assert!(vector_floating.machine_csr_operands_enabled);
        assert!(vector_floating.vector_csr_operands_enabled);
        assert!(vector_floating.floating_csr_operands_enabled);
    }

    #[test]
    fn sscsrind_enables_only_the_typed_indirect_selector_domain() {
        let config = build_fake_rv64_csr_config(&[FakeExtension::Sscsrind]);
        assert!(config.machine_csr_operands_enabled);
        assert!(config.supervisor_csr_operands_enabled);
        assert!(config.indirect_csr_operands_enabled);
        assert_eq!(
            build_fake_rv64_march(&[FakeExtension::Sscsrind]),
            "rv64i_sscsrind"
        );
    }

    #[test]
    fn floating_standard_extensions_no_longer_inject_unrelated_prefixed_extensions() {
        assert_eq!(build_fake_rv64_march(&[FakeExtension::F]), "rv64if");
        assert_eq!(build_fake_rv64_march(&[FakeExtension::Q]), "rv64iq");
    }

    #[test]
    fn gnu_validation_requires_explicit_q_dependency_chain() {
        let incomplete = validate_rv64_gnu_extensions(&[crate::RV64Extensions::Q]).unwrap_err();
        assert!(matches!(
            incomplete,
            MarchValidationError::UnsatisfiedExtensionRequirements { ref ext, .. } if ext == "Q"
        ));
        let complete = [
            crate::RV64Extensions::Q,
            crate::RV64Extensions::D,
            crate::RV64Extensions::F,
            crate::RV64Extensions::Zicsr,
        ];
        validate_rv64_gnu_extensions(&complete).unwrap();
        assert_eq!(
            try_build_rv64_gnu_march(&complete).unwrap(),
            crate::build_rv64_march(&complete)
        );

        let expanded = expand_enabled_rv64_extension_names(&[crate::RV64Extensions::Q]);
        assert!(expanded.contains("Q"));
        assert!(!expanded.contains("D"));
        assert!(!expanded.contains("F"));
    }

    #[test]
    fn gnu_validation_rejects_zcmp_with_zcd() {
        let err = validate_rv64_gnu_extensions(&[
            crate::RV64Extensions::Zcmp,
            crate::RV64Extensions::Zcd,
            crate::RV64Extensions::Zca,
            crate::RV64Extensions::D,
            crate::RV64Extensions::F,
            crate::RV64Extensions::Zicsr,
        ])
        .unwrap_err();
        assert_eq!(
            err,
            MarchValidationError::ExtensionsConflict {
                left: "Zcmp".into(),
                right: "Zcd".into(),
            }
        );
    }

    #[test]
    fn rv32_c_with_f_reports_missing_zcf_instead_of_a_false_c_f_conflict() {
        let err = validate_rv32_gnu_extensions(&[
            crate::RV32Extensions::I,
            crate::RV32Extensions::F,
            crate::RV32Extensions::C,
            crate::RV32Extensions::Zicsr,
            crate::RV32Extensions::Zca,
        ])
        .unwrap_err();

        assert!(matches!(
            err,
            MarchValidationError::UnsatisfiedExtensionRequirements { ref ext, .. } if ext == "C"
        ));
    }

    #[test]
    fn spike_validation_rejects_zcmt_with_zcd() {
        let err = validate_rv64_spike_extensions(&[
            crate::RV64Extensions::Zcmt,
            crate::RV64Extensions::Zcd,
            crate::RV64Extensions::Zca,
            crate::RV64Extensions::D,
            crate::RV64Extensions::F,
            crate::RV64Extensions::Zicsr,
        ])
        .unwrap_err();
        assert_eq!(
            err,
            MarchValidationError::ExtensionsConflict {
                left: "Zcmt".into(),
                right: "Zcd".into(),
            }
        );
    }

    #[test]
    fn gnu_validation_rejects_zfinx_with_float_family_members() {
        let err = validate_rv64_gnu_extensions(&[
            crate::RV64Extensions::Zfinx,
            crate::RV64Extensions::Zicsr,
            crate::RV64Extensions::F,
        ])
        .unwrap_err();
        assert_eq!(
            err,
            MarchValidationError::ExtensionsConflict {
                left: "Zfinx".into(),
                right: "F".into(),
            }
        );
    }

    #[test]
    fn sm_does_not_emit_unsupported_prefixed_march_fragment() {
        assert_eq!(build_fake_rv32_march(&[FakeExtension::Sm]), "rv32i");
        assert_eq!(build_fake_rv64_march(&[FakeExtension::Sm]), "rv64i");
    }

    #[test]
    fn expand_extension_names_returns_only_explicit_selection() {
        let expanded = expand_extension_names(&[crate::RV64Extensions::Zfh]);
        assert!(expanded.contains("Zfh"));
        assert_eq!(expanded.len(), 1);
    }

    #[test]
    fn expand_enabled_extension_names_stays_narrow_for_selected_extensions() {
        let expanded = expand_enabled_extension_names(&[crate::RV64Extensions::D]);
        assert!(expanded.contains("D"));
        assert!(!expanded.contains("F"));
        assert!(!expanded.contains("Zfa"));
        assert!(!expanded.contains("Zicsr"));
    }

    #[test]
    fn lookup_instruction_metadata_exposes_required_extensions() {
        let metadata = lookup_instruction_metadata("fli.d").expect("metadata for fli.d");
        assert_eq!(metadata.extension_name(), "D");
        assert!(
            metadata
                .required_extensions_for(InstructionBase::RV64)
                .iter()
                .any(|required| required == "Zfa")
        );
        assert!(
            metadata
                .required_extensions_for(InstructionBase::RV64)
                .iter()
                .any(|required| required == "F")
        );
    }

    #[test]
    fn zcb_instruction_prerequisites_match_the_latest_unified_db_contracts() {
        let zext_b = lookup_instruction_metadata("c.zext.b").expect("metadata for c.zext.b");
        assert_eq!(zext_b.extension_name(), "Zcb");
        assert!(zext_b.required_extensions_for(InstructionBase::RV32) == &["Zca".to_string()]);
        assert!(zext_b.required_extensions_for(InstructionBase::RV64) == &["Zca".to_string()]);

        let zext_w = lookup_instruction_metadata("c.zext.w").expect("metadata for c.zext.w");
        assert_eq!(
            zext_w.required_extensions_for(InstructionBase::RV64),
            &["Zba".to_string(), "Zca".to_string()]
        );
    }

    #[test]
    fn instruction_metadata_lookup_uses_generated_instruction_values() {
        let instruction = crate::RiscvInstruction::RV64(crate::RV64Instruction::D(
            crate::RV64DInstructions::FLI_D(crate::RV64_D_FLI_D {
                fd: riscv_instruction_types::FloatingPointRegister::new(1).expect("valid fd"),
                uimm: riscv_instruction_types::FliConstant::MinNormal,
            }),
        ));

        let metadata = instruction
            .instruction_metadata()
            .expect("generated instruction should resolve to catalog metadata");
        assert_eq!(metadata.mnemonic(), "fli.d");
        assert_eq!(metadata.extension_name(), "D");
    }

    #[test]
    fn instruction_metadata_distinguishes_compressed_and_standard_encodings() {
        let compressed = lookup_instruction_metadata("c.ebreak").expect("metadata for c.ebreak");
        let standard = lookup_instruction_metadata("ebreak").expect("metadata for ebreak");

        assert_eq!(compressed.encoding_length_bytes(), 2);
        assert!(compressed.is_compressed_encoding());
        assert_eq!(standard.encoding_length_bytes(), 4);
        assert!(!standard.is_compressed_encoding());
    }

    #[test]
    fn compressed_catalog_families_and_mnemonics_remain_in_sync() {
        for metadata in super::instruction_metadata_index().values() {
            let compressed_name =
                metadata.mnemonic().starts_with("c.") || metadata.mnemonic().starts_with("cm.");
            assert_eq!(
                metadata.is_compressed_encoding(),
                compressed_name,
                "catalog width classification drifted for {} ({})",
                metadata.mnemonic(),
                metadata.extension_name()
            );
        }
    }

    #[test]
    fn instruction_metadata_support_check_uses_primary_and_required_extensions() {
        let metadata = lookup_instruction_metadata("fmin.h").expect("metadata for fmin.h");

        let without_zfh =
            expand_extension_names(&[crate::RV64Extensions::I, crate::RV64Extensions::F]);
        assert!(!metadata.is_supported_by_extensions(&without_zfh, InstructionBase::RV64));

        let mut with_zfh = metadata
            .required_extensions_for(InstructionBase::RV64)
            .iter()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        with_zfh.insert(metadata.extension_name().to_string());
        assert!(metadata.is_supported_by_extensions(&with_zfh, InstructionBase::RV64));
    }
}
