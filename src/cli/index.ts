#!/usr/bin/env node
import { COMMANDS, globalValues, globalFlags } from './commands-manifest.js';
import { detectOutputFormat } from './output.js';
import { ExitCode } from './exit-codes.js';
import type { CliContext, OutputFormat } from './types.js';

import { version } from '../version.js';
import { start, inspect } from './commands/adoption.js';
import { guide, capabilities, registry } from './guidance.js';
import { doctor, upgrade } from './commands/init.js';
import { impact } from './commands/impact.js';
import { receipt } from './commands/receipt.js';
import { mutate } from './commands/mutate.js';
import { refine } from './commands/refine.js';
import { discover, conform } from './commands/observations.js';
import { workflow } from './commands/workflow.js';
import { audit } from './commands/audit.js';
import { formalCheck } from './commands/formal-check.js';
import { gate, lock, traceExport } from './commands/gate.js';
import { guide as projectGuide } from './commands/guide.js';
import { design } from './commands/design.js';
export { COMMANDS };

function parse(args: string[], valueFlags: Set<string>, flags: Set<string>): Map<string, string> {
  const values = new Map<string, string>();
  for (let i = 0; i < args.length; i++) {
    const arg = args[i];
    if (values.has(arg)) {
      throw new Error(`Repeated option: ${arg}`);
    }
    if (flags.has(arg)) {
      values.set(arg, 'true');
      continue;
    }
    if (!valueFlags.has(arg)) {
      throw new Error(`Unknown option: ${arg}`);
    }
    const value = args[++i];
    if (!value || (value.startsWith('-') && value !== '-')) {
      throw new Error(`Missing value for ${arg}`);
    }
    values.set(arg, value);
  }
  return values;
}

function help(): void {
  process.stdout.write('Specify — a spec-driven development gate for OpenSpec requirements\n\n');
  for (const command of COMMANDS) {
    process.stdout.write(`  ${command.name.padEnd(15)} ${command.description}\n`);
  }
  process.stdout.write(
    '\nGlobal options: --format json|text|markdown|ndjson, --fields paths, --quiet\nRun without arguments for the JSON command manifest. Migration: docs/migration-0.8.md\n',
  );
}

