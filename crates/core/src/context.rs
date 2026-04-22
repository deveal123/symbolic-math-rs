//! Session context: the owner of a `NodePool` and a `SymbolTable`.
//!
//! User-facing APIs route through a `Context`. The intent is that a
//! single computation (parse -> simplify -> output) holds one context;
//! dropping it releases every composite it produced in constant time.
//!
//! Concurrency is intentionally minimal for Phase 1: methods take
//! `&mut self`. Sharded/parallel variants arrive in a later phase once
//! the single-threaded hot path has been profiled.

use smallvec::SmallVec;

use crate::constants::{ONE, ZERO};
use crate::expr::{Expr, Tag};
use crate::flags::ExprFlags;
use crate::kind::{Args, ExprKind};
use crate::pool::NodePool;
use crate::symbol::SymbolTable;

pub struct Context {
    pub pool: NodePool,
    pub symbols: SymbolTable,
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

impl Context {
    pub fn new() -> Self {
        Self {
            pool: NodePool::new(),
            symbols: SymbolTable::new(),
        }
    }

    /// Declare (or reuse) a symbol with no assumptions.
    pub fn symbol(&mut self, name: &str) -> Expr {
        self.symbols.intern(name, ExprFlags::empty())
    }

    /// Declare a symbol with assumptions.
    pub fn symbol_with(&mut self, name: &str, flags: ExprFlags) -> Expr {
        self.symbols.intern(name, flags)
    }

    /// Small-first integer constructor. Falls back to a pooled `BigInt`
    /// node for values outside i30 (stubbed for now — will attach a
    /// bignum payload in the numbers crate).
    pub fn integer(&mut self, n: i64) -> Expr {
        if let Ok(n32) = i32::try_from(n) {
            if let Some(e) = Expr::try_small(n32) {
                return e;
            }
        }
        // Phase-1 stub: encode out-of-range integers as a BigInt node
        // whose sole argument is a small carrying the low bits. Replaced
        // by a real bignum payload later.
        let lo = (n as i32) & ((1 << 29) - 1);
        let sign_small = if n < 0 { Expr::small(-1) } else { Expr::small(1) };
        let lo_small = Expr::small(lo.max(0));
        self.pool
            .intern(ExprKind::BigInt, SmallVec::from_slice(&[sign_small, lo_small]))
    }

    /// Build an `Add` node after flattening nested Adds, dropping zeros,
    /// collapsing to a shorter form where possible, and canonicalizing
    /// the surviving argument order.
    pub fn add(&mut self, args: impl IntoIterator<Item = Expr>) -> Expr {
        let mut out: Args = SmallVec::new();
        for a in args {
            push_flat(&mut out, a, ExprKind::Add, &self.pool);
        }
        out.retain(|&mut e| e.raw() != ZERO.raw());
        if let Some(reduced) = short_circuit_add_mul(&out, ZERO) {
            return reduced;
        }
        canonicalize(&mut out);
        self.pool.intern(ExprKind::Add, out)
    }

    /// Build a `Mul` node (analogous to `add`).
    pub fn mul(&mut self, args: impl IntoIterator<Item = Expr>) -> Expr {
        let mut out: Args = SmallVec::new();
        for a in args {
            push_flat(&mut out, a, ExprKind::Mul, &self.pool);
        }
        for arg in out.iter() {
            if arg.raw() == ZERO.raw() {
                return ZERO;
            }
        }
        out.retain(|&mut e| e.raw() != ONE.raw());
        if let Some(reduced) = short_circuit_add_mul(&out, ONE) {
            return reduced;
        }
        canonicalize(&mut out);
        self.pool.intern(ExprKind::Mul, out)
    }

    /// Build a `Pow` node with basic identities: `x^0 = 1`, `x^1 = x`,
    /// `0^n = 0` (for n distinguishable from zero via equality).
    pub fn pow(&mut self, base: Expr, exp: Expr) -> Expr {
        if exp.raw() == ZERO.raw() {
            return ONE;
        }
        if exp.raw() == ONE.raw() {
            return base;
        }
        if base.raw() == ZERO.raw() {
            return ZERO;
        }
        if base.raw() == ONE.raw() {
            return ONE;
        }
        self.pool.intern(ExprKind::Pow, SmallVec::from_slice(&[base, exp]))
    }
}

/// Flatten `a` into `out` if it is a pool node of the same associative kind.
fn push_flat(out: &mut Args, a: Expr, kind: ExprKind, pool: &NodePool) {
    if a.tag() == Tag::Pool {
        if let Some(inner) = pool.get(a.node_id().unwrap()) {
            if inner.kind == kind {
                out.extend(inner.args.iter().copied());
                return;
            }
        }
    }
    out.push(a);
}

fn short_circuit_add_mul(args: &[Expr], identity: Expr) -> Option<Expr> {
    match args.len() {
        0 => Some(identity),
        1 => Some(args[0]),
        _ => None,
    }
}

/// Canonicalize a commutative argument list.
///
/// The comparator is chosen to be cheap and stable: ordering by the raw
/// 32-bit handle groups together operands that will hash-cons together
/// at higher levels. It is *not* the mathematically nicest order; a
/// later pass can re-sort by semantic rank (numbers first, then symbols,
/// etc.) once printing needs it.
fn canonicalize(args: &mut Args) {
    args.sort_unstable_by_key(|e| e.raw());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::ONE;

    #[test]
    fn add_identity_drops_zero() {
        let mut ctx = Context::new();
        let x = ctx.symbol("x");
        let a = ctx.add([x, ZERO]);
        assert_eq!(a, x);
    }

    #[test]
    fn add_flattens_nested() {
        let mut ctx = Context::new();
        let x = ctx.symbol("x");
        let y = ctx.symbol("y");
        let z = ctx.symbol("z");
        let inner = ctx.add([x, y]);
        let outer = ctx.add([inner, z]);
        let flat = ctx.add([x, y, z]);
        assert_eq!(outer, flat);
    }

    #[test]
    fn mul_absorbs_zero() {
        let mut ctx = Context::new();
        let x = ctx.symbol("x");
        let a = ctx.mul([x, ZERO]);
        assert_eq!(a, ZERO);
    }

    #[test]
    fn mul_identity_drops_one() {
        let mut ctx = Context::new();
        let x = ctx.symbol("x");
        let a = ctx.mul([x, ONE]);
        assert_eq!(a, x);
    }

    #[test]
    fn pow_identities() {
        let mut ctx = Context::new();
        let x = ctx.symbol("x");
        assert_eq!(ctx.pow(x, ZERO), ONE);
        assert_eq!(ctx.pow(x, ONE), x);
        assert_eq!(ctx.pow(ZERO, x), ZERO);
        assert_eq!(ctx.pow(ONE, x), ONE);
    }

    #[test]
    fn commutativity_canonicalizes() {
        let mut ctx = Context::new();
        let x = ctx.symbol("x");
        let y = ctx.symbol("y");
        let a = ctx.add([x, y]);
        let b = ctx.add([y, x]);
        assert_eq!(a, b);
    }

    #[test]
    fn small_integer_inline() {
        let mut ctx = Context::new();
        let a = ctx.integer(42);
        assert_eq!(a.as_small(), Some(42));
        // Adding two smalls returns a pool Add until numeric fold is added.
        let b = ctx.integer(7);
        let sum = ctx.add([a, b]);
        assert_ne!(sum, ZERO);
    }
}
