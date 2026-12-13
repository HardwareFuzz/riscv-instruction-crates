//! Byte-range and register-set algebra for the paired-fragment generator.
//!
//! Every resource question in this subsystem is a byte question. A fragment
//! declares the byte ranges it may read and write; the composer answers
//! "do these two fragments conflict?" by intersecting those ranges. A range
//! list that is not merged would let a `sd` at offset 0 and an `sw` at offset
//! 4 look disjoint when they are not.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

/// A set of integer register numbers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegSet(pub BTreeSet<u8>);

impl RegSet {
    pub fn new() -> Self {
        Self(BTreeSet::new())
    }

    pub fn from_range(min: u8, max: u8) -> Self {
        Self((min..=max).collect())
    }

    pub fn insert(&mut self, register: u8) {
        self.0.insert(register);
    }

    pub fn contains(&self, register: u8) -> bool {
        self.0.contains(&register)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = u8> + '_ {
        self.0.iter().copied()
    }

    pub fn union(&self, other: &Self) -> Self {
        Self(self.0.union(&other.0).copied().collect())
    }

    pub fn intersection(&self, other: &Self) -> Self {
        Self(self.0.intersection(&other.0).copied().collect())
    }

    pub fn difference(&self, other: &Self) -> Self {
        Self(self.0.difference(&other.0).copied().collect())
    }

    pub fn intersects(&self, other: &Self) -> bool {
        !self.0.is_disjoint(&other.0)
    }

    /// Build a set from an explicit register list.
    pub fn from_numbers(numbers: &[u8]) -> Self {
        Self(numbers.iter().copied().collect())
    }

    /// Deterministically pick `count` registers outside `exclude`, lowest
    /// number first.
    pub fn take_outside(&self, exclude: &Self, count: usize) -> Option<Vec<u8>> {
        let picked = self
            .0
            .iter()
            .copied()
            .filter(|register| !exclude.contains(*register))
            .take(count)
            .collect::<Vec<_>>();
        (picked.len() == count).then_some(picked)
    }
}

/// A half-open byte interval `[start, end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ByteRange {
    pub start: u64,
    pub end: u64,
}

impl ByteRange {
    pub fn new(start: u64, width: u64) -> Self {
        Self {
            start,
            end: start.saturating_add(width),
        }
    }

    pub fn len(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.end <= self.start
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start < other.end && other.start < self.end
    }
}

/// A normalized set of byte intervals: sorted and merged, so overlap tests are
/// exact rather than dependent on how the ranges were accumulated.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByteSet(pub Vec<ByteRange>);

impl ByteSet {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    pub fn insert(&mut self, range: ByteRange) {
        if range.is_empty() {
            return;
        }
        self.0.push(range);
        self.normalize();
    }

    fn normalize(&mut self) {
        self.0.sort_by_key(|range| (range.start, range.end));
        let mut merged: Vec<ByteRange> = Vec::with_capacity(self.0.len());
        for range in self.0.drain(..) {
            match merged.last_mut() {
                Some(last) if range.start <= last.end => {
                    last.end = last.end.max(range.end);
                }
                _ => merged.push(range),
            }
        }
        self.0 = merged;
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &ByteRange> + '_ {
        self.0.iter()
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        // The tuple field is public and serde can construct an unnormalized
        // set. Do not let a shuffled caller-provided list hide a byte conflict.
        self.0
            .iter()
            .any(|left| other.0.iter().any(|right| left.overlaps(right)))
    }

    pub fn contains_range(&self, range: ByteRange) -> bool {
        !range.is_empty()
            && self
                .iter()
                .any(|owned| owned.start <= range.start && range.end <= owned.end)
    }

    /// Validate the public/serialized representation before using it as a
    /// resource contract. Empty, reversed and noncanonical intervals are not
    /// silently dropped from a contract.
    pub fn is_canonical_within(&self, limit: u64) -> bool {
        self.0
            .iter()
            .all(|range| !range.is_empty() && range.end <= limit)
            && self.0.windows(2).all(|pair| pair[0].end < pair[1].start)
    }

