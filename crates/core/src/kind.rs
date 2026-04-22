//! Discriminant for composite expressions stored in the pool.
//!
//! Leaf values (small ints, symbols, special constants) do not appear
//! here; they are encoded directly in an `Expr` handle. Only composite
//! and "oversized leaf" kinds (BigInt, Rational, Float) allocate a slot.

use crate::expr::Expr;

/// Identifier for a user-defined function head (e.g. `sin`, `f`).
///
/// Function heads are interned in the `FunctionTable` (future module);
/// for now we store the id inline so `ExprKind` stays `Copy`.
pub type FnId = u32;

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum ExprKind {
    /// Commutative sum. Flattened and sorted during interning.
    Add,
    /// Commutative product. Flattened and sorted during interning.
    Mul,
    /// Binary power: `args = [base, exponent]`.
    Pow,
    /// Function application: `args = [arg0, arg1, ...]`.
    Fn(FnId),
    /// Integer that doesn't fit in `Small`. Data is stored off-slot;
    /// phase-1 stub holds nothing — the numbers crate will attach a
    /// bignum payload via a side table keyed by `NodeId`.
    BigInt,
    /// Exact rational. Stored as `args = [numerator, denominator]`
    /// for now; moves to its own payload when the numbers crate lands.
    Rational,
}

impl ExprKind {
    /// Whether the operator is commutative. Used when deciding whether
    /// to canonicalize argument order.
    #[inline]
    pub const fn is_commutative(self) -> bool {
        matches!(self, Self::Add | Self::Mul)
    }

    /// Whether the operator is associative (for flattening).
    #[inline]
    pub const fn is_flatten_target(self) -> bool {
        matches!(self, Self::Add | Self::Mul)
    }
}

/// Owned argument list. SmallVec keeps up to 4 `Expr` (16B) inline,
/// covering the vast majority of Add/Mul/Pow/Fn nodes.
pub type Args = smallvec::SmallVec<[Expr; 4]>;
