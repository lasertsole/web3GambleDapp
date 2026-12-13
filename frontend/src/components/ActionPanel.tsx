import { useState, type ChangeEvent } from 'react';
import { playerAction } from '../api/client';

interface ActionPanelProps {
  roomId: string;
  playerId: number;
  enabled: boolean;
  pot: number;
  onDone: () => void;
}

export function ActionPanel({ roomId, playerId, enabled, pot, onDone }: ActionPanelProps) {
  const [amount, setAmount] = useState(20);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  const act = async (action: string, raiseAmount?: number) => {
    if (!enabled || busy) return;
    setBusy(true);
    setError('');
    try {
      const result = await playerAction(roomId, playerId, action, raiseAmount);
      if (result && result.ok === false) {
        setError(result.error?.msg ?? '行动失败');
        return;
      }
      onDone();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const quickRaise = (fraction: number) => {
    const next = Math.max(1, Math.round((pot || 20) * fraction));
    setAmount(next);
  };

  return (
    <div className={`action-panel ${enabled ? 'is-live' : 'is-idle'}`}>
      <div className="action-hint">{enabled ? '轮到你行动' : '等待其他玩家行动…'}</div>
      <div className="action-buttons">
        <button className="btn btn-fold" disabled={!enabled || busy} onClick={() => act('fold')}>
          弃牌 <kbd>Fold</kbd>
        </button>
        <button className="btn btn-call" disabled={!enabled || busy} onClick={() => act('call')}>
          跟注 <kbd>Call</kbd>
        </button>
        <div className="raise-group">
          <input
            type="number"
            min={1}
            value={amount}
            disabled={!enabled || busy}
            onChange={(event: ChangeEvent<HTMLInputElement>) => setAmount(Number(event.target.value))}
            aria-label="加注金额"
          />
          <button className="btn btn-raise" disabled={!enabled || busy} onClick={() => act('raise', amount)}>
            加注 <kbd>Raise</kbd>
          </button>
          <button className="btn btn-ghost" disabled={!enabled || busy} onClick={() => quickRaise(0.5)} type="button">
            ½池
          </button>
          <button className="btn btn-ghost" disabled={!enabled || busy} onClick={() => quickRaise(1)} type="button">
            一池
          </button>
        </div>
      </div>
      {error && <div className="action-error">{error}</div>}
    </div>
  );
}
