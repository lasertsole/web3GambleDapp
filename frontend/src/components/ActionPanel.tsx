import { useState, type ChangeEvent } from 'react';
import { playerAction } from '../api/client';

interface ActionPanelProps {
  roomId: string;
  playerId: number;
  enabled: boolean;
  onDone: () => void;
}

export function ActionPanel({ roomId, playerId, enabled, onDone }: ActionPanelProps) {
  const [amount, setAmount] = useState(10);
  const [busy, setBusy] = useState(false);

  const act = async (action: string, raiseAmount?: number) => {
    if (!enabled || busy) return;
    setBusy(true);
    try {
      await playerAction(roomId, playerId, action, raiseAmount);
      onDone();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className={`action-panel ${enabled ? '' : 'disabled'}`}>
      <button disabled={!enabled || busy} onClick={() => act('fold')}>弃牌 Fold</button>
      <button disabled={!enabled || busy} onClick={() => act('call')}>跟注 Call</button>
      <div className="raise-group">
        <input
          type="number"
          min={1}
          value={amount}
          disabled={!enabled || busy}
          onChange={(event: ChangeEvent<HTMLInputElement>) => setAmount(Number(event.target.value))}
          aria-label="加注金额"
        />
        <button disabled={!enabled || busy} onClick={() => act('raise', amount)}>加注 Raise</button>
      </div>
    </div>
  );
}
