use super::*;
use std::thread;

// Inject a validator to observe when and where the registry checks a completed
// result. Production schemas only use formats as annotations.
#[test]
fn completed_results_validate_inline_for_blocking_calls_and_on_poll_for_protocol_calls() {
    let (tx, events) = std::sync::mpsc::channel();
    let handler = tx.clone();
    let mut server = McpServer::new("dispatch", "1");
    server
        .add_tool(
            tool_definition(
                "test",
                None,
                None,
                McpSchema::object(),
                Some(McpSchema::string()),
            )
            .unwrap(),
            move |call| {
                handler.send(("handler", thread::current().id())).unwrap();
                tool_structured_result(
                    call.arguments()
                        .get("value")
                        .cloned()
                        .unwrap_or(json!("ok")),
                )
            },
        )
        .unwrap();
    let validator = jsonschema::options()
        .should_validate_formats(true)
        .with_format("observe", move |value| {
            tx.send(("validate", thread::current().id())).unwrap();
            assert_ne!(value, "panic", "intentional validator panic");
            true
        })
        .build(&json!({"format":"observe"}))
        .unwrap();
    let tool = server.tools.tools.get_mut("test").unwrap();
    Arc::get_mut(tool).unwrap().output_validator = Some(Arc::new(validator));

    let caller = thread::current().id();
    let result = server.call_tool("test", Some(json!({"value":"panic"})));
    assert_eq!(events.try_recv().unwrap(), ("handler", caller));
    assert_eq!(events.try_recv().unwrap(), ("validate", caller));
    let error = &result.structured_content.unwrap()["error"];
    assert_eq!(error["kind"], "handler");
    assert_eq!(error["detail"], "async tool handler runtime panicked");

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (transport, _client) = tokio::io::duplex(4096);
        let service = rmcp::service::serve_directly(server.clone(), transport, None);
        let context =
            RequestContext::new(rmcp::model::RequestId::Number(1), service.peer().clone());
        let response =
            ServerHandler::call_tool(&server, CallToolRequestParams::new("test"), context);
        assert_eq!(events.try_recv().unwrap(), ("handler", caller));
        assert!(events.try_recv().is_err());
        let CallToolResponse::Complete(result) = response.await.unwrap() else {
            panic!("expected a complete tool result");
        };
        assert_eq!(events.try_recv().unwrap(), ("validate", caller));
        assert_eq!(result.structured_content, Some(json!("ok")));
        assert_eq!(result.meta, Some(server.result_meta()));
        service.cancel().await.unwrap();
    });
}