    pub fn union(&self, other: &Self) -> Self {
        let mut merged = Self::new();
        for range in self.0.iter().chain(other.0.iter()) {
            merged.insert(*range);
        }
        merged
    }
}

/// Byte ranges inside one named object.
///
/// The generator puts every shared and owner-private byte in the single
/// capsule data object, so "which object" is always the same symbol and only
/// the offsets differ. Keeping the name lets a future layout move an object
/// without changing the conflict algebra.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemorySet {
    pub object_id: String,
    pub ranges: ByteSet,
}

impl MemorySet {
    pub fn new(object_id: impl Into<String>) -> Self {
        Self {
            object_id: object_id.into(),
            ranges: ByteSet::new(),
        }
    }

    pub fn insert(&mut self, range: ByteRange) {
        self.ranges.insert(range);
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.object_id == other.object_id && self.ranges.overlaps(&other.ranges)
    }
}

/// The register and memory permissions of one fragment, as declared by its spec and
/// as re-derived from the instructions it actually emitted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceCfg {
    /// Ordinary registers this fragment may write, per hart.
    pub private_regs: Vec<RegSet>,
    /// Registers both harts may use.
    pub common_regs: RegSet,
    /// Registers this fragment only reads, per hart.
    pub readonly_regs: Vec<RegSet>,
    /// Temporary registers this fragment owns, per hart.
    pub temp_regs: Vec<RegSet>,
    /// Provider-relative address registers, separate from ordinary data and TEMP.
    #[serde(default)]
    pub address_regs: Vec<RegSet>,
    /// Owner-private mutable bytes, per hart.
    pub private_mem: Vec<MemorySet>,
    /// Shared bytes that are only read while this fragment is effective.
    pub shared_ro_mem: MemorySet,
    /// Shared bytes used by constrained updates or closed protocols.
    pub shared_rw_mem: MemorySet,
}

/// Register permission used by [`FragmentResourceAllocator`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FragmentRegisterRole {
    /// Registers the fragment may write, including its common writable set.
    Writable,
    /// Registers the fragment may read without owning their value.
    ReadOnly,
    /// Registers reserved for retry or protocol temporaries.
    Temporary,
    /// Registers reserved for provider-relative addresses, never poll state.
    Address,
}

/// Memory permission used by [`FragmentResourceAllocator`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FragmentMemoryRole {
    /// Owner-private bytes for the selected hart.
    Private(u32),
    /// Shared bytes that may only be read.
    SharedReadOnly,
    /// Shared bytes that may be updated under a constrained protocol.
    SharedReadWrite,
}

/// Whether a reservation may overlap an existing reservation owned by the
/// same logical resource owner and role. The default allocator API forbids
/// aliases; the composer uses this narrow option for fragments that reuse the
/// same physical register or memory window in separate completed capsules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FragmentResourceAliasPolicy {
    Forbid,
    SameOwnerSameRole,
    /// Permit the same physical owner to expose a byte/register through a
    /// different logical role, as with an exchanged private window at a
    /// later completed fragment boundary.
    SameOwner,
}

/// Stable handle returned for a successful register or byte reservation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FragmentResourceLeaseId(u64);

static NEXT_FRAGMENT_RESOURCE_LEASE_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FragmentResourceAllocationError(pub String);

impl fmt::Display for FragmentResourceAllocationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for FragmentResourceAllocationError {}

#[derive(Debug, Clone, PartialEq, Eq)]
enum FragmentResourceLease {
    Registers {
        id: FragmentResourceLeaseId,
        hart: u32,
        role: FragmentRegisterRole,
        owner: String,
        registers: RegSet,
    },
    Bytes {
        id: FragmentResourceLeaseId,
        role: FragmentMemoryRole,
        owner: String,
        object_id: String,
        range: ByteRange,
    },
}

