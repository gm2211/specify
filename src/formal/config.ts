import fs from 'node:fs';
import path from 'node:path';

/** Incremental enforces strict checks except for unchanged recorded gaps. */
export type Policy = 'strict' | 'incremental' | 'warn';

export interface SpecifyConfig {
  policy: Policy;
  /** JUnit XML or TAP files written by the project's own test run, relative to the root. */
  testReports: string[];
  /** Optional content snapshot written after the native test and evidence jobs. */
  receipt?: string;
}

export const CONFIG_FILE = path.join('formal', 'specify.json');

/** Read `formal/specify.json`. A project without one gets the `warn` policy and no test reports. */
export function loadConfig(root: string): SpecifyConfig {
  const file = path.join(root, CONFIG_FILE);
  if (!fs.existsSync(file)) return { policy: 'warn', testReports: [] };
  let raw: unknown;
  try {
    raw = JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch (error) {
    throw new Error(`${CONFIG_FILE} is not valid JSON: ${(error as Error).message}`);
  }
  if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) {
    throw new Error(`${CONFIG_FILE} must be a JSON object`);
  }
  const {
    schemaVersion = 1,
    policy = 'warn',
    testReports = [],
    receipt,
    ...unknown
  } = raw as Record<string, unknown>;
  if (schemaVersion !== 1)
    throw new Error(`Unsupported ${CONFIG_FILE} schema. Review migration before upgrading.`);
  const extra = Object.keys(unknown);
  if (extra.length) throw new Error(`${CONFIG_FILE} has unknown keys: ${extra.join(', ')}`);
  if (policy !== 'strict' && policy !== 'warn' && policy !== 'incremental') {
    throw new Error(`${CONFIG_FILE}: policy must be "strict", "incremental" or "warn"`);
  }
  if (!Array.isArray(testReports) || testReports.some((entry) => typeof entry !== 'string')) {
    throw new Error(`${CONFIG_FILE}: testReports must be a list of file paths`);
  }
  if (
    receipt !== undefined &&
    (typeof receipt !== 'string' ||
      !receipt.trim() ||
      path.win32.parse(receipt).root ||
      receipt.includes('\\') ||
      receipt.split('/').includes('..'))
  ) {
    throw new Error(`${CONFIG_FILE}: receipt must be a project-relative file path`);
  }
  return {
    policy,
    testReports: testReports as string[],
    ...(receipt === undefined ? {} : { receipt }),
  };
}
