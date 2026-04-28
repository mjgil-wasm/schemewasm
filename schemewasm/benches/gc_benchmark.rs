//! GC Benchmark (Task 247)
//!
//! Measures garbage collection pause behavior and allocation performance.

use criterion::{criterion_group, criterion_main, Criterion};
use schemewasm::heap::Heap;
use schemewasm::value::Value;

fn bench_gc_allocation_only(c: &mut Criterion) {
    c.bench_function("gc_allocate_numbers_100", |b| {
        b.iter(|| {
            let mut heap = Heap::new();
            for i in 0..100 {
                heap.alloc(Value::Number(i as f64));
            }
        })
    });

    c.bench_function("gc_allocate_numbers_1000", |b| {
        b.iter(|| {
            let mut heap = Heap::new();
            for i in 0..1000 {
                heap.alloc(Value::Number(i as f64));
            }
        })
    });
}

fn bench_gc_force_collection(c: &mut Criterion) {
    c.bench_function("gc_force_collection_pairs", |b| {
        b.iter(|| {
            let mut heap = Heap::new();
            for i in 0..100 {
                heap.alloc(Value::Pair(i as usize, (i + 1) as usize));
            }
            heap.force_gc();
            let _ = heap.gc_stats();
        })
    });
}

fn bench_gc_alloc_collect_cycle(c: &mut Criterion) {
    c.bench_function("gc_alloc_collect_cycle_small", |b| {
        b.iter(|| {
            let mut heap = Heap::new();
            for _ in 0..10 {
                for i in 0..100 {
                    heap.alloc(Value::Number(i as f64));
                }
                heap.force_gc();
            }
        })
    });
}

fn bench_gc_stress_mixed_allocations(c: &mut Criterion) {
    c.bench_function("gc_stress_mixed_heap_refs", |b| {
        b.iter(|| {
            let mut heap = Heap::new();
            for i in 0..200 {
                if i % 2 == 0 {
                    heap.alloc(Value::Pair(i as usize, (i + 1) as usize));
                } else {
                    heap.alloc(Value::Number(i as f64));
                }
            }
            heap.force_gc();
        })
    });
}

criterion_group!(
    gcbenches,
    bench_gc_allocation_only,
    bench_gc_force_collection,
    bench_gc_alloc_collect_cycle,
    bench_gc_stress_mixed_allocations,
);
criterion_main!(gcbenches);
