//! End-to-end smoke tests exercising the public surface of the core
//! crate.

use symbolic_core::{format_expr, Context, Expr, ExprFlags, ONE, ZERO};

#[test]
fn symbol_small_const_are_lightweight() {
    let mut ctx = Context::new();
    let x = ctx.symbol("x");
    let y = ctx.symbol("y");
    let one = Expr::small(1);

    // Those leaves don't allocate pool slots.
    assert_eq!(ctx.pool.live_count(), 0);

    // Building a composite does.
    let _ = ctx.add([x, y, one]);
    assert_eq!(ctx.pool.live_count(), 1);
}

#[test]
fn dedup_across_builds() {
    let mut ctx = Context::new();
    let x = ctx.symbol("x");
    let a = ctx.mul([x, Expr::small(3)]);
    let b = ctx.mul([Expr::small(3), x]); // commutativity canonicalizes
    assert_eq!(a, b);
    assert_eq!(ctx.pool.live_count(), 1);
}

#[test]
fn symbol_assumptions_separate_handles() {
    let mut ctx = Context::new();
    let x_plain = ctx.symbol("x");
    let x_pos = ctx.symbol_with("x", ExprFlags::IS_POSITIVE);
    assert_ne!(x_plain, x_pos);
}

#[test]
fn identity_short_circuits_to_zero_and_one() {
    let mut ctx = Context::new();
    let x = ctx.symbol("x");
    assert_eq!(ctx.add([x, ZERO]), x);
    assert_eq!(ctx.mul([x, ONE]), x);
    assert_eq!(ctx.mul([x, ZERO]), ZERO);
    assert_eq!(ctx.pow(x, ZERO), ONE);
}

#[test]
fn prints_composite_sums_and_products() {
    let mut ctx = Context::new();
    let x = ctx.symbol("x");
    let y = ctx.symbol("y");
    let two_y = ctx.mul([Expr::small(2), y]);
    let e = ctx.add([x, two_y]);
    let s = format_expr(&ctx, e);
    // Ordering is raw-handle-based so we don't assert exact layout,
    // just that every leaf shows up.
    assert!(s.contains("x"));
    assert!(s.contains("y"));
    assert!(s.contains("2"));
}
