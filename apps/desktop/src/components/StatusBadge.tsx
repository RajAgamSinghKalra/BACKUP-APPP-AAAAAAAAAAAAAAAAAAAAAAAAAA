import type { PropsWithChildren } from "react";
import type { SetupStageStatus, StatusTone } from "@/types";

type StatusBadgeProps = PropsWithChildren<{
  tone: StatusTone | SetupStageStatus;
}>;

export function StatusBadge({ children, tone }: StatusBadgeProps) {
  return (
    <span className={`status-badge status-badge--${tone}`}>{children}</span>
  );
}
