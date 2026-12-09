/** The three supported databases, as one large line of type. */
export function Engines() {
  return (
    <section aria-label="PostgreSQL, SQLite, Redis" className="overflow-hidden pt-40">
      <p className="text-center font-heading text-[clamp(3.5rem,13vw,12.5rem)] leading-none font-bold tracking-tighter whitespace-nowrap text-transparent [-webkit-text-stroke:1.5px_var(--muted-foreground)]">
        PostgreSQL <span className="text-primary [-webkit-text-stroke:0]">/</span> SQLite{" "}
        <span className="text-primary [-webkit-text-stroke:0]">/</span> Redis
      </p>
    </section>
  );
}
