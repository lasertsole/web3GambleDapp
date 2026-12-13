import type { ChangeEvent } from 'react';

interface WalletButtonProps {
  playerId: number;
  onPlayerIdChange: (id: number) => void;
}

/**
 * 钱包占位组件。
 *
 * Phase 4 的 escrow 合约只是 devnet 骨架，尚未接真实资金，也没有完成审计，
 * 因此这里不接入 Phantom/真实签名，只提供本地玩家 ID 用于区分座位。
 * 真实钱包接入属于 Phase 6（法律意见 + 审计 + KMS/多签）之后的阻断项。
 */
export function WalletButton({ playerId, onPlayerIdChange }: WalletButtonProps) {
  return (
    <div className="wallet">
      <span className="wallet-label">本地玩家 ID（非真实钱包）</span>
      <input
        type="number"
        min={1}
        value={playerId}
        onChange={(event: ChangeEvent<HTMLInputElement>) => onPlayerIdChange(Number(event.target.value))}
        aria-label="玩家 ID"
      />
      <span className="wallet-note">devnet 骨架 · 不接收真实资金</span>
    </div>
  );
}
