import type { CheckResult, ValidationIssue } from '../../domain';

const StatusIcon = ({ passed }: { passed: boolean }) => (
  <span className={`status-icon status-icon--${passed ? 'good' : 'critical'}`} aria-hidden>
    {passed ? '✓' : '!'}
  </span>
);

interface ChecksPanelProps {
  checks: CheckResult[] | undefined;
  issues: ValidationIssue[];
}

/** Shows validation errors of the draft and the consistency checks of the results. */
export const ChecksPanel = ({ checks, issues }: ChecksPanelProps) => (
  <section className="card">
    <h2>Konsistenz</h2>
    {issues.length > 0 && (
      <ul className="checks">
        {issues.map((issue) => (
          <li key={`${issue.path}-${issue.message}`} className="check">
            <StatusIcon passed={false} />
            <span>
              <strong>Ungültige Eingabe</strong> <code>{issue.path}</code>: {issue.message}
            </span>
          </li>
        ))}
      </ul>
    )}
    {checks && (
      <ul className="checks">
        {checks.map((check) => (
          <li key={check.id} className="check">
            <StatusIcon passed={check.passed} />
            <span>
              <strong>{check.label}</strong>
              <span className="muted"> — {check.passed ? 'OK' : 'nicht erfüllt'} · {check.detail}</span>
            </span>
          </li>
        ))}
      </ul>
    )}
  </section>
);
