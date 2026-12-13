import { CardView } from './CardView';

interface CommunityCardsProps {
  cards: string[];
}

const BOARD_SLOTS = 5;

export function CommunityCards({ cards }: CommunityCardsProps) {
  return (
    <div className="community">
      <div className="community-label">
        公共牌 <span className="community-count">{cards.length}/{BOARD_SLOTS}</span>
      </div>
      <div className="community-cards">
        {Array.from({ length: BOARD_SLOTS }).map((_, index) => (
          <CardView key={index} card={cards[index]} />
        ))}
      </div>
    </div>
  );
}
