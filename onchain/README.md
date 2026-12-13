# gamble_escrow（Phase 4 骨架）

> 仅在 localnet / devnet / testnet 使用。不要部署到主网，不要接收真实资金。

本目录是按照 `TODO/phase-4-onchain-solana.md` 生成的 Anchor workspace 骨架：

- `programs/gamble_escrow/src/lib.rs`：PDA 托管 + authority 结算合约草案
- `tests/gamble_escrow.ts`：normal / non-authority / amount-mismatch 测试草案
- `Anchor.toml`：localnet + devnet program id 占位

## 当前状态

- 本机没有 `solana` / `anchor` CLI，因此未执行 `anchor build` / `anchor test` / `anchor deploy`。
- `declare_id!` 仍是占位地址，部署前必须替换为 `anchor keys list` 生成的真实地址。
- 后端 `backend/src/chain/` 只是配置与接口占位，不发起交易，不加载明文私钥。
- 随机性只提供 commit-reveal 的种子组合骨架；`DefaultHasher` 非密码学安全，Phase 6 必须替换为 VRF / SHA-256。

## 部署前阻断项

1. 法律意见：目标司法辖区是否允许链上博彩。
2. 合约审计：settle 权限、金额校验、重复结算、账户所有权。
3. 升级权限和 room authority 私钥进多签 / KMS。
4. 公平性：VRF 或可验证洗牌。
5. devnet 全流程测试通过后，才考虑 testnet 小范围验证。

这些阻断项未完成时，本仓库代码只能作为本地/测试骨架。
