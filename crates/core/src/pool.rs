//! Node pool for composite expressions.
//!
//! The pool owns all pool-tagged expressions. Every composite node is
//! hash-consed: interning the same `(kind, args)` twice returns the same
//! `NodeId`. Slots carry a refcount; when the last external reference is
//! dropped and the slot isn't pinned, it is recycled via a free list and
//! its children are recursively decremented.
//!
//! The pool stores nothing for Small, Sym, or Const handles.

use core::hash::{Hash, Hasher};
use rustc_hash::{FxHashMap, FxHasher};
use smallvec::SmallVec;

use crate::expr::{Expr, NodeId, PAYLOAD_MASK};
use crate::flags::ExprFlags;
use crate::kind::{Args, ExprKind};

#[derive(Clone, Debug)]
pub struct ExprInner {
    pub hash: u64,
    pub flags: ExprFlags,
    pub kind: ExprKind,
    pub args: Args,
}

#[derive(Clone, Debug)]
enum Slot {
    Live {
        inner: ExprInner,
        /// External reference count. Child edges from other live slots
        /// do *not* bump this — instead, freeing a slot cascades a
        /// decrement to its children.
        refs: u32,
        pinned: bool,
    },
    Free {
        /// Next free slot, or `u32::MAX` for end-of-list.
        next: u32,
    },
}

pub struct NodePool {
    slots: Vec<Slot>,
    /// hash -> candidate slot ids (tiny inline vec handles most collisions).
    index: FxHashMap<u64, SmallVec<[NodeId; 2]>>,
    free_head: u32,
    live_count: u32,
}

impl Default for NodePool {
    fn default() -> Self {
        Self::new()
    }
}

impl NodePool {
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            index: FxHashMap::default(),
            free_head: u32::MAX,
            live_count: 0,
        }
    }

    pub fn with_capacity(cap: usize) -> Self {
        Self {
            slots: Vec::with_capacity(cap),
            index: FxHashMap::with_capacity_and_hasher(cap, Default::default()),
            free_head: u32::MAX,
            live_count: 0,
        }
    }

    /// Number of live composite nodes currently held by the pool.
    pub fn live_count(&self) -> u32 {
        self.live_count
    }

    /// Total physical capacity, including free slots.
    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn get(&self, id: NodeId) -> Option<&ExprInner> {
        match self.slots.get(id as usize)? {
            Slot::Live { inner, .. } => Some(inner),
            Slot::Free { .. } => None,
        }
    }

    /// Intern a composite node. Returns a pool-tagged `Expr`.
    ///
    /// The caller is responsible for having already applied flattening
    /// and canonicalization to `args`; this method only deduplicates.
    pub fn intern(&mut self, kind: ExprKind, args: Args) -> Expr {
        let hash = hash_node(&kind, &args);
        if let Some(cands) = self.index.get(&hash) {
            for &id in cands {
                if let Some(Slot::Live { inner, .. }) = self.slots.get(id as usize) {
                    if inner.kind == kind && inner.args[..] == args[..] {
                        return Expr::pool(id);
                    }
                }
            }
        }

        let flags = derive_flags(&kind, &args, self);
        let inner = ExprInner {
            hash,
            flags,
            kind,
            args,
        };

        let id = if self.free_head != u32::MAX {
            let id = self.free_head;
            let next = match self.slots[id as usize] {
                Slot::Free { next } => next,
                _ => unreachable!("free_head pointed at a live slot"),
            };
            self.free_head = next;
            self.slots[id as usize] = Slot::Live {
                inner,
                refs: 0,
                pinned: false,
            };
            id
        } else {
            let id = self.slots.len() as u32;
            assert!(
                id <= PAYLOAD_MASK,
                "NodePool exceeded 30-bit capacity"
            );
            self.slots.push(Slot::Live {
                inner,
                refs: 0,
                pinned: false,
            });
            id
        };
        self.live_count += 1;
        self.index.entry(hash).or_default().push(id);
        Expr::pool(id)
    }

    /// Mark a node so it is never swept even when `refs` hits zero.
    /// Intended for caller-managed shared constants.
    pub fn pin(&mut self, id: NodeId) {
        if let Some(Slot::Live { pinned, .. }) = self.slots.get_mut(id as usize) {
            *pinned = true;
        }
    }

    /// Increment the external refcount. No-op for non-pool handles.
    #[inline]
    pub fn inc_ref(&mut self, e: Expr) {
        if let Some(id) = e.node_id() {
            if let Some(Slot::Live { refs, .. }) = self.slots.get_mut(id as usize) {
                *refs = refs.saturating_add(1);
            }
        }
    }

    /// Decrement the external refcount. Frees the slot (and cascades to
    /// its children) when the count hits zero and the slot is unpinned.
    pub fn dec_ref(&mut self, e: Expr) {
        let Some(id) = e.node_id() else { return };
        // Iterative cascade to avoid deep recursion on long chains.
        let mut stack: SmallVec<[NodeId; 8]> = SmallVec::new();
        stack.push(id);
        while let Some(id) = stack.pop() {
            let Some(slot) = self.slots.get_mut(id as usize) else {
                continue;
            };
            match slot {
                Slot::Free { .. } => continue,
                Slot::Live { refs, pinned, .. } => {
                    if *refs > 0 {
                        *refs -= 1;
                    }
                    if *refs != 0 || *pinned {
                        continue;
                    }
                }
            }
            // refs == 0 and unpinned: sweep this slot.
            let old = core::mem::replace(
                &mut self.slots[id as usize],
                Slot::Free {
                    next: self.free_head,
                },
            );
            self.free_head = id;
            self.live_count -= 1;

            if let Slot::Live { inner, .. } = old {
                // Remove from hash index.
                if let Some(cands) = self.index.get_mut(&inner.hash) {
                    if let Some(pos) = cands.iter().position(|&c| c == id) {
                        cands.swap_remove(pos);
                    }
                    if cands.is_empty() {
                        self.index.remove(&inner.hash);
                    }
                }
                // Cascade to child pool nodes. Small/Sym/Const branches
                // skip themselves via `node_id()`.
                for arg in inner.args {
                    if let Some(child_id) = arg.node_id() {
                        stack.push(child_id);
                    }
                }
            }
        }
    }
}

