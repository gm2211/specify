import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { format, resolveConfig } from 'prettier';
import { parseFormalLine } from '../formal/openspec.js';
import {
  BACKENDS,
  COMMANDS,
  globalFlags,
  globalValues,
  PROJECT_WORKFLOWS,
} from './commands-manifest.js';
import { PROJECT_GUIDANCE } from './commands/guide.js';
import { renderCapabilities, renderWorkflow, WORKFLOWS } from './guidance.js';
import type { Guidance } from './types.js';

function checkInstructions(name: string, info: Guidance) {
  const { description, when, prerequisites, examples, evidence, limits, failure } = info;
  if (
    !examples?.length ||
    ![description, when, prerequisites, evidence, limits, failure, ...examples].every((text) =>
      text?.trim(),
    )
  ) {
    throw new Error(name + ' has incomplete guidance');
  }
}

export function checkExample(invocation: string, expected?: string) {
  const entry = COMMANDS.find(({ name }) => (invocation + ' ').startsWith('specify ' + name + ' '));
  if (!entry || (expected && entry.name !== expected)) {
    throw new Error('Unknown or incorrect command in ' + invocation);
  }
  const options = new Set([
    ...globalValues,
    ...globalFlags,
    ...entry.parameters.map(({ name }) => name),
  ]);
  for (const word of invocation.split(' ')) {
    if (word.startsWith('-') && !options.has(word)) {
      throw new Error('Unknown option ' + word + ' in ' + invocation);
    }
  }
  if (entry.name === 'guide') {
    const args = invocation.split(' ');
    const topic = args[2];
    const index = args.indexOf('--workflow');
    if (index !== -1) {
      if (topic && !topic.startsWith('-')) {
        throw new Error('Conflicting guide options in ' + invocation);
      }
      if (!PROJECT_WORKFLOWS.some((name) => name === args[index + 1])) {
        throw new Error('Unknown guide workflow in ' + invocation);
      }
    }
    if (topic && !topic.startsWith('-') && !WORKFLOWS.some((flow) => flow.topic === topic)) {
      throw new Error('Unknown guide topic in ' + invocation);
    }
  }
}

export function checkRegistry() {
  const names = new Set<string>();
  for (const command of COMMANDS) {
    if (names.has(command.name)) {
      throw new Error('Duplicate command in registry: ' + command.name);
    }
    names.add(command.name);
    checkInstructions(command.name, command);
    if (!WORKFLOWS.some((flow) => flow.commands.includes(command.name))) {
      throw new Error(command.name + ' needs a workflow');
    }
    for (const example of command.examples) {
      checkExample(example, command.name);
    }
  }
  for (const [name, info] of Object.entries(BACKENDS)) {
    checkInstructions(name, info);
    for (const example of info.examples) {
      if (parseFormalLine(example.replace(/^- Formal: /, '')).tool !== name) {
        throw new Error('Incorrect backend in ' + example);
      }
    }
  }
  for (const name of PROJECT_WORKFLOWS) {
    checkExample('specify guide --workflow ' + name);
    const instructions = PROJECT_GUIDANCE[name];
    if (!instructions.length || instructions.some((line) => !line.trim())) {
      throw new Error(name + ' needs workflow guidance');
    }
    for (const match of instructions.join('\n').matchAll(/`(specify [^`]+)`/g)) {
      checkExample(match[1]);
    }
  }
  for (const flow of WORKFLOWS) {
    for (const name of flow.commands) {
      checkExample('specify ' + name);
    }
    for (const match of renderWorkflow(flow).matchAll(/`(specify [^`]+)`/g)) {
      checkExample(match[1]);
    }
  }
}

/** The portable skill uses bare subcommands so different launchers share one guide. */
export function checkSkill(markdown: string) {
  const examples = new Set<string>();
  for (const match of markdown.matchAll(/`([^`]+)`/g)) {
    const value = match[1].trim().replaceAll(/\s+/g, ' ');
    if (['./formal/specify', './specify', 'node package/dist/src/cli/index.js'].includes(value)) {
      continue;
    }
    const command = value.replace(/^(?:\.\/formal\/|\.\/)?specify /, '');
    checkExample('specify ' + command);
    examples.add(command.split(' ')[0]);
  }
  for (const command of [
    'capabilities',
    'discover',
    'investigate',
    'capture',
    'drift',
    'guide',
    'init',
    'doctor',
    'upgrade',
    'gate',
  ]) {
    if (!examples.has(command)) {
      throw new Error('Missing skill instruction for ' + command);
    }
  }
}

export async function commandDocs(mode: string) {
  if (mode !== '--write' && mode !== '--check') {
    throw new Error('Use --write or --check');
  }
  checkRegistry();
  checkSkill(readFileSync('skills/specify-sdd/SKILL.md', 'utf8'));
  const target = 'docs/commands.md';
  const source = [
    '<!-- Generated from CLI guidance. Run node --import tsx src/cli/guidance-docs.ts --write to refresh. -->',
    '# Specify command reference',
    ...WORKFLOWS.map((flow) => renderWorkflow(flow)),
    renderCapabilities(),
  ].join('\n\n');
  const result = await format(source, { ...(await resolveConfig(target)), filepath: target });
  if (mode === '--write') {
    writeFileSync(target, result);
  } else if (readFileSync(target, 'utf8') !== result) {
    throw new Error('Stale ' + target + '. Run node --import tsx src/cli/guidance-docs.ts --write');
  }
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  await commandDocs(process.argv[2]);
}
