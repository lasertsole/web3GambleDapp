use crate::chain::wallet::RoomAuthority;

/// 链上托管客户端占位。
///
/// 一旦安装 solana-sdk / anchor-client，可在此处实现：
/// - create_room(room_id, buy_in)
/// - join_and_stake(room_id, player)
/// - settle(room_id, winners, amounts)
///
/// 当前实现只校验配置存在，不会发起交易，也不会处理真实资金。
#[derive(Debug, Clone)]
pub struct EscrowClient {
    authority: RoomAuthority,
}

impl EscrowClient {
    pub fn new(authority: RoomAuthority) -> Self {
        Self { authority }
    }

    pub fn create_room(&self, room_id: [u8; 32], buy_in: u64) -> Result<(), String> {
        self.ensure_devnet_only()?;
        Err(format!(
            "create_room is a skeleton: room_id={:?}, buy_in={}, program={}",
            room_id, buy_in, self.authority.program_id
        ))
    }

    pub fn settle(&self, winners: &[String], amounts: &[u64]) -> Result<(), String> {
        self.ensure_devnet_only()?;
        if winners.len() != amounts.len() {
            return Err("winners/amounts length mismatch".to_string());
        }
        Err("settle is a skeleton: wire to Anchor program before devnet test".to_string())
    }

    fn ensure_devnet_only(&self) -> Result<(), String> {
        if !self.authority.rpc_url.contains("devnet") {
            return Err("phase 4 only supports devnet/testnet configuration".to_string());
        }
        Ok(())
    }
}
