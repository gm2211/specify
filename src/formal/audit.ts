import { createHash } from 'node:crypto';
import { existsSync, readFileSync, realpathSync, statSync } from 'node:fs';
import path from 'node:path';
import { codeProofBrief, englishAudit } from './audit-brief.js';
import { scanOpenSpec } from './openspec.js';
import type { FormalReference, OpenSpecRequirement } from './openspec.js';
import type { FormalWaiver, VerifyLink } from './types.js';

export interface AuditOptions {
  root?: string;
  requirement?: string;
  file?: string;
  lane?: string;
  semantics?: string;
  lemma?: string;
}

export type FileEvidence =
  | { file: string; status: 'file'; sha256: string }
  | { file: string; status: 'directory' | 'unreadable' | 'outside-root' };

type AuditedReference = FormalReference & {
  artifact?: FileEvidence;
  challenge?: FileEvidence;
  mutation?: FileEvidence;
};

export type AuditRequirement = OpenSpecRequirement & {
  specification: FileEvidence;
  formal: AuditedReference[];
  waivers: FormalWaiver[];
  tests: VerifyLink[];
};

function inRoot(root: string, target: string): boolean {
  const relative = path.relative(root, target);
  return !path.isAbsolute(relative) && relative !== '..' && !relative.startsWith('..' + path.sep);
}

function inspectArtifact(root: string, file: string): FileEvidence {
  const location = path.resolve(root, file);
  if (path.isAbsolute(file) || path.win32.isAbsolute(file) || !inRoot(root, location)) {
    return { file, status: 'outside-root' };
  }
  try {
    const canonical = realpathSync(location);
    if (!inRoot(root, canonical)) {
      return { file, status: 'outside-root' };
    }
    const info = statSync(canonical);
    if (info.isDirectory()) {
      return { file, status: 'directory' };
    }
    if (info.isFile()) {
      return {
        file: path.relative(root, canonical).split(path.sep).join('/'),
        status: 'file',
        sha256: createHash('sha256').update(readFileSync(canonical)).digest('hex'),
      };
    }
  } catch {
    return { file, status: 'unreadable' };
  }
  return { file, status: 'unreadable' };
}

/** Check the name before delegating complete declaration extraction to ClaimCheck. */
function hasDafnyDeclaration(source: string, name: string): boolean {
  const code = source.replace(/\/\*[\s\S]*?\*\/|\/\/[^\r\n]*|"(?:\\.|[^"\\])*"/g, ' ');
  for (const keyword of code.matchAll(/\b(?:lemma|method)\s+/g)) {
    let declaration = code.slice(keyword.index + keyword[0].length);
    while (declaration.startsWith('{:')) {
      const close = declaration.indexOf('}');
      if (close === -1) {
        break;
      }
      declaration = declaration.slice(close + 1).trimStart();
    }
    if (/^[A-Za-z_][\w']*/.exec(declaration)?.[0] === name) {
      return true;
    }
  }
  return false;
}

function prepareClaimcheck(
  root: string,
  lemma: string | undefined,
  file: FileEvidence | undefined,
  requirements: AuditRequirement[],
  selectedRequirement: string | undefined,
) {
  if (lemma === undefined) {
    return {
      status: 'input-needed' as const,
      message:
        'Supply a Dafny file, its lemma name, and one requirement to prepare a ClaimCheck mapping.',
    };
  }
  if (file?.status !== 'file' || path.extname(file.file) !== '.dfy' || !selectedRequirement) {
    throw new Error('--lemma needs a .dfy --file and an explicit --requirement');
  }
  if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(lemma)) {
    throw new Error('--lemma must be an unqualified Dafny declaration name');
  }
  const content = readFileSync(path.join(root, file.file));
  if (createHash('sha256').update(content).digest('hex') !== file.sha256) {
    throw new Error('The Dafny input changed while preparing the audit. Retry with stable inputs.');
  }
  if (!hasDafnyDeclaration(content.toString(), lemma)) {
    throw new Error(`No Dafny lemma or method named ${lemma} in ${file.file}`);
  }
  const [requirement] = requirements;
  if (!requirement?.text) {
    throw new Error('ClaimCheck needs requirement prose');
  }
  return {
    status: 'prepared' as const,
    requirementId: requirement.requirementId,
    artifact: file,
    mapping: [{ requirement: requirement.text, lemmaName: lemma }],
    argv: ['claimcheck', '--mapping', 'claimcheck-mapping.json', '--dfy', file.file, '--json'],
    message:
      'Run ClaimCheck separately after reviewing the mapping and selected source. Its result is advisory.',
  };
}

export function createAudit(options: AuditOptions) {
  const root = realpathSync(options.root ?? '.');
  const { requirement, lane, semantics } = options;
  if (lane !== undefined && lane !== 'breeze' && lane !== 'flight') {
    throw new Error('--lane must be breeze or flight');
  }
  if (
    semantics !== undefined &&
    (lane !== 'breeze' || (semantics !== 'wp' && semantics !== 'sc'))
  ) {
    throw new Error('--semantics must be wp or sc and requires --lane breeze');
  }

  const basics = path.join(root, 'openspec', 'specs');
  if (!existsSync(basics)) {
    throw new Error(`No OpenSpec specs at ${basics}. Run \`specify init\` first.`);
  }
  if (!inRoot(root, realpathSync(basics))) {
    throw new Error('The OpenSpec specs directory must resolve inside the project root');
  }
  const scan = scanOpenSpec(root);
  const selected = scan.requirements.filter(
    (item) => requirement === undefined || item.requirementId === requirement,
  );
  if (requirement !== undefined && selected.length !== 1) {
    throw new Error(
      selected.length > 1
        ? `Ambiguous OpenSpec requirement: ${requirement}`
        : `Unknown OpenSpec requirement: ${requirement}`,
    );
  }

  const artifacts = new Map<string, FileEvidence>();
  const inspect = (file: string): FileEvidence => {
    const evidence = artifacts.get(file) ?? inspectArtifact(root, file);
    artifacts.set(file, evidence);
    return evidence;
  };
  const file = options.file === undefined ? undefined : inspect(options.file);
  if (file && file.status !== 'file') {
    throw new Error(`--file must be a readable project-relative file: ${file.file}`);
  }
  const requirements: AuditRequirement[] = selected.map((item) => ({
    ...item,
    specification: inspect(item.source.file),
    formal: scan.references
      .filter((ref) => ref.requirementId === item.requirementId)
      .map((ref): AuditedReference => {
        const { check } = ref;
        if (!check) {
          return ref;
        }
        return {
          ...ref,
          artifact: inspect(check.file),
          ...(check.tool === 'lean' && check.challenge
            ? { challenge: inspect(check.challenge) }
            : {}),
          ...(check.tool === 'verus' && check.mutation
            ? { mutation: inspect(check.mutation) }
            : {}),
        };
      }),
    waivers: scan.waivers.filter((waiver) => waiver.requirementId === item.requirementId),
    tests: scan.verifies.filter((verify) => verify.requirementId === item.requirementId),
  }));
  return {
    mode: 'advisory' as const,
    root,
    requirements,
    source: file,
    englishAudit,
    claimcheck: prepareClaimcheck(root, options.lemma, file, requirements, requirement),
    codeProof: codeProofBrief(root, requirements, file, lane, semantics),
  };
}
