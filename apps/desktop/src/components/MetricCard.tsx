import type { StatusTone } from "@/types";

type MetricCardProps = {
  label: string;
  value: string;
  detail: string;
  tone: StatusTone | "neutral";
};

export function MetricCard({ label, value, detail, tone }: MetricCardProps) {
  return (
    <article className={`metric-card metric-card__tone--${tone}`}>
      <span className="metric-card__label">{label}</span>
      <strong className="metric-card__value">{value}</strong>
      <p className="metric-card__detail">{detail}</p>
    </article>
  );
}
