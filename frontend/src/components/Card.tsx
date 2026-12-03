// Card.tsx
export interface CardProps {
  /** 卡片标题。 */
  title?: React.ReactNode;
  /** 标题容器附加的类名（标题不是纯文本时用来改布局）。 */
  titleClassName?: string;
  /** 右上角操作区。 */
  actions?: React.ReactNode;
  children?: React.ReactNode;
  className?: string;
}

export function Card({ title, titleClassName, actions, children, className }: CardProps) {
  return (
    <section className={`card ${className ?? ''}`}>
      {title || actions ? (
        <header className="card__head">
          <span className={`card__title ${titleClassName ?? ''}`}>{title}</span>
          {actions ? <div className="card__actions">{actions}</div> : null}
        </header>
      ) : null}
      <div className="card__body">{children}</div>
    </section>
  );
}
