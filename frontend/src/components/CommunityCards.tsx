import { CardView } from './CardView';

interface CommunityCardsProps {
  cards: string[];
}

export function CommunityCards({ cards }: CommunityCardsProps) {
  return (
    <div className="community">
      <div className="community-label">公共牌</div>
      <div className="community-cards">
        {cards.length === 0 ? (
          <span className="muted">等待发牌…</span>
        ) : (
          cards.map((card, index) => <CardView key={`${card}-${index}`} card={card} />)
        )}
      </div>
    </div>
  );
}