async function main(args: string[]): Promise<number> {
  if (args.includes('--version') || args.includes('-V')) {
    process.stdout.write(version + '\n');
    return 0;
  }
  if (args.length === 0) {
    process.stdout.write(JSON.stringify(registry()) + '\n');
    return 0;
  }
  if (args.includes('--help') || args.includes('-h')) {
    help();
    return 0;
  }
  // Global options may appear before or after the command.
  const globals: string[] = [];
  const rest: string[] = [];
  for (let i = 0; i < args.length; i++) {
    if (globalValues.has(args[i])) {
      globals.push(args[i], args[++i]);
    } else if (globalFlags.has(args[i])) {
      globals.push(args[i]);
    } else {
      rest.push(args[i]);
    }
  }
  const global = parse(globals, globalValues, globalFlags);
  const format =
    global.get('--format') ??
    global.get('--output-format') ??
    (global.has('--json') ? 'json' : detectOutputFormat());
  if (!['json', 'text', 'markdown', 'ndjson'].includes(format)) {
    throw new Error(`Unknown output format: ${format}`);
  }
  const ctx: CliContext = {
    outputFormat: format as OutputFormat,
    fields: global.get('--fields')?.split(','),
    quiet: global.has('--quiet') || global.has('-q'),
  };
  const first = rest.shift();
  const name = first === 'formal' || first === 'trace' ? `${first} ${rest.shift() ?? ''}` : first;
  const command = COMMANDS.find((entry) => entry.name === name);
  if (!command) {
    throw new Error(`Unknown or removed command: ${name}. See docs/migration-0.8.md`);
  }
  const topic = name === 'guide' && rest[0] && !rest[0].startsWith('-') ? rest.shift() : undefined;
  const options = parse(
    rest,
    new Set(
      command.parameters
        .filter((p) => p.type !== 'boolean' && p.name.startsWith('--'))
        .map((p) => p.name),
    ),
    new Set(command.parameters.filter((p) => p.type === 'boolean').map((p) => p.name)),
  );
  const get = (key: string): string | undefined => options.get(key);
  const selection = { root: get('--root'), requirement: get('--requirement') };
  switch (command.name) {
    case 'guide':
      if (topic && options.has('--workflow')) {
        throw new Error('Choose either a guide topic or --workflow.');
      }
      if (topic) return guide(topic, ctx);
      if (!options.size) return workflow(command.name, options, ctx);
      return projectGuide({ root: selection.root, workflow: get('--workflow') }, ctx);
    case 'design':
      return design(
        {
          root: get('--root'),
          area: get('--area'),
          change: get('--change'),
          save: options.has('--save'),
          propose: options.has('--propose'),
          accept: get('--accept'),
          decision: get('--decision'),
          history: options.has('--history'),
          details: options.has('--details'),
        },
        ctx,
      );
    case 'impact':
      return impact({ ...selection, base: get('--base'), file: get('--file') }, ctx);
    case 'receipt':
      return receipt({ root: selection.root }, ctx);
    case 'mutate':
      return mutate({ ...selection, plan: get('--plan'), report: get('--report') }, ctx);
    case 'refine':
      return refine({ ...selection, contract: get('--contract'), report: get('--report') }, ctx);
    case 'discover':
      if (!options.has('--observations')) {
        if (options.has('--requirement'))
          throw new Error('--requirement needs --observations for discovery');
        return workflow(command.name, options, ctx);
      }
      if (['--base', '--changed', '--deep', '--area'].some((key) => options.has(key)))
        throw new Error('Use inventory flags separately from --observations');
      return discover({ ...selection, observations: get('--observations') }, ctx);
    case 'conform':
      return conform(
        { ...selection, observations: get('--observations'), rules: get('--rules') },
        ctx,
      );
    case 'status':
    case 'investigate':
    case 'drift':
    case 'capture':
      return workflow(command.name, options, ctx);
    case 'audit':
      return audit(
        {
          root: get('--root'),
          requirement: get('--requirement'),
          file: get('--file'),
          lane: get('--lane'),
          semantics: get('--semantics'),
          lemma: get('--lemma'),
        },
        ctx,
      );
    case 'formal check':
      return formalCheck(
        {
          root: get('--root'),
          tool: get('--tool'),
          change: get('--change'),
          timeoutMs: get('--timeout-ms'),
          quintBin: get('--quint-bin'),
          leanBin: get('--lean-bin'),
          lakeBin: get('--lake-bin'),
          lemmascriptBin: get('--lemmascript-bin'),
          verusBin: get('--verus-bin'),
          aelBin: get('--ael-bin'),
        },
        ctx,
      );
    case 'capabilities':
      return capabilities(ctx);
    case 'doctor':
      return doctor({ root: get('--root') }, ctx);
    case 'upgrade':
      return upgrade(
        {
          root: get('--root'),
          dryRun: options.has('--dry-run'),
          allowBreaking: options.has('--allow-breaking'),
        },
        ctx,
      );
    case 'baseline':
      return inspect({ root: selection.root, refresh: options.has('--refresh') }, ctx);
    case 'verify':
    case 'gate':
      return gate(
        {
          root: get('--root'),
          tool: get('--tool'),
          policy: get('--policy'),
          base: get('--base'),
          testReport: get('--test-report'),
          hook: get('--hook'),
          timeoutMs: get('--timeout-ms'),
          quintBin: get('--quint-bin'),
          leanBin: get('--lean-bin'),
          lakeBin: get('--lake-bin'),
          lemmascriptBin: get('--lemmascript-bin'),
          verusBin: get('--verus-bin'),
          aelBin: get('--ael-bin'),
          changed: options.has('--changed'),
          skipVerify: options.has('--skip-verify'),
          noCache: options.has('--no-cache'),
          jobs: get('--jobs'),
        },
        ctx,
      );
    case 'lock':
      return lock({ root: get('--root') }, ctx);
    case 'trace export':
      return traceExport(
        {
          root: get('--root'),
          out: get('--out'),
          traces: get('--traces'),
          maxSteps: get('--max-steps'),
          seed: get('--seed'),
          quintBin: get('--quint-bin'),
        },
        ctx,
      );
    case 'init':
      return start(
        {
          root: get('--root'),
          agents: get('--agents'),
          ci: options.has('--ci'),
          tools: get('--tools'),
          openspecBin: get('--openspec-bin'),
          skipOpenspec: options.has('--skip-openspec'),
        },
        ctx,
      );
    default:
      throw new Error(`Unknown command: ${name}`);
  }
}

main(process.argv.slice(2))
  .then((code) => {
    process.exitCode = code;
  })
  .catch((error: unknown) => {
    const message = error instanceof Error ? error.message : String(error);
    process.stdout.write(JSON.stringify({ error: 'invalid_input', message }) + '\n');
    process.stderr.write(message + '\n');
    process.exitCode = ExitCode.PARSE_ERROR;
  });