/// Checkpoint for restoring both reservations and releases.
#[derive(Debug, Clone)]
pub struct FragmentResourceCheckpoint {
    allocator_identity: Arc<()>,
    leases: Vec<FragmentResourceLease>,
}

/// Allocation ledger backed by a fragment's explicit role permissions.
/// Register numbers are physical within a hart's GPR file; memory is tracked
/// by backing object and byte interval. Conflicts across different owners or
/// roles fail closed.
#[derive(Debug)]
pub struct FragmentResourceAllocator {
    permissions: ResourceCfg,
    leases: Vec<FragmentResourceLease>,
    identity: Arc<()>,
}

impl Clone for FragmentResourceAllocator {
    fn clone(&self) -> Self {
        Self {
            permissions: self.permissions.clone(),
            leases: self.leases.clone(),
            // Clones are independent allocator branches. A checkpoint from
            // one branch must not be accepted by another.
            identity: Arc::new(()),
        }
    }
}

impl FragmentResourceAllocator {
    /// Create a ledger from a complete resource permission contract.
    pub fn new(
        permissions: &ResourceCfg,
    ) -> Result<Self, FragmentResourceAllocationError> {
        let object_id = permissions.shared_ro_mem.object_id.as_str();
        permissions
            .validate_shape(
                permissions.private_regs.len(),
                object_id,
                u64::MAX,
            )
            .map_err(|error| FragmentResourceAllocationError(error.into()))?;
        Ok(Self {
            permissions: permissions.clone(),
            leases: Vec::new(),
            identity: Arc::new(()),
        })
    }

    pub fn checkpoint(&self) -> FragmentResourceCheckpoint {
        FragmentResourceCheckpoint {
            allocator_identity: self.identity.clone(),
            leases: self.leases.clone(),
        }
    }

    pub fn rollback(
        &mut self,
        checkpoint: FragmentResourceCheckpoint,
    ) -> Result<(), FragmentResourceAllocationError> {
        if !Arc::ptr_eq(&self.identity, &checkpoint.allocator_identity) {
            return Err(FragmentResourceAllocationError(
                "resource checkpoint belongs to a different allocator branch".into(),
            ));
        }
        self.leases = checkpoint.leases;
        // Lease handles can escape a transaction even when its allocation is
        // rolled back. Keep IDs monotonic so a stale handle from rejected
        // work can never alias and release a later reservation.
        Ok(())
    }

