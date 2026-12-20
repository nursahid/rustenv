//! Uji integrasi MCP dengan server sungguhan. Dijalankan hanya bila variabel berikut diisi:
//!   MCP_TEST_COMMAND = program server (mis. path ke `mcp-server-filesystem`)
//!   MCP_TEST_DIR     = folder yang diizinkan & berisi file `a.txt`
//! Contoh: MCP_TEST_COMMAND=npx MCP_TEST_ARGS="-y @modelcontextprotocol/server-filesystem" ...

use rust_automator::config::McpServerConfig;
use rust_automator::tools::ToolRegistry;
use rust_automator::tools::mcp_bridge::McpManager;
use serde_json::json;

#[tokio::test]
async fn filesystem_mcp_roundtrip() {
    let (Ok(cmd), Ok(dir)) = (
        std::env::var("MCP_TEST_COMMAND"),
        std::env::var("MCP_TEST_DIR"),
    ) else {
        eprintln!("dilewati: MCP_TEST_COMMAND / MCP_TEST_DIR tidak diatur");
        return;
    };
    let mut args: Vec<String> = std::env::var("MCP_TEST_ARGS")
        .map(|a| a.split_whitespace().map(String::from).collect())
        .unwrap_or_default();
    args.push(dir.clone());

    let mut reg = ToolRegistry::default();
    let server = McpServerConfig {
        name: "fs".into(),
        command: cmd,
        args,
        env: Default::default(),
        enabled: true,
    };
    let mgr = McpManager::connect_all(&[server], &mut reg).await;
    assert_eq!(mgr.connected(), vec!["fs".to_string()]);

    let tools = reg.resolve(&["fs".into()]).unwrap();
    assert!(!tools.is_empty());
    let read = reg
        .get("fs__read_text_file")
        .or_else(|| reg.get("fs__read_file"))
        .expect("tool baca file");
    let out = read
        .call(json!({"path": format!("{dir}/a.txt")}))
        .await
        .unwrap();
    assert!(out.contains("isi rahasia mcp"), "{out}");

    // Error dari server diteruskan sebagai Err
    assert!(read.call(json!({"path": "/etc/passwd"})).await.is_err());
    mgr.shutdown().await;
}
