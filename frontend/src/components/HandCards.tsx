import { CardView } from './CardView';

interface HandCardsProps {
  cards: string[];
  started: boolean;
}

export function HandCards({ cards, started }: HandCardsProps) {
  return (
    <div className="hand-panel">
      <div className="hand-label">我的手牌</div>
      <div className="hand-cards">
        {cards.length > 0 ? (
          cards.map((card, index) => <CardView key={`${card}-${index}`} card={card} size="lg" />)
        ) : (
          <span className="muted">{started ? '本局手牌已结算' : '点击「开始牌局」后发牌'}</span>
        )}
      </div>
    </div>
  );
}
