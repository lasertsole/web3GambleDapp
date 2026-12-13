import { useState } from 'react';
import { RoomList } from './components/RoomList';
import { Table } from './components/Table';
import { WalletButton } from './components/WalletButton';
import { useRoom } from './hooks/useRoom';
import { gameStore } from './store/game';

export default function App() {
  const [roomId, setRoomId] = useState<string | null>(null);
  const [playerId, setPlayerId] = useState(1);
  const [playerName, setPlayerName] = useState('Player1');

  useRoom(roomId);

  const enterRoom = (id: string) => {
    gameStore.setRoom(id, '', []);
    setRoomId(id);
  };

  const leaveRoom = () => {
    setRoomId(null);
    gameStore.reset();
  };

  return (
    <main className="app">
      <header className="app-header">
        <div className="brand">Web3 Gamble Dapp <span className="dev-tag">DEVNET · 原型</span></div>
        <WalletButton playerId={playerId} onPlayerIdChange={setPlayerId} />
      </header>
      {roomId ? (
        <Table roomId={roomId} myId={playerId} onLeave={leaveRoom} />
      ) : (
        <RoomList
          playerId={playerId}
          playerName={playerName}
          onPlayerNameChange={setPlayerName}
          onEnter={enterRoom}
        />
      )}
      <footer className="app-footer">
        仅供工程验证 · 无真实资金 · 主网上线前须完成法律意见、合约审计与合规 KYC
      </footer>
    </main>
  );
}
