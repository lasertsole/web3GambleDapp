use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

/// commit-reveal 洗牌的种子组合器。
///
/// 注意：DefaultHasher 不是密码学哈希，这里只用于本地/测试流程串联。
/// Phase 6 接入 Switchboard VRF 或真正的 SHA-256 后替换。
pub fn combine_seed(server_seed: u64, player_seeds: &[u64]) -> u64 {
    let mut hasher = DefaultHasher::new();
    server_seed.hash(&mut hasher);
    player_seeds.hash(&mut hasher);
    hasher.finish()
}

pub fn commit_digest(server_seed: u64) -> u64 {
    let mut hasher = DefaultHasher::new();
    server_seed.hash(&mut hasher);
    hasher.finish()
}

pub fn new_server_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64
}
