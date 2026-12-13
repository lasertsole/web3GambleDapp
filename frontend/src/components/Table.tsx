import { useEffect, useState } from 'react';
import { CommunityCards } from './CommunityCards';
import { HandCards } from './HandCards';
import { PlayerSeat } from './PlayerSeat';
import { ActionPanel } from './ActionPanel';
import { getRoom, startGame } from '../api/client';
import { gameStore, useGameStore } from '../store/game';

interface TableProps {
  roomId: string;
  myId: number;
  onLeave: () => void;
}

const CONNECTION_LABELS: Record<string, string> = {
  open: '已连接',
  connecting: '连接中',
  closed: '已断开',
  offline: '离线',
};

function streetLabel(cardCount: number): string {
  if (cardCount === 0) return '等待发牌';
  if (cardCount === 3) return '翻牌圈 Flop';
  if (cardCount === 4) return '转牌圈 Turn';
  return '河牌圈 River';
}

export function Table({ roomId, myId, onLeave }: TableProps) {
  const state = useGameStore();
  const [starting, setStarting] = useState(false);
  const [startError, setStartError] = useState('');
  const myTurn = state.gameStarted && state.actionRequiredId === myId;
  const opponents = state.players.filter((player) => player.id !== myId);
  const activePlayer = state.players.find((player) => player.id === state.actionRequiredId);
  const canStart = !state.gameStarted || state.winnerId !== null;

  const refresh = () => {
    getRoom(roomId, myId)
      .then((snapshot) => gameStore.syncSnapshot(snapshot))
      .catch(() => {
        /* 快照失败不阻塞事件流，WS 仍会持续推送 */
      });
  };

  // 开牌后拉一次自己手牌；每次轮次变化再校正底池与行动方。
  useEffect(() => {
    refresh();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [roomId, myId, state.gameStarted, state.actionRequiredId]);

  const handleStart = async () => {
    setStarting(true);
    setStartError('');
    try {
      const result = await startGame(roomId);
      if (result && result.ok === false) {
        setStartError(result.error?.msg ?? '开局失败');
        return;
      }
      refresh();
    } catch (error) {
      setStartError(String(error));
    } finally {
      setStarting(false);
    }
  };

  return (
    <section className="table-section">
      <div className="table-header">
        <div className="room-meta">
          <strong>房间 {roomId}</strong>
          <span className="game-kind">{state.game === 'compare_high' ? '比大小' : '德州扑克'}</span>
        </div>
        <div className="table-header-right">
          <span className={`conn conn-${state.connection}`}>{CONNECTION_LABELS[state.connection] ?? state.connection}</span>
          {canStart && (
            <button className="btn btn-start" onClick={handleStart} disabled={starting}>
              {state.winnerId !== null ? '再来一局' : '开始牌局'}
            </button>
          )}
          <button className="link-button" onClick={onLeave}>离开</button>
        </div>
      </div>

      {startError && <div className="error-box">{startError}</div>}

      <div className="poker-table">
        <div className="felt">
          <div className="pot-chip">
            底池 <b>{state.pot}</b>
          </div>
          <CommunityCards cards={state.community} />
          <div className="street-hint">{streetLabel(state.community.length)}</div>
        </div>

        {opponents.map((player, index) => (
          <PlayerSeat
            key={player.id}
            player={player}
            slot={index}
            slots={opponents.length}
            isMySeat={false}
            isActive={state.actionRequiredId === player.id}
            isWinner={state.winnerId === player.id}
          />
        ))}
        {state.players
          .filter((player) => player.id === myId)
          .map((player) => (
            <PlayerSeat
              key={player.id}
              player={player}
              slot={0}
              slots={1}
              isMySeat
              isActive={state.actionRequiredId === player.id}
              isWinner={state.winnerId === player.id}
            />
          ))}
      </div>

      <div className={`status-strip ${myTurn ? 'my-turn' : ''}`}>
        {state.winnerId !== null ? (
          <span>
            🏆 {state.players.find((player) => player.id === state.winnerId)?.name ?? `玩家 ${state.winnerId}`} 获胜 ·
            {' '}{state.handDesc} · 底池 {state.pot}
          </span>
        ) : !state.gameStarted ? (
          <span>点击右上角「开始牌局」发牌</span>
        ) : myTurn ? (
          <span>轮到你行动，请在下方选择动作</span>
        ) : activePlayer ? (
          <span>等待 {activePlayer.name} 行动…</span>
        ) : (
          <span>等待下一步…</span>
        )}
      </div>

      <div className="my-area">
        <HandCards cards={state.hand} started={state.gameStarted} />
        <ActionPanel
          roomId={roomId}
          playerId={myId}
          enabled={myTurn}
          pot={state.pot}
          onDone={refresh}
        />
      </div>

      <div className="log">
        {state.log.slice(-8).map((line, index) => (
          <div key={index}>{line}</div>
        ))}
      </div>
    </section>
  );
}
