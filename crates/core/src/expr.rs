//! Tagged `Expr` handle.
//!
//! A single `u32` encodes four disjoint value kinds via the two high bits:
//!
//! ```text
//! bit  31 30 | 29 ................................. 0
//!     [tag]  |              payload (30 bits)
//!
//! 00 Pool   -> NodeId (index into NodePool.slots)
//! 01 Small  -> i30 integer, sign-extended
//! 10 Sym    -> SymId (index into SymbolTable)
//! 11 Const  -> ConstId (compile-time special constants)
//! ```
//!
//! Small ints, symbols, and constants never allocate. Only composite nodes
//! (Add/Mul/Pow/Fn/BigInt/Rational/Float) live in the pool.

use core::fmt;

pub(crate) const TAG_SHIFT: u32 = 30;
pub(crate) const TAG_MASK: u32 = 0b11 << TAG_SHIFT;
pub(crate) const PAYLOAD_MASK: u32 = (1 << TAG_SHIFT) - 1;

pub(crate) const TAG_POOL: u32 = 0b00 << TAG_SHIFT;
pub(crate) const TAG_SMALL: u32 = 0b01 << TAG_SHIFT;
pub(crate) const TAG_SYM: u32 = 0b10 << TAG_SHIFT;
pub(crate) const TAG_CONST: u32 = 0b11 << TAG_SHIFT;

pub const SMALL_MIN: i32 = -(1 << 29);
pub const SMALL_MAX: i32 = (1 << 29) - 1;

/// Identifier for a composite node stored in a `NodePool`.
pub type NodeId = u32;
/// Identifier for an interned symbol.
pub type SymId = u32;
/// Identifier for a compile-time special constant.
pub type ConstId = u32;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(u8)]
pub enum Tag {
    Pool = 0,
    Small = 1,
    Sym = 2,
    Const = 3,
}

/// A lightweight handle to a symbolic expression.
///
/// `Expr` is `Copy`: incrementing a pool slot's refcount is an explicit
/// operation on the owning `NodePool`. Use `ExprRoot` (see `root.rs`)
/// for RAII-style management from user code.
#[derive(Copy, Clone, Eq, PartialEq, Hash)]
pub struct Expr(pub(crate) u32);

impl Expr {
    #[inline]
    pub const fn raw(self) -> u32 {
        self.0
    }

    #[inline]
    pub const fn from_raw(raw: u32) -> Self {
        Expr(raw)
    }

    #[inline]
    pub const fn tag(self) -> Tag {
        match self.0 & TAG_MASK {
            TAG_POOL => Tag::Pool,
            TAG_SMALL => Tag::Small,
            TAG_SYM => Tag::Sym,
            _ => Tag::Const,
        }
    }

    #[inline]
    pub const fn is_pool(self) -> bool {
        (self.0 & TAG_MASK) == TAG_POOL
    }

    #[inline]
    pub const fn is_small(self) -> bool {
        (self.0 & TAG_MASK) == TAG_SMALL
    }

    #[inline]
    pub const fn is_sym(self) -> bool {
        (self.0 & TAG_MASK) == TAG_SYM
    }

    #[inline]
    pub const fn is_const(self) -> bool {
        (self.0 & TAG_MASK) == TAG_CONST
    }

    /// Build a pool-tagged handle. Panics in debug if `id` exceeds 30 bits.
    #[inline]
    pub const fn pool(id: NodeId) -> Self {
        debug_assert!(id <= PAYLOAD_MASK);
        Expr(TAG_POOL | (id & PAYLOAD_MASK))
    }

    /// Build a symbol-tagged handle.
    #[inline]
    pub const fn sym(id: SymId) -> Self {
        debug_assert!(id <= PAYLOAD_MASK);
        Expr(TAG_SYM | (id & PAYLOAD_MASK))
    }

    /// Build a const-tagged handle. Used by `crate::constants`.
    #[inline]
    pub const fn special(id: ConstId) -> Self {
        debug_assert!(id <= PAYLOAD_MASK);
        Expr(TAG_CONST | (id & PAYLOAD_MASK))
    }

    /// Try to encode an integer inline. Returns `None` on overflow.
    #[inline]
    pub const fn try_small(n: i32) -> Option<Self> {
        if n < SMALL_MIN || n > SMALL_MAX {
            None
        } else {
            Some(Expr(TAG_SMALL | ((n as u32) & PAYLOAD_MASK)))
        }
    }

    /// Encode an integer inline. Panics on overflow; use `try_small` when
    /// the input range is unknown.
    #[inline]
    pub const fn small(n: i32) -> Self {
        match Self::try_small(n) {
            Some(e) => e,
            None => panic!("Expr::small overflow; use try_small"),
        }
    }

    /// Decode a Small handle back to `i32`. Returns `None` for other tags.
    #[inline]
    pub const fn as_small(self) -> Option<i32> {
        if !self.is_small() {
            return None;
        }
        let p = self.0 & PAYLOAD_MASK;
        // Sign-extend from bit 29.
        let sign = 1u32 << 29;
        let extended = if p & sign != 0 { p | !PAYLOAD_MASK } else { p };
        Some(extended as i32)
    }

    #[inline]
    pub const fn payload(self) -> u32 {
        self.0 & PAYLOAD_MASK
    }

    /// Index into `NodePool.slots`. Only valid for pool-tagged handles.
    #[inline]
    pub const fn node_id(self) -> Option<NodeId> {
        if self.is_pool() {
            Some(self.0 & PAYLOAD_MASK)
        } else {
            None
        }
    }
}

impl fmt::Debug for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.tag() {
            Tag::Pool => write!(f, "Pool#{}", self.payload()),
            Tag::Small => write!(f, "Small({})", self.as_small().unwrap()),
            Tag::Sym => write!(f, "Sym#{}", self.payload()),
            Tag::Const => write!(f, "Const#{}", self.payload()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_roundtrip() {
        for &n in &[0i32, 1, -1, 42, -42, SMALL_MIN, SMALL_MAX] {
            let e = Expr::small(n);
            assert_eq!(e.tag(), Tag::Small);
            assert_eq!(e.as_small(), Some(n));
        }
    }

    #[test]
    fn small_overflow() {
        assert!(Expr::try_small(SMALL_MAX).is_some());
        assert!(Expr::try_small(SMALL_MIN).is_some());
        assert!(Expr::try_small(SMALL_MAX.wrapping_add(1)).is_none());
        assert!(Expr::try_small(SMALL_MIN.wrapping_sub(1)).is_none());
    }

    #[test]
    fn tag_dispatch() {
        assert_eq!(Expr::pool(0).tag(), Tag::Pool);
        assert_eq!(Expr::small(0).tag(), Tag::Small);
        assert_eq!(Expr::sym(0).tag(), Tag::Sym);
        assert_eq!(Expr::special(0).tag(), Tag::Const);
    }

    #[test]
    fn handle_fits_u32() {
        assert_eq!(core::mem::size_of::<Expr>(), 4);
        assert_eq!(core::mem::size_of::<Option<Expr>>(), 8); // no niche yet
    }
}