    /// Start an RAII transaction. Dropping it restores allocations and frees
    /// made since the checkpoint; calling `commit` keeps those changes.
    pub fn transaction(&mut self) -> FragmentResourceTransaction<'_> {
        let checkpoint = self.checkpoint();
        FragmentResourceTransaction {
            allocator: self,
            checkpoint: Some(checkpoint),
        }
    }

    pub fn active_lease_count(&self) -> usize {
        self.leases.len()
    }

    /// Reserve a set of physical GPR numbers for one hart.
    pub fn reserve_registers(
        &mut self,
        hart: u32,
        role: FragmentRegisterRole,
        owner: impl Into<String>,
        registers: &RegSet,
    ) -> Result<FragmentResourceLeaseId, FragmentResourceAllocationError> {
        self.reserve_registers_with_alias_policy(
            hart,
            role,
            owner,
            registers,
            FragmentResourceAliasPolicy::Forbid,
        )
    }

    pub fn reserve_register_list(
        &mut self,
        hart: u32,
        role: FragmentRegisterRole,
        owner: impl Into<String>,
        registers: &[u8],
    ) -> Result<FragmentResourceLeaseId, FragmentResourceAllocationError> {
        let unique = registers.iter().copied().collect::<BTreeSet<_>>();
        if unique.len() != registers.len() {
            return Err(FragmentResourceAllocationError(
                "register reservation contains an alias".into(),
            ));
        }
        self.reserve_registers(hart, role, owner, &RegSet(unique))
    }

    pub fn reserve_registers_with_alias_policy(
        &mut self,
        hart: u32,
        role: FragmentRegisterRole,
        owner: impl Into<String>,
        registers: &RegSet,
        alias_policy: FragmentResourceAliasPolicy,
    ) -> Result<FragmentResourceLeaseId, FragmentResourceAllocationError> {
        if registers.is_empty() {
            return Err(FragmentResourceAllocationError(
                "cannot reserve an empty register set".into(),
            ));
        }
        let allowed = match role {
            FragmentRegisterRole::Writable => self
                .permissions
                .checked_writable(hart)
                .ok_or_else(|| {
                    FragmentResourceAllocationError(format!(
                        "writable register pool is not configured for hart {hart}"
                    ))
                })?,
            FragmentRegisterRole::ReadOnly => self
                .permissions
                .readonly_regs
                .get(hart as usize)
                .cloned()
                .ok_or_else(|| {
                    FragmentResourceAllocationError(format!(
                        "read-only register pool is not configured for hart {hart}"
                    ))
                })?,
            FragmentRegisterRole::Temporary => self
                .permissions
                .temp_regs
                .get(hart as usize)
                .cloned()
                .ok_or_else(|| {
                    FragmentResourceAllocationError(format!(
                        "temporary register pool is not configured for hart {hart}"
                    ))
                })?,
            FragmentRegisterRole::Address => self
                .permissions
                .address_regs
                .get(hart as usize)
                .cloned()
                .ok_or_else(|| {
                    FragmentResourceAllocationError(format!(
                        "address register pool is not configured for hart {hart}"
                    ))
                })?,
        };
        if !registers.difference(&allowed).is_empty() {
            return Err(FragmentResourceAllocationError(format!(
                "hart {hart} register reservation exceeds its {role:?} permission"
            )));
        }
        let owner = owner.into();
        for lease in &self.leases {
            let FragmentResourceLease::Registers {
                hart: occupied_hart,
                role: occupied_role,
                owner: occupied_owner,
                registers: occupied,
                ..
            } = lease
            else {
                continue;
            };
            let overlap = registers.intersection(occupied);
            if *occupied_hart == hart
                && !overlap.is_empty()
                && !alias_permitted(alias_policy, occupied_owner, occupied_role, &owner, role)
            {
                return Err(FragmentResourceAllocationError(format!(
                    "hart {hart} register x{} aliases an active {occupied_role:?} reservation owned by `{occupied_owner}`",
                    overlap.iter().next().unwrap_or_default()
                )));
            }
        }
        let id = self.next_lease_id()?;
        self.leases.push(FragmentResourceLease::Registers {
            id,
            hart,
            role,
            owner,
            registers: registers.clone(),
        });
        Ok(id)
    }

    /// Reserve physical bytes in the permission set for `role`.
    pub fn reserve_bytes(
        &mut self,
        role: FragmentMemoryRole,
        owner: impl Into<String>,
        object_id: &str,
        range: ByteRange,
    ) -> Result<FragmentResourceLeaseId, FragmentResourceAllocationError> {
        self.reserve_bytes_with_alias_policy(
            role,
            owner,
            object_id,
            range,
            FragmentResourceAliasPolicy::Forbid,
        )
    }

    pub fn reserve_bytes_with_alias_policy(
        &mut self,
        role: FragmentMemoryRole,
        owner: impl Into<String>,
        object_id: &str,
        range: ByteRange,
        alias_policy: FragmentResourceAliasPolicy,
    ) -> Result<FragmentResourceLeaseId, FragmentResourceAllocationError> {
        if range.is_empty() {
            return Err(FragmentResourceAllocationError(
                "cannot reserve an empty or reversed byte range".into(),
            ));
        }
        let permission = self.memory_permission(role).ok_or_else(|| {
            FragmentResourceAllocationError(format!(
                "memory permission {role:?} is not configured"
            ))
        })?;
        if permission.object_id.as_str() != object_id || !permission.ranges.contains_range(range) {
            return Err(FragmentResourceAllocationError(format!(
                "byte range [{}, {}) exceeds its {role:?} permission in object `{}`",
                range.start, range.end, permission.object_id
            )));
        }
        let owner = owner.into();
        for lease in &self.leases {
            let FragmentResourceLease::Bytes {
                role: occupied_role,
                owner: occupied_owner,
                object_id: occupied_object,
                range: occupied,
                ..
            } = lease
            else {
                continue;
            };
            if occupied_object == object_id
                && range.overlaps(occupied)
                && !alias_permitted(alias_policy, occupied_owner, occupied_role, &owner, role)
            {
                return Err(FragmentResourceAllocationError(format!(
                    "byte range [{}, {}) aliases an active {occupied_role:?} range [{}, {}) owned by `{occupied_owner}`",
                    range.start, range.end, occupied.start, occupied.end
                )));
            }
        }
        let id = self.next_lease_id()?;
        self.leases.push(FragmentResourceLease::Bytes {
            id,
            role,
            owner,
            object_id: object_id.into(),
            range,
        });
        Ok(id)
    }

    pub fn release(
        &mut self,
        lease_id: FragmentResourceLeaseId,
    ) -> Result<(), FragmentResourceAllocationError> {
        let Some(index) = self.leases.iter().position(|lease| match lease {
            FragmentResourceLease::Registers { id, .. }
            | FragmentResourceLease::Bytes { id, .. } => *id == lease_id,
        }) else {
            return Err(FragmentResourceAllocationError(format!(
                "resource lease {} is not active",
                lease_id.0
            )));
        };
        self.leases.remove(index);
        Ok(())
    }

    fn memory_permission(&self, role: FragmentMemoryRole) -> Option<&MemorySet> {
        match role {
            FragmentMemoryRole::Private(hart) => self.permissions.private_mem.get(hart as usize),
            FragmentMemoryRole::SharedReadOnly => Some(&self.permissions.shared_ro_mem),
            FragmentMemoryRole::SharedReadWrite => Some(&self.permissions.shared_rw_mem),
        }
    }

    fn next_lease_id(
        &mut self,
    ) -> Result<FragmentResourceLeaseId, FragmentResourceAllocationError> {
        NEXT_FRAGMENT_RESOURCE_LEASE_ID
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |next| {
                next.checked_add(1)
            })
            .map(FragmentResourceLeaseId)
            .map_err(|_| {
                FragmentResourceAllocationError("resource lease identifier overflowed".into())
            })
    }
}

