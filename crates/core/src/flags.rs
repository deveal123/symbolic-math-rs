//! Cached boolean predicates on an expression.
//!
//! For symbols these are declared by the user (assumptions). For pool
//! nodes they are derived during interning and cached in the slot, so
//! hot-path queries (`is_integer`, `is_number`) are a single bit test.

use bitflags::bitflags;

bitflags! {
    #[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
    pub struct ExprFlags: u16 {
        const IS_NUMBER   = 1 << 0;
        const IS_INTEGER  = 1 << 1;
        const IS_RATIONAL = 1 << 2;
        const IS_REAL     = 1 << 3;
        const IS_COMPLEX  = 1 << 4;
        const IS_POSITIVE = 1 << 5;
        const IS_NEGATIVE = 1 << 6;
        const IS_NONZERO  = 1 << 7;
        const IS_FINITE   = 1 << 8;
        const IS_COMMUTATIVE = 1 << 9;
    }
}