fn hash_node(kind: &ExprKind, args: &[Expr]) -> u64 {
    let mut h = FxHasher::default();
    core::mem::discriminant(kind).hash(&mut h);
    if let ExprKind::Fn(id) = kind {
        id.hash(&mut h);
    }
    for a in args {
        a.raw().hash(&mut h);
    }
    h.finish()
}

fn derive_flags(kind: &ExprKind, _args: &[Expr], _pool: &NodePool) -> ExprFlags {
    // Phase-1 stub: most derivations need the assumption system to be
    // hooked into the numbers crate first. Keep the predicate honest
    // rather than speculative — we flag only what we can be sure of
    // from the kind alone.
    let mut f = ExprFlags::empty();
    if matches!(kind, ExprKind::Add | ExprKind::Mul | ExprKind::Pow) {
        f |= ExprFlags::IS_COMMUTATIVE;
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{ONE, ZERO};
    use smallvec::smallvec;

    #[test]
    fn intern_dedup() {
        let mut pool = NodePool::new();
        let x = Expr::sym(0);
        let a = pool.intern(ExprKind::Add, smallvec![x, ONE]);
        let b = pool.intern(ExprKind::Add, smallvec![x, ONE]);
        assert_eq!(a, b);
        assert_eq!(pool.live_count(), 1);
    }

    #[test]
    fn distinct_kinds_distinct_ids() {
        let mut pool = NodePool::new();
        let x = Expr::sym(0);
        let add = pool.intern(ExprKind::Add, smallvec![x, ONE]);
        let mul = pool.intern(ExprKind::Mul, smallvec![x, ONE]);
        assert_ne!(add, mul);
    }

    #[test]
    fn refcount_sweeps_and_recycles() {
        let mut pool = NodePool::new();
        let x = Expr::sym(0);
        let a = pool.intern(ExprKind::Add, smallvec![x, ONE]);
        pool.inc_ref(a);
        assert_eq!(pool.live_count(), 1);
        pool.dec_ref(a);
        assert_eq!(pool.live_count(), 0);

        // Re-interning the same node should recycle the freed slot.
        let b = pool.intern(ExprKind::Add, smallvec![x, ONE]);
        assert_eq!(pool.live_count(), 1);
        assert_eq!(pool.slot_count(), 1);
        // Raw id may match since we popped from free list.
        let _ = b;
    }

    #[test]
    fn cascade_frees_children() {
        let mut pool = NodePool::new();
        let x = Expr::sym(0);
        let inner = pool.intern(ExprKind::Add, smallvec![x, ONE]);
        let outer = pool.intern(ExprKind::Mul, smallvec![inner, ZERO]);
        pool.inc_ref(outer);
        assert_eq!(pool.live_count(), 2);
        pool.dec_ref(outer);
        assert_eq!(pool.live_count(), 0);
    }

    #[test]
    fn pinned_survives_dec_ref() {
        let mut pool = NodePool::new();
        let x = Expr::sym(0);
        let a = pool.intern(ExprKind::Add, smallvec![x, ONE]);
        pool.pin(a.node_id().unwrap());
        pool.inc_ref(a);
        pool.dec_ref(a);
        assert_eq!(pool.live_count(), 1);
    }
}
