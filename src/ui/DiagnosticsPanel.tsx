export function DiagnosticsPanel({
  messages,
  onExport,
}: {
  messages: string[];
  onExport: () => void;
}) {
  return (
    <section className="diagnostics-panel" aria-label="Diagnostics">
      <div className="diagnostics-heading">
        <strong>Diagnostics</strong>
        <button type="button" onClick={onExport}>Export</button>
      </div>
      <ul>
        {messages.map((message) => (
          <li key={message}>{message}</li>
        ))}
      </ul>
    </section>
  );
}
