import { CommunityCards } from './CommunityCards';
import { PlayerSeat } from './PlayerSeat';
import { ActionPanel } from './ActionPanel';
import { useGameStore } from '../store/game';

interface TableProps {
  roomId: string;
  myId: number;
  onLeave: () => void;
}

export function Table({ roomId, myId, onLeave }: TableProps) {
  const state = useGameStore();
  const myTurn = state.actionRequiredId === myId;

  return (
    <section className="table-section">
      <div className="table-header">
        <div>
          <strong>房间 {roomId}</strong>
          <span className="muted"> · {state.game}</span>
        </div>
        <div className="table-header-right">
          <span className={`conn conn-${state.connection}`}>{state.connection}</span>
          <button className="link-button" onClick={onLeave}>离开</button>
        </div>
      </div>

      <div className="table-area">
        <div className="table-felt">
          <CommunityCards cards={state.community} />
        </div>
        {state.players.map((player, index) => (
          <PlayerSeat
            key={player.id}
            player={player}
            index={index}
            total={state.players.length}
            isMySeat={player.id === myId}
            isActive={state.actionRequiredId === player.id}
            isWinner={state.winnerId === player.id}
          />
        ))}
      </div>

      {state.winnerId !== null && (
        <div className="result-banner">
          赢家 #{state.winnerId} · {state.handDesc} · 奖池 {state.pot}
        </div>
      )}

      <ActionPanel roomId={roomId} playerId={myId} enabled={myTurn} onDone={() => {}} />

      <div className="log">
        {state.log.slice(-8).map((line, index) => <div key={index}>{line}</div>)}
      </div>
    </section>
  );
}
