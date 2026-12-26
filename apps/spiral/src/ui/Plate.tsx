import type { ReactNode } from "react";

export function Plate({ travel, children }: { travel: boolean; children: ReactNode }) {
  return (
    <div className="plate plate--code">
      {children}
      <span className="plate__marks" data-travel={travel ? "from" : undefined} aria-hidden="true">
        <span className="mk tl" />
        <span className="mk tr" />
        <span className="mk bl" />
        <span className="mk br" />
      </span>
    </div>
  );
}
