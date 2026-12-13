use std::env;

/// 链上 authority 的占位表示。
///
/// 真实实现需要 solana-sdk 的 Keypair；当前仓库保持零外部依赖，
/// 因此这里只负责读取配置并给出明确错误，不加载明文私钥到生产进程。
#[derive(Debug, Clone)]
pub struct RoomAuthority {
    pub rpc_url: String,
    pub program_id: String,
    pub key_source: String,
}

pub fn room_authority_from_env() -> Result<RoomAuthority, String> {
    let rpc_url = env::var("GAMBLE_RPC_URL")
        .unwrap_or_else(|_| "https://api.devnet.solana.com".to_string());
    let program_id = env::var("GAMBLE_PROGRAM_ID")
        .map_err(|_| "GAMBLE_PROGRAM_ID is not set".to_string())?;
    let key_source = env::var("GAMBLE_AUTHORITY_KEY_SOURCE")
        .unwrap_or_else(|_| "env:GAMBLE_AUTHORITY_KEY".to_string());
    Ok(RoomAuthority {
        rpc_url,
        program_id,
        key_source,
    })
}
