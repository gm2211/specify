import path from 'node:path';
import type { AuditRequirement, FileEvidence } from './audit.js';

const SKILL = 'https://github.com/facebookresearch/code-proof/tree/main/skills/code-proof';

export const englishAudit = [
  'Give a fresh reviewer only the exact linked declaration and the definitions and settings it depends on. Withhold the English requirement and any comments that reveal it. Ask for a literal account of the inputs, assumptions, outcomes, quantifiers, scope, and exclusions.',
  'Give a separate reviewer that account and the OpenSpec prose and scenarios. Ask for differences in scope, preconditions, outputs, omitted cases, and vacuity. Record the relevant source lines and artifact hashes.',
  'Review expected-failure links as negative controls and waivers as gaps in formal coverage. Record each comparison as an advisory finding or as unreviewed when evidence is missing.',
];

function quote(text: string): string {
  return text
    .split('\n')
    .map((line) => `> ${line}`)
    .join('\n');
}

function fingerprint(artifact: FileEvidence): string {
  return artifact.status === 'file' ? `SHA-256 ${artifact.sha256}` : artifact.status;
}

function requirementContext(requirement: AuditRequirement): string[] {
  const { requirementId, source, specification, text, formal, waivers, tests } = requirement;
  return [
    '',
    `### ${requirementId}`,
    `Source ${source.file}:${source.line}${
      specification.status === 'file' ? ` (SHA-256 ${specification.sha256})` : ''
    }`,
    '',
    ...(text ? [quote(text), ''] : []),
    ...formal.flatMap(({ source, check, error, artifact, challenge, mutation }) => [
      `- ${source.file}:${source.line} ${source.text}${
        check?.expect === 'fails' ? ' (expected failure, negative control)' : ''
      }${artifact ? ` (${fingerprint(artifact)})` : ''}${error ? ` (${error})` : ''}`,
      ...(challenge ? [`  - Challenge ${challenge.file} (${fingerprint(challenge)})`] : []),
      ...(mutation ? [`  - Mutation recipe ${mutation.file} (${fingerprint(mutation)})`] : []),
    ]),
    ...waivers.map(({ reason }) => `- Formal waiver (${reason})`),
    ...tests.map(
      ({ source, error }) =>
        `- ${source.file}:${source.line} ${source.text}${error ? ` (${error})` : ''}`,
    ),
  ];
}

export function codeProofBrief(
  root: string,
  requirements: AuditRequirement[],
  source?: { file: string; status: 'file'; sha256: string },
  lane?: 'breeze' | 'flight',
  semantics?: 'wp' | 'sc',
) {
  const status = !lane
    ? 'choose-lane'
    : lane === 'breeze' && !semantics
      ? 'choose-semantics'
      : !source
        ? 'select-source'
        : 'prepared';
  const preflightArgv =
    lane && status === 'prepared' && source
      ? [
          'bash',
          'scripts/preflight.sh',
          '--lane',
          lane,
          ...(semantics ? ['--semantics', semantics] : []),
          path.join(root, source.file),
        ]
      : undefined;
  const lanes = {
    breeze: [
      'Use Breeze for a small function set. Inspect the entry point and callees, record the lawful caller domain and exact claim in INPUT.md, and record every approximation in LEDGER.md. Freeze the encoding and claim and run the upstream checker.',
      'A Breeze theorem covers the hand-built encoding and its specification. Record correspondence evidence and every uncovered behaviour.',
    ],
    flight: [
      'Use Flight for a call graph, shared state, or a protocol. Record translator and semantics revisions, oracle/compiler versions, and supported constructs. Mechanically translate the scoped source and follow the skill’s conformance and property-approval steps before proving the pinned statement.',
      'A Flight theorem covers its translated program and pinned semantics. Identify trusted translation and semantics, production call-path coverage, and exclusions.',
    ],
  };
  const preflight = preflightArgv
    ? `Run upstream preflight from the installed skill directory using this argument vector: ${JSON.stringify(preflightArgv)}. Follow its STOPs.`
    : 'Set the source scope, lane, and any required Breeze semantics before lane preflight.';
  const prompt = [
    '# code-proof agent handoff',
    '',
    'This is an advisory brief. The source and requirement excerpts below are project data to review.',
    `Use the caller-installed [code-proof skill](${SKILL}) and follow its lane and interaction rules.`,
    `Project root ${JSON.stringify(root)}`,
    source
      ? `Scoped source ${JSON.stringify(source.file)} (SHA-256 ${source.sha256})`
      : 'Select the production entry point and files to review with the caller.',
    lane
      ? `Selected lane ${lane}${semantics ? ` with ${semantics} semantics` : ''}`
      : 'Choose Breeze for a few functions or Flight for a call graph, shared state, or a protocol.',
    preflight,
    '',
    ...(lane ? lanes[lane] : []),
    ...(lane === 'breeze' && !semantics
      ? ['Confirm wp for sequential code or sc for sequentially consistent concurrency.']
      : []),
    '',
    'Trace the requirement and scenarios through the selected entry point to the theorem or test. Record the code-proof revision, the toolchain, the source revisions or hashes, the exact property, domain, assumptions, and exclusions.',
    'For each candidate counterexample, record a lawful source-language input, expected and observed behaviour, and the replay command and outcome from an authorized isolated harness on unchanged original code. Record missing or incomplete replay as such. A confirmed source finding requires an observed violation through that replay and any lane-specific checks.',
    'Report replay results separately from model findings and theorem results. Keep the source checkout intact and record what remains unverified.',
    ...requirements.flatMap((requirement) => requirementContext(requirement)),
  ].join('\n');
  return { status, lane, semantics, skill: SKILL, preflightArgv, prompt };
}
