//! `symbolic-core` — core symbolic expression representation.
//!
//! Layout:
//! - [`expr`]: the 4-byte tagged `Expr` handle.
//! - [`constants`]: compile-time `Const`-tagged special values.
//! - [`symbol`]: side-allocated `SymbolTable`.
//! - [`pool`]: `NodePool` for composite, hash-consed nodes.
//! - [`context`]: session-level owner of a pool + symbol table and the
//!   entry point for building expressions.
//! - [`kind`]: `ExprKind` discriminant for pooled composites.
//! - [`flags`]: `ExprFlags` bitset of cached predicates.
//! - [`display`]: minimal text formatting helper (full printing lives
//!   in the printing crate).

#![deny(unsafe_op_in_unsafe_fn)]
#![warn(clippy::pedantic)]
#![allow(
    clippy::module_name_repetitions,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::cast_lossless,
    clippy::trivially_copy_pass_by_ref,
    clippy::match_wildcard_for_single_variants,
    clippy::manual_let_else,
    clippy::doc_markdown,
    clippy::items_after_statements,
    clippy::needless_pass_by_value,
    clippy::unreadable_literal,
    clippy::inline_always,
    clippy::if_not_else,
    clippy::map_unwrap_or,
    clippy::uninlined_format_args,
    clippy::default_trait_access,
    clippy::explicit_iter_loop,
    clippy::single_char_pattern,
    clippy::redundant_closure_for_method_calls,
    clippy::missing_const_for_fn,
    clippy::doc_lazy_continuation
)]

pub mod constants;
pub mod context;
pub mod display;
pub mod expr;
pub mod flags;
pub mod kind;
pub mod pool;
pub mod symbol;

pub use constants::{
    is_neg_one, is_one, is_zero, ConstKind, E, FALSE, HALF, I, INFINITY, NAN, NEG_INFINITY,
    NEG_ONE, ONE, PI, TRUE, ZERO,
};
pub use context::Context;
pub use display::format_expr;
pub use expr::{Expr, NodeId, SymId, Tag, SMALL_MAX, SMALL_MIN};
pub use flags::ExprFlags;
pub use kind::{Args, ExprKind, FnId};
pub use pool::{ExprInner, NodePool};
pub use symbol::{SymbolInfo, SymbolTable};
