//! Stable identifiers for the implemented paired-fragment templates.
//!
//! Template availability is derived from the request's XLEN, enabled
//! extensions, and concrete execution/layout facts needed by that template.
//! There is no separately maintained scenario allow-list or deny-list.

use std::fmt;
use std::str::FromStr;

use riscv_instruction_types::FragmentKind;
use serde::{Deserialize, Serialize};

use super::{FragmentProgramRequest, FragmentValidationError, selectable_variants_for_request};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FragmentScenario {
    B0,
    B1,
    B2,
    B3,
    B4,
    S01,
    S02,
    S03,
    S04,
    S05,
    S06,
    S07,
    S08,
    S09,
    S10,
    S11,
    S12,
    S13,
    S14,
    S15,
    S16,
    S17,
    S18,
    S19,
    S20,
    S21,
    S22,
}

impl FragmentScenario {
    pub const ALL: [Self; 27] = [
        Self::B0,
        Self::B1,
        Self::B2,
        Self::B3,
        Self::B4,
        Self::S01,
        Self::S02,
        Self::S03,
        Self::S04,
        Self::S05,
        Self::S06,
        Self::S07,
        Self::S08,
        Self::S09,
        Self::S10,
        Self::S11,
        Self::S12,
        Self::S13,
        Self::S14,
        Self::S15,
        Self::S16,
        Self::S17,
        Self::S18,
        Self::S19,
        Self::S20,
        Self::S21,
        Self::S22,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::B0 => "B0",
            Self::B1 => "B1",
            Self::B2 => "B2",
            Self::B3 => "B3",
            Self::B4 => "B4",
            Self::S01 => "S01",
            Self::S02 => "S02",
            Self::S03 => "S03",
            Self::S04 => "S04",
            Self::S05 => "S05",
            Self::S06 => "S06",
            Self::S07 => "S07",
            Self::S08 => "S08",
            Self::S09 => "S09",
            Self::S10 => "S10",
            Self::S11 => "S11",
            Self::S12 => "S12",
            Self::S13 => "S13",
            Self::S14 => "S14",
            Self::S15 => "S15",
            Self::S16 => "S16",
            Self::S17 => "S17",
            Self::S18 => "S18",
            Self::S19 => "S19",
            Self::S20 => "S20",
            Self::S21 => "S21",
            Self::S22 => "S22",
        }
    }

    /// The canonical generated shape for this implemented handbook entry.
    pub const fn shape(self) -> (FragmentKind, &'static str) {
        use FragmentKind::*;
        match self {
            Self::B0 => (Reg, "register-chain"),
            Self::B1 => (PrivateMem, "private-memory-mix"),
            Self::B2 => (SharedRead, "shared-table-read"),
            Self::B3 => (StableUpdate, "runtime-init-invariant"),
            Self::B4 => (OrderedShared, "bidirectional-snapshot"),
            Self::S01 => (SharedRead, "byte-lane-split"),
            Self::S02 => (PrivateMem, "store-merge"),
            Self::S03 => (PrivateMem, "forwarding-guard"),
            Self::S04 => (OrderedShared, "static-va-alias"),
            Self::S05 => (PrivateMem, "cross-page-access"),
            Self::S06 => (OrderedShared, "false-sharing"),
            Self::S07 => (StableUpdate, "known-image-mirror"),
            Self::S08 => (OrderedShared, "warm-handoff"),
            Self::S09 => (OrderedShared, "corr"),
            Self::S10 => (OrderedShared, "data-dependency-cycle"),
            Self::S11 => (OrderedShared, "control-dependency-cycle"),
            Self::S12 => (OrderedShared, "ppo13"),
            Self::S13 => (OrderedShared, "ppo12"),
            Self::S14 => (OrderedShared, "control-amo"),
            Self::S15 => (PrivateMem, "lr-sc-retry"),
            Self::S16 => (StableUpdate, "guaranteed-cas"),
            Self::S17 => (OrderedShared, "code-version-publish"),
            Self::S18 => (OrderedShared, "leaf-pte-publish"),
            Self::S19 => (OrderedShared, "expected-page-fault"),
            Self::S20 => (OrderedShared, "cmo-preserve"),
            Self::S21 => (OrderedShared, "fp-rounding"),
            Self::S22 => (OrderedShared, "vector-frozen"),
        }
    }

    pub fn is_available(self, request: &FragmentProgramRequest) -> bool {
        let (kind, variant) = self.shape();
        request.validate().is_ok()
            && selectable_variants_for_request(request)
                .iter()
                .any(|(selected, shape)| *selected == kind && shape.name == variant)
    }
}

impl fmt::Display for FragmentScenario {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for FragmentScenario {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|scenario| value.eq_ignore_ascii_case(scenario.as_str()))
            .ok_or_else(|| format!("unknown handbook scenario `{value}`"))
    }
}

/// List implemented templates supported by the current request.
///
/// This is an informational view of the same derived XLEN/extension/runtime
/// requirements used by the generator; callers do not configure this list.
pub fn available_scenarios(request: &FragmentProgramRequest) -> Vec<FragmentScenario> {
    if request.validate().is_err() {
        return Vec::new();
    }
    let domain = selectable_variants_for_request(request);
    FragmentScenario::ALL
        .into_iter()
        .filter(|scenario| {
            let (kind, variant) = scenario.shape();
            domain
                .iter()
                .any(|(selected, shape)| *selected == kind && shape.name == variant)
        })
        .collect()
}

impl FragmentProgramRequest {
    /// Focus one available handbook shape without changing its requirements.
    /// The remaining instances keep their usual weighted generation domain.
    pub fn focus_scenario(
        &mut self,
        scenario: FragmentScenario,
    ) -> Result<(), FragmentValidationError> {
        let (kind, variant) = scenario.shape();
        if !selectable_variants_for_request(self)
            .iter()
            .any(|(selected, shape)| *selected == kind && shape.name == variant)
        {
            return Err(FragmentValidationError::CapabilityUnavailable(format!(
                "{scenario} is unsupported by the request's XLEN, extensions, layout or execution contract"
            )));
        }
        let mut candidate = self.clone();
        candidate.focus_variant = Some(format!("{}::{variant}", kind.as_str()));
        candidate
            .validate()
            .map_err(FragmentValidationError::Request)?;
        self.focus_variant = candidate.focus_variant;
        Ok(())
    }
}
