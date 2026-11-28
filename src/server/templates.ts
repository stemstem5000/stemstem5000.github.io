import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import type { FinancialPlan } from '../domain';
import { examplePlan } from './examplePlan';
import { parsePlan } from './planService';

/**
 * Starting points for new clients: the built-in example plan plus every
 * `*.json` file in the (git-ignored) seed directory.
 */
export interface PlanTemplate {
  id: string;
  name: string;
}

export class TemplateNotFoundError extends Error {
  constructor(readonly templateId: string) {
    super(`Template "${templateId}" not found`);
    this.name = 'TemplateNotFoundError';
  }
}

export const EXAMPLE_TEMPLATE_ID = 'beispiel';
const FILE_PREFIX = 'datei:';

export class TemplateCatalog {
  constructor(private readonly seedDirectory: string) {}

  list(): PlanTemplate[] {
    const files = existsSync(this.seedDirectory)
      ? readdirSync(this.seedDirectory).filter((file) => file.endsWith('.json')).sort()
      : [];
    return [
      { id: EXAMPLE_TEMPLATE_ID, name: 'Beispielplan (fiktiv)' },
      ...files.map((file) => ({ id: `${FILE_PREFIX}${file}`, name: basename(file, '.json') })),
    ];
  }

  /** Loads and validates a template. Only ids from `list()` are accepted. */
  load(templateId: string): FinancialPlan {
    const template = this.list().find((t) => t.id === templateId);
    if (template === undefined) throw new TemplateNotFoundError(templateId);
    if (template.id === EXAMPLE_TEMPLATE_ID) return examplePlan;

    const file = join(this.seedDirectory, template.id.slice(FILE_PREFIX.length));
    return parsePlan(JSON.parse(readFileSync(file, 'utf8')));
  }
}
