// SPDX-License-Identifier: BSD-3-Clause
//! Criterion benchmarks for response/formatting paths (R1) and end-to-end read formatting (R2).

use std::time::{Duration, Instant};

use criterion::{Criterion, criterion_group, criterion_main};
use poc_rust_mcp::{
    db::{HistoryEntry, Store},
    prompts, resources,
};
use tokio::runtime::Runtime;

const WRITE_TIMEOUT: Duration = Duration::from_secs(10);
const POLL_INTERVAL: Duration = Duration::from_millis(10);

async fn wait_for_count(store: &Store, min_count: usize) {
    let deadline = Instant::now() + WRITE_TIMEOUT;
    loop {
        let entries = store.list(100).await.expect("list should succeed");
        if entries.len() >= min_count {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "history never reached {min_count} rows; got {}",
            entries.len()
        );
        tokio::time::sleep(POLL_INTERVAL).await;
    }
}

fn bench_responses(c: &mut Criterion) {
    let rt = Runtime::new().expect("tokio runtime");

    // R1: HistoryEntry::to_line
    let entry_success = HistoryEntry {
        id: 7,
        operation: "add".to_owned(),
        inputs: serde_json::json!({ "a": 1, "b": 2 }),
        result: Some("3".to_owned()),
        error: None,
        created_at: chrono::DateTime::<chrono::Utc>::UNIX_EPOCH,
    };
    let entry_error = HistoryEntry {
        id: 8,
        operation: "div".to_owned(),
        inputs: serde_json::json!({ "dividend": 9.0, "divisor": 0.0 }),
        result: None,
        error: Some("division by zero".to_owned()),
        created_at: chrono::DateTime::<chrono::Utc>::UNIX_EPOCH,
    };

    c.bench_function("responses/history_entry_to_line_success", |b| {
        b.iter(|| {
            let _ = entry_success.to_line();
        });
    });
    c.bench_function("responses/history_entry_to_line_error", |b| {
        b.iter(|| {
            let _ = entry_error.to_line();
        });
    });

    // R1: prompts/resources catalog + helpers
    c.bench_function("responses/prompts_list", |b| {
        b.iter(|| {
            let _ = prompts::list();
        });
    });
    c.bench_function("responses/prompts_get_review_history", |b| {
        b.iter(|| {
            let _ = prompts::get("review_calculation_history", None).expect("get should succeed");
        });
    });
    c.bench_function("responses/prompts_get_check_storage", |b| {
        b.iter(|| {
            let _ = prompts::get("check_storage_health", None).expect("get should succeed");
        });
    });

    c.bench_function("responses/resources_list", |b| {
        b.iter(|| {
            let _ = resources::list();
        });
    });
    c.bench_function("responses/resources_templates", |b| {
        b.iter(|| {
            let _ = resources::templates();
        });
    });
    c.bench_function("responses/resources_invalidated_by_write", |b| {
        b.iter(|| {
            let _ = resources::invalidated_by_write("add");
        });
    });

    // R2: end-to-end read/format with in-memory SQLite (seed inside the Tokio runtime).
    let store = rt.block_on(async {
        let store = Store::connect("sqlite::memory:");
        for i in 0..50 {
            store.record_success(
                "add",
                serde_json::json!({"i": i, "a": i, "b": 1}),
                &(i + 1).to_string(),
            );
        }
        wait_for_count(&store, 50).await;
        store
    });

    c.bench_function("responses/store_list_50", |b| {
        b.to_async(&rt).iter(|| async {
            let _ = store.list(50).await.expect("list should succeed");
        });
    });

    c.bench_function("responses/resources_read_history", |b| {
        b.to_async(&rt).iter(|| async {
            let _ = resources::read(&store, "calc://history")
                .await
                .expect("read should succeed");
        });
    });

    c.bench_function("responses/resources_read_operation_add", |b| {
        b.to_async(&rt).iter(|| async {
            let _ = resources::read(&store, "calc://history/operation/add")
                .await
                .expect("read should succeed");
        });
    });
}

criterion_group!(benches, bench_responses);
criterion_main!(benches);