fn alias_permitted<R: PartialEq>(
    policy: FragmentResourceAliasPolicy,
    occupied_owner: &str,
    occupied_role: &R,
    owner: &str,
    role: R,
) -> bool {
    match policy {
        FragmentResourceAliasPolicy::Forbid => false,
        FragmentResourceAliasPolicy::SameOwnerSameRole => {
            occupied_owner == owner && *occupied_role == role
        }
        FragmentResourceAliasPolicy::SameOwner => occupied_owner == owner,
    }
}

pub struct FragmentResourceTransaction<'a> {
    allocator: &'a mut FragmentResourceAllocator,
    checkpoint: Option<FragmentResourceCheckpoint>,
}

impl FragmentResourceTransaction<'_> {
    pub fn allocator_mut(&mut self) -> &mut FragmentResourceAllocator {
        self.allocator
    }

    pub fn commit(mut self) {
        self.checkpoint = None;
    }
}

impl Drop for FragmentResourceTransaction<'_> {
    fn drop(&mut self) {
        if let Some(checkpoint) = self.checkpoint.take() {
            // The transaction created this checkpoint from the same allocator
            // and holds its exclusive borrow, so the identity must match.
            let _ = self.allocator.rollback(checkpoint);
        }
    }
}

impl ResourceCfg {
    pub fn empty(object_id: &str, hart_count: u32) -> Self {
        Self {
            private_regs: vec![RegSet::new(); hart_count as usize],
            common_regs: RegSet::new(),
            readonly_regs: vec![RegSet::new(); hart_count as usize],
            temp_regs: vec![RegSet::new(); hart_count as usize],
            address_regs: vec![RegSet::new(); hart_count as usize],
            private_mem: (0..hart_count).map(|_| MemorySet::new(object_id)).collect(),
            shared_ro_mem: MemorySet::new(object_id),
            shared_rw_mem: MemorySet::new(object_id),
        }
    }

