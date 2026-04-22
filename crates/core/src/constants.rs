//! Compile-time special constants.
//!
//! These `Expr` values carry the `Const` tag; their payload is an index into
//! a small enum describing which well-known constant it is. They never
//! allocate a pool slot, and equality between, e.g., `ZERO` and `ZERO` is a
//! single `u32` comparison.

use crate::expr::{ConstId, Expr};

/// Discriminant for special constants. The integer value is also the
/// payload stored in the `Expr` handle, so the order below is part of the
/// binary ABI of this crate.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(u32)]
pub enum ConstKind {
    Zero = 0,
    One = 1,
    NegOne = 2,
    Half = 3,
    Pi = 4,
    E = 5,
    I = 6,
    Infinity = 7,
    NegInfinity = 8,
    NaN = 9,
    True = 10,
    False = 11,
}

impl ConstKind {
    #[inline]
    pub const fn from_id(id: ConstId) -> Option<Self> {
        match id {
            0 => Some(Self::Zero),
            1 => Some(Self::One),
            2 => Some(Self::NegOne),
            3 => Some(Self::Half),
            4 => Some(Self::Pi),
            5 => Some(Self::E),
            6 => Some(Self::I),
            7 => Some(Self::Infinity),
            8 => Some(Self::NegInfinity),
            9 => Some(Self::NaN),
            10 => Some(Self::True),
            11 => Some(Self::False),
            _ => None,
        }
    }

    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Zero => "0",
            Self::One => "1",
            Self::NegOne => "-1",
            Self::Half => "1/2",
            Self::Pi => "pi",
            Self::E => "E",
            Self::I => "I",
            Self::Infinity => "oo",
            Self::NegInfinity => "-oo",
            Self::NaN => "nan",
            Self::True => "True",
            Self::False => "False",
        }
    }
}

pub const ZERO: Expr = Expr::special(ConstKind::Zero as u32);
pub const ONE: Expr = Expr::special(ConstKind::One as u32);
pub const NEG_ONE: Expr = Expr::special(ConstKind::NegOne as u32);
pub const HALF: Expr = Expr::special(ConstKind::Half as u32);
pub const PI: Expr = Expr::special(ConstKind::Pi as u32);
pub const E: Expr = Expr::special(ConstKind::E as u32);
pub const I: Expr = Expr::special(ConstKind::I as u32);
pub const INFINITY: Expr = Expr::special(ConstKind::Infinity as u32);
pub const NEG_INFINITY: Expr = Expr::special(ConstKind::NegInfinity as u32);
pub const NAN: Expr = Expr::special(ConstKind::NaN as u32);
pub const TRUE: Expr = Expr::special(ConstKind::True as u32);
pub const FALSE: Expr = Expr::special(ConstKind::False as u32);

/// Fast predicates: checking for ZERO/ONE on the hot path is a single
/// `u32` equality. These wrappers exist so callers read clearly.
#[inline]
pub const fn is_zero(e: Expr) -> bool {
    e.raw() == ZERO.raw()
}
#[inline]
pub const fn is_one(e: Expr) -> bool {
    e.raw() == ONE.raw()
}
#[inline]
pub const fn is_neg_one(e: Expr) -> bool {
    e.raw() == NEG_ONE.raw()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Tag;

    #[test]
    fn const_handles_are_distinct() {
        let all = [
            ZERO, ONE, NEG_ONE, HALF, PI, E, I, INFINITY, NEG_INFINITY, NAN, TRUE, FALSE,
        ];
        for (i, a) in all.iter().enumerate() {
            assert_eq!(a.tag(), Tag::Const);
            for (j, b) in all.iter().enumerate() {
                if i != j {
                    assert_ne!(a, b);
                }
            }
        }
    }

    #[test]
    fn zero_fast_path() {
        assert!(is_zero(ZERO));
        assert!(!is_zero(ONE));
        assert!(is_one(ONE));
    }

    #[test]
    fn kind_roundtrip() {
        for kind in [
            ConstKind::Zero,
            ConstKind::One,
            ConstKind::Pi,
            ConstKind::NaN,
            ConstKind::False,
        ] {
            let id = kind as u32;
            assert_eq!(ConstKind::from_id(id), Some(kind));
        }
    }
}
