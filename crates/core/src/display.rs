//! Minimal `Display`-style printing routed through the session context.
//!
//! `Expr` is a `Copy` handle with no backing pointer to its pool, so it
//! cannot implement `fmt::Display` on its own. We provide a tiny helper
//! that takes `&Context` and produces a string. Full pretty-printing,
//! precedence-aware parenthesization, and LaTeX output land in the
//! printing crate in phase 2.

use core::fmt::Write;

use crate::constants::ConstKind;
use crate::context::Context;
use crate::expr::{Expr, Tag};
use crate::kind::ExprKind;

pub fn format_expr(ctx: &Context, e: Expr) -> String {
    let mut out = String::new();
    write_expr(&mut out, ctx, e).expect("writing to String is infallible");
    out
}

fn write_expr(out: &mut String, ctx: &Context, e: Expr) -> core::fmt::Result {
    match e.tag() {
        Tag::Small => write!(out, "{}", e.as_small().unwrap()),
        Tag::Sym => match ctx.symbols.name(e.payload()) {
            Some(name) => out.write_str(name),
            None => write!(out, "Sym#{}", e.payload()),
        },
        Tag::Const => {
            let name = ConstKind::from_id(e.payload())
                .map(ConstKind::as_str)
                .unwrap_or("?");
            out.write_str(name)
        }
        Tag::Pool => {
            let Some(inner) = ctx.pool.get(e.node_id().unwrap()) else {
                return write!(out, "<dangling#{}>", e.payload());
            };
            match inner.kind {
                ExprKind::Add => write_infix(out, ctx, &inner.args, " + "),
                ExprKind::Mul => write_infix(out, ctx, &inner.args, " * "),
                ExprKind::Pow => {
                    out.write_str("(")?;
                    write_expr(out, ctx, inner.args[0])?;
                    out.write_str(")^(")?;
                    write_expr(out, ctx, inner.args[1])?;
                    out.write_str(")")
                }
                ExprKind::Fn(id) => {
                    write!(out, "Fn#{}(", id)?;
                    write_infix(out, ctx, &inner.args, ", ")?;
                    out.write_str(")")
                }
                ExprKind::BigInt => {
                    out.write_str("BigInt(")?;
                    write_infix(out, ctx, &inner.args, ", ")?;
                    out.write_str(")")
                }
                ExprKind::Rational => {
                    write_expr(out, ctx, inner.args[0])?;
                    out.write_str("/")?;
                    write_expr(out, ctx, inner.args[1])
                }
            }
        }
    }
}

fn write_infix(out: &mut String, ctx: &Context, args: &[Expr], sep: &str) -> core::fmt::Result {
    for (i, a) in args.iter().enumerate() {
        if i > 0 {
            out.write_str(sep)?;
        }
        write_expr(out, ctx, *a)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_small_and_symbol() {
        let mut ctx = Context::new();
        let x = ctx.symbol("x");
        let a = ctx.add([x, Expr::small(1)]);
        let s = format_expr(&ctx, a);
        assert!(s.contains("x") && s.contains("1") && s.contains(" + "));
    }

    #[test]
    fn prints_constants() {
        let ctx = Context::new();
        assert_eq!(format_expr(&ctx, crate::constants::PI), "pi");
        assert_eq!(format_expr(&ctx, crate::constants::ZERO), "0");
    }
}