    /// Registers this fragment may write for `hart`: its private set plus the
    /// common set.
    pub fn writable(&self, hart: u32) -> RegSet {
        self.private_regs[hart as usize].union(&self.common_regs)
    }

    /// Return the writable register set for a hart only when every per-hart
    /// resource vector has the same shape. Resource configurations are
    /// serialized inputs in replay and validation paths; callers must not
    /// index a malformed configuration and turn a rejected candidate into a
    /// panic.
    pub fn checked_writable(&self, hart: u32) -> Option<RegSet> {
        let hart = usize::try_from(hart).ok()?;
        let private = self.private_regs.get(hart)?;
        if self.private_regs.len() != self.readonly_regs.len()
            || self.private_regs.len() != self.temp_regs.len()
            || self.private_regs.len() != self.address_regs.len()
            || self.private_regs.len() != self.private_mem.len()
        {
            return None;
        }
        Some(private.union(&self.common_regs))
    }

    /// Check that all per-hart permissions and memory ranges form a complete
    /// resource contract for the requested hart count and backing object.
    /// This is intentionally structural: register-pool policy and role/time
    /// permissions remain the responsibility of their scene contracts.
    pub fn validate_shape(
        &self,
        hart_count: usize,
        object_id: &str,
        byte_limit: u64,
    ) -> Result<(), &'static str> {
        if self.private_regs.len() != hart_count
            || self.readonly_regs.len() != hart_count
            || self.temp_regs.len() != hart_count
            || self.address_regs.len() != hart_count
            || self.private_mem.len() != hart_count
        {
            return Err("per-hart resource vectors do not match the requested hart count");
        }
        for hart in 0..hart_count {
            let addresses = &self.address_regs[hart];
            if addresses.iter().any(|register| !(5..=31).contains(&register))
                || addresses.intersects(&self.private_regs[hart])
                || addresses.intersects(&self.common_regs)
                || addresses.intersects(&self.readonly_regs[hart])
                || addresses.intersects(&self.temp_regs[hart])
            {
                return Err("address-register permissions overlap ordinary/TEMP roles or runtime-reserved registers");
            }
        }
        if self
            .private_mem
            .iter()
            .chain([&self.shared_ro_mem, &self.shared_rw_mem])
            .any(|memory| {
                memory.object_id != object_id
                    || !memory.ranges.is_canonical_within(byte_limit)
            })
        {
            return Err("resource memory ranges are not canonical within their backing object");
        }
        Ok(())
    }
}

/// One-shot control words allocated by the composer for a whole program.
///
/// A control word is written once by exactly one hart and never reused or
/// reset. That is what lets a wait observe it without the wait itself being a
/// comparable value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlAllocator {
    next_index: u32,
    /// Total words reserved so far.
    allocated: u32,
}

impl ControlAllocator {
    pub const CAPACITY: u32 = 8192;

    pub fn new() -> Self {
        Self {
            next_index: 0,
            allocated: 0,
        }
    }

    /// Allocate `count` consecutive words. Returns the first index.
    pub fn allocate(&mut self, count: u32) -> Option<u32> {
        let first = self.next_index;
        let end = first.checked_add(count)?;
        if end > Self::CAPACITY {
            return None;
        }
        self.next_index = end;
        self.allocated = end;
        Some(first)
    }

    pub fn allocated(&self) -> u32 {
        self.allocated
    }
}
