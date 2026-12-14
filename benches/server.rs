// SPDX-License-Identifier: BSD-3-Clause
//! Criterion benchmarks for in-process server/handler paths.

use std::borrow::Cow;

use criterion::{Criterion, criterion_group, criterion_main};
use poc_rust_mcp::{db::Store, server::Calculator};
use rmcp::{
    RoleServer, ServerHandler,
    model::{CallToolRequestParams, PaginatedRequestParams},
    service::RequestContext,
};
use serde_json::json;
use tokio::runtime::Runtime;

/// A peer for building request contexts without a real client.
///
/// Mirrors `tests/support`: the context is borrowed off a throwaway in-process service. The service
/// handle is leaked so the peer stays valid for the process. Created once per benchmark, not per
/// iteration, so the benchmark measures the handler path rather than service setup.
fn test_peer(rt: &Runtime) -> rmcp::service::Peer<RoleServer> {
    struct Noop;
    impl ServerHandler for Noop {}

    rt.block_on(async {
        let (reader, writer) = tokio::io::duplex(256);
        let running = rmcp::service::serve_directly::<RoleServer, Noop, _, _, _>(
            Noop,
            (reader, writer),
            None,
        );
        let peer = running.peer().clone();
        std::mem::forget(running);
        peer
    })
}

fn request_context(peer: &rmcp::service::Peer<RoleServer>) -> RequestContext<RoleServer> {
    RequestContext::new(rmcp::model::RequestId::Number(0), peer.clone())
}

fn call_param(name: &str, arguments: serde_json::Value) -> CallToolRequestParams {
    CallToolRequestParams::new(Cow::Owned(name.to_owned())).with_arguments(
        arguments
            .as_object()
            .expect("tool arguments must be a JSON object")
            .clone(),
    )
}

fn bench_server(c: &mut Criterion) {
    let rt = Runtime::new().expect("tokio runtime");

    // Build once: tool router is constructed in Calculator::new, so this measures call/list paths.
    let calculator = Calculator::new(Store::disabled());
    let peer = test_peer(&rt);

    c.bench_function("server/call_tool/add", |b| {
        b.to_async(&rt).iter(|| async {
            let _ = calculator
                .call_tool(
                    call_param("add", json!({"a": 2, "b": 40})),
                    request_context(&peer),
                )
                .await
                .expect("add should succeed");
        });
    });

    c.bench_function("server/call_tool/sub", |b| {
        b.to_async(&rt).iter(|| async {
            let _ = calculator
                .call_tool(
                    call_param("sub", json!({"a": 7, "b": 2})),
                    request_context(&peer),
                )
                .await
                .expect("sub should succeed");
        });
    });

    c.bench_function("server/call_tool/mul", |b| {
        b.to_async(&rt).iter(|| async {
            let _ = calculator
                .call_tool(
                    call_param("mul", json!({"a": 6, "b": 7})),
                    request_context(&peer),
                )
                .await
                .expect("mul should succeed");
        });
    });

    c.bench_function("server/call_tool/div_ok", |b| {
        b.to_async(&rt).iter(|| async {
            let _ = calculator
                .call_tool(
                    call_param("div", json!({"dividend": 9.0, "divisor": 2.0})),
                    request_context(&peer),
                )
                .await
                .expect("div should succeed");
        });
    });

    c.bench_function("server/call_tool/div_error", |b| {
        b.to_async(&rt).iter(|| async {
            // This returns Ok(CallToolResponse...) with isError true in normal flow; we still await dispatch.
            let _ = calculator
                .call_tool(
                    call_param("div", json!({"dividend": 9.0, "divisor": 0.0})),
                    request_context(&peer),
                )
                .await
                .expect("div by zero is a tool error result, not a dispatch error");
        });
    });

    c.bench_function("server/list_tools", |b| {
        b.to_async(&rt).iter(|| async {
            let _ = calculator
                .list_tools(None::<PaginatedRequestParams>, request_context(&peer))
                .await
                .expect("list_tools should succeed");
        });
    });

    c.bench_function("server/get_info", |b| {
        b.iter(|| {
            let _ = calculator.get_info();
        });
    });

    c.bench_function("server/list_prompts", |b| {
        b.to_async(&rt).iter(|| async {
            let _ = calculator
                .list_prompts(None::<PaginatedRequestParams>, request_context(&peer))
                .await
                .expect("list_prompts should succeed");
        });
    });

    c.bench_function("server/list_resources", |b| {
        b.to_async(&rt).iter(|| async {
            let _ = calculator
                .list_resources(None::<PaginatedRequestParams>, request_context(&peer))
                .await
                .expect("list_resources should succeed");
        });
    });

    c.bench_function("server/list_resource_templates", |b| {
        b.to_async(&rt).iter(|| async {
            let _ = calculator
                .list_resource_templates(None::<PaginatedRequestParams>, request_context(&peer))
                .await
                .expect("list_resource_templates should succeed");
        });
    });
}

criterion_group!(benches, bench_server);
criterion_main!(benches);
