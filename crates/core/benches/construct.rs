//! Micro-benchmarks for expression construction.
//!
//! These are the canaries for the tagged-Expr + hash-cons design: if
//! building and deduplicating a modest expression tree regresses here,
//! every higher-level algorithm regresses in proportion.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use symbolic_core::{Context, Expr};

/// (x + 1) * (x - 1) * (x + 2) * (x - 2) ... — products of linear binomials.
fn build_product_of_linears(ctx: &mut Context, x: Expr, n: i32) -> Expr {
    let mut factors: Vec<Expr> = Vec::with_capacity((n * 2) as usize);
    for k in 1..=n {
        factors.push(ctx.add([x, Expr::small(k)]));
        factors.push(ctx.add([x, Expr::small(-k)]));
    }
    ctx.mul(factors)
}

fn bench_small_construction(c: &mut Criterion) {
    c.bench_function("construct: (x+k)(x-k) product, n=16", |b| {
        b.iter_batched(
            Context::new,
            |mut ctx| {
                let x = ctx.symbol("x");
                let e = build_product_of_linears(&mut ctx, x, 16);
                black_box(e);
            },
            criterion::BatchSize::SmallInput,
        );
    });
}

fn bench_dedup(c: &mut Criterion) {
    // Building the same expression many times should hit the hash-cons
    // index after the first allocation.
    c.bench_function("construct: dedup x+1 x1000", |b| {
        b.iter_batched(
            Context::new,
            |mut ctx| {
                let x = ctx.symbol("x");
                let one = Expr::small(1);
                for _ in 0..1000 {
                    black_box(ctx.add([x, one]));
                }
            },
            criterion::BatchSize::SmallInput,
        );
    });
}

criterion_group!(benches, bench_small_construction, bench_dedup);
criterion_main!(benches);
