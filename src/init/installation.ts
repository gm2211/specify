import { createHash } from 'node:crypto';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';

import { agentsBody, agentsContent } from './agents.js';
import { PRE_PUSH, prePushScript, prePushStatus, stopSettings } from './hooks.js';
import { launcher } from './launcher.js';
import { UPDATE_TEMPLATE, UPDATE_WORKFLOW } from './updater.js';

export const INSTALL_FILE = 'formal/specify.install.json';
export const DEFAULT_TOOLS = 'claude,codex';
const WORKFLOW = '.github/workflows/specify.yml';
const WORKFLOW_MARKER = '# Managed by Specify.';
const CLAUDE_SETTINGS = '.claude/settings.json';
const SKILL = 'skills/specify-sdd/SKILL.md';
const LEGACY = 'skills/specify-formal-properties/SKILL.md';
// Known versions of the old bundled skill. Never remove an edited copy.
const LEGACY_DIGESTS = new Set([
  '90865fed01bfdcca5bd1ee3fa1091eb47da22e0778151ab473120e9efb9e221c',
  'a6c72b83096de0d54f713c11f1ca30671f4b5ff45e326071e41b40107bede0a6',
  '22556bbbf81b0c1493d3632b1ec0684ad556623c1a63b4036af1b170cf1b0fec',
  '00f698b0f6ca5de1e6f64946a83878ada9cc05b5461beae95d09d85c0eb1f904',
  '4da363c7411891bd74f7e6ead30c2e153b8d8bc987529c4bef1b8be0b4f7fa4c',
  'b60b38a6cbdfc83db8eafd8bcbff27265692d406f275c60c6307b08916508037',
  'f85f55e1e04010ca44c3a55570f9f4d80e5debea458e1516a98ba9f20ebb2f20',
  'bcbd713aece748311cc15554d2c566b6475e6e6c3ed4c7f3f4755cd30f506567',
]);

interface Installation {
  schemaVersion: 1;
  cliVersion: string;
  agents: string;
  tools: string[];
  ci: boolean;
  skillSha256: string;
  launcherSha256: string;
  workflowSha256: string;
  updaterSha256?: string;
}

interface Options {
  agents?: string;
  tools?: string;
  ci?: boolean;
  allowBreaking?: boolean;
}

function sha256(text: string): string {
  return createHash('sha256').update(text).digest('hex');
}

/** Check every component, including dangling links. Never write through a shared inode. */
export function projectFile(root: string, name: string): string {
  const target = path.resolve(root, name);
  const relative = path.relative(root, target);
  if (!relative || relative.startsWith('..' + path.sep) || path.isAbsolute(relative)) {
    throw new Error(`Path must stay inside project: ${name}`);
  }
  let current = root;
  for (const component of relative.split(path.sep)) {
    current = path.join(current, component);
    const stat = fs.lstatSync(current, { throwIfNoEntry: false });
    if (!stat) break;
    if (current === target ? !stat.isFile() || stat.nlink !== 1 : !stat.isDirectory()) {
      throw new Error(`Refusing linked or invalid installation path: ${current}`);
    }
  }
  return target;
}

function read(root: string, file: string): string | undefined {
  const target = projectFile(root, file);
  return fs.existsSync(target) ? fs.readFileSync(target, 'utf8') : undefined;
}

function previousInstall(root: string): Installation | undefined {
  const raw = read(root, INSTALL_FILE);
  if (raw === undefined) return;
  const value = JSON.parse(raw) as Installation;
  if (value?.schemaVersion !== 1) {
    throw new Error(`Unsupported ${INSTALL_FILE} schema. Use a compatible release to migrate.`);
  }
  if (
    typeof value.cliVersion !== 'string' ||
    !/^\d+\.\d+\.\d+$/.test(value.cliVersion) ||
    typeof value.agents !== 'string' ||
    !Array.isArray(value.tools) ||
    !value.tools.every((t) => typeof t === 'string') ||
    typeof value.ci !== 'boolean' ||
    ![
      value.skillSha256,
      value.launcherSha256,
      value.workflowSha256,
      ...(value.ci ? [value.updaterSha256] : []),
    ].every((digest) => typeof digest === 'string' && /^[a-f0-9]{64}$/.test(digest))
  ) {
    throw new Error(`Invalid ${INSTALL_FILE}. Repair the installation record before upgrading.`);
  }
  return value;
}

function checkVersion(from: string, to: string, allowBreaking: boolean | undefined): void {
  const before = from.split('.').map(Number);
  const after = to.split('.').map(Number);
  const change = before.findIndex((part, i) => part !== after[i]);
  if (change === -1) return;
  if (before[change] > after[change]) throw new Error(`Refusing downgrade from ${from} to ${to}`);
  if (change === 0 && !allowBreaking) {
    throw new Error(`Review migration from ${from} to ${to}, then run upgrade --allow-breaking`);
  }
}

function workflow(version: string): string {
  return `${WORKFLOW_MARKER} Remove this line before customizing the workflow.
# To link test reports, add a test job and pass its test-reports-artifact to the formal job.
name: Specify
on: [pull_request, push]
permissions:
  contents: read
jobs:
  formal:
    uses: gm2211/specify/.github/workflows/formal.yml@v${version}
    with:
      specify-ref: v${version}
`;
}

function checkCI(root: string, version: string, managed: boolean): string[] {
  const folder = path.join(root, '.github/workflows');
  projectFile(root, '.github/workflows/specify.yml');
  if (!fs.existsSync(folder)) return [];
  const findings: string[] = [];
  for (const file of fs.readdirSync(folder)) {
    const target = '.github/workflows/' + file;
    if (!/\.ya?ml$/.test(file) || (target === WORKFLOW && managed)) continue;
    const body = read(root, target) ?? '';
    const refs = [
      ...body.matchAll(
        /^\s*uses:\s*["']?gm2211\/specify\/\.github\/workflows\/formal\.yml@([^\s"']+)/gm,
      ),
    ];
    if (!refs.length) continue;
    const pins = [...body.matchAll(/^\s*specify-ref:\s*["']?([^\s"']+)/gm)];
    if ([...refs, ...pins].some((match) => match[1] !== 'v' + version)) {
      findings.push(`${target}: review Specify workflow and specify-ref pins against v${version}`);
    }
  }
  return findings;
}

function bundledSkill(): string {
  const base = import.meta.url.endsWith('.ts') ? '../../' : '../../../';
  return fs.readFileSync(fileURLToPath(new URL(base + SKILL, import.meta.url)), 'utf8');
}

function projectCommand(root: string): string {
  // Only use the developer launcher in the Specify source tree. Never shadow another executable.
  if (
    fs.existsSync(path.join(root, 'src/init/installation.ts')) &&
    fs.existsSync(path.join(root, 'src/cli/index.ts')) &&
    read(root, 'specify')?.startsWith('#!/usr/bin/env bash\n# specify — CLI entry point')
  )
    return './specify';
  return './formal/specify';
}

interface Edit {
  file: string;
  body?: string;
  executable?: boolean;
}

function instructionsPath(root: string, name: string): string {
  const target = path.join(root, 'AGENTS.md');
  if (
    path.resolve(root, name) === target &&
    fs.lstatSync(target, { throwIfNoEntry: false })?.isSymbolicLink()
  ) {
    const destination = path.resolve(root, fs.readlinkSync(target));
    if (
      destination === path.join(root, 'CLAUDE.md') &&
      fs.lstatSync(destination, { throwIfNoEntry: false })?.isFile()
    ) {
      throw new Error(
        'AGENTS.md links to CLAUDE.md. Run init --agents CLAUDE.md to manage the target and preserve the link.',
      );
    }
  }
  return path.relative(root, projectFile(root, name));
}

export function planInstallation(root: string, version: string, options: Options = {}) {
  const previous = previousInstall(root);
  if (previous) checkVersion(previous.cliVersion, version, options.allowBreaking);
  const command = projectCommand(root);
  const skill = bundledSkill();
  const tools =
    options.tools?.split(',').map((t) => t.trim()) ?? previous?.tools ?? DEFAULT_TOOLS.split(',');
  const agents = instructionsPath(root, options.agents ?? previous?.agents ?? 'AGENTS.md');
  if (
    agents.split(path.sep).includes('.git') ||
    agents.endsWith('/SKILL.md') ||
    !/\.md$/i.test(agents) ||
    agents === 'formal/README.md'
  )
    throw new Error('Choose a project Markdown instructions file, outside managed paths');
  const metadata: Installation = {
    schemaVersion: 1,
    cliVersion: version,
    agents,
    tools,
    ci: options.ci || previous?.ci || false,
    skillSha256: sha256(skill),
    launcherSha256: sha256(launcher(version)),
    workflowSha256: sha256(workflow(version)),
  };
  const edits: Edit[] = [];
  function update(file: string, body: string, executable = false): void {
    const current = read(root, file);
    if (current !== body || (executable && !(fs.statSync(path.join(root, file)).mode & 0o100))) {
      edits.push({ file, body, executable });
    }
  }
  function generated(
    file: string,
    render: (v: string) => string,
    priorDigest: string | undefined,
    executable = false,
  ): void {
    const current = read(root, file);
    if (current !== undefined && current !== render(version) && sha256(current) !== priorDigest) {
      if (file === WORKFLOW) {
        throw new Error(
          `Preserving customized ${file}. Remove its first "${WORKFLOW_MARKER}" line to manage this workflow yourself.`,
        );
      }
      throw new Error(`Preserving customized ${file}. Review and migrate it manually.`);
    }
    update(file, render(version), executable);
  }
  if (command === './formal/specify')
    generated('formal/specify', launcher, previous?.launcherSha256, true);
  let managedWorkflow = false;
  if (metadata.ci) {
    const starter = read(root, WORKFLOW);
    managedWorkflow = starter === undefined || starter.startsWith(WORKFLOW_MARKER);
    metadata.updaterSha256 = sha256(UPDATE_TEMPLATE);
    if (managedWorkflow) generated(WORKFLOW, workflow, previous?.workflowSha256);
    generated(UPDATE_WORKFLOW, () => UPDATE_TEMPLATE, previous?.updaterSha256);
  }
  const current = read(root, agents) ?? '';
  const instructions = agentsContent(current, agentsBody(command));
  if (current.replace(/\s+/g, ' ') !== instructions.replace(/\s+/g, ' '))
    update(agents, instructions);
  const claude = tools.includes('claude') || tools.includes('all');
  const codex = tools.includes('codex') || tools.includes('all');
  const skills: string[] = [];
  for (const [folder, enabled] of [
    ['.claude', claude],
    ['.agents', codex],
  ] as const) {
    if (!enabled) continue;
    const legacy = folder + '/' + LEGACY;
    const old = read(root, legacy);
    if (old !== undefined) {
      if (!LEGACY_DIGESTS.has(sha256(old)))
        throw new Error(`Preserving customized ${legacy}. Migrate local edits manually.`);
      edits.push({ file: legacy });
    }
    const target = folder + '/' + SKILL;
    const installed = read(root, target);
    if (
      installed !== undefined &&
      installed !== skill &&
      sha256(installed) !== previous?.skillSha256
    ) {
      throw new Error(`Preserving customized ${target}. Migrate local edits manually.`);
    }
    update(target, skill);
    skills.push(path.join(root, target));
  }
  if (claude) update(CLAUDE_SETTINGS, stopSettings(read(root, CLAUDE_SETTINGS), command));
  const prePush = prePushStatus(root, command);
  if (prePush === 'installed') update(PRE_PUSH, prePushScript(command), true);
  if (JSON.stringify(previous) !== JSON.stringify(metadata))
    update(INSTALL_FILE, JSON.stringify(metadata, null, 2) + '\n');
  const findings = checkCI(root, version, managedWorkflow);
  // Hooks live in .git and are absent on fresh clones. Keep local setup out of project drift.
  const localSetup =
    prePush === 'installed' && !fs.existsSync(path.join(root, PRE_PUSH)) ? [PRE_PUSH] : [];
  const changes = edits.map((edit) => edit.file).filter((file) => !localSetup.includes(file));
  if (new Set(changes).size !== changes.length) throw new Error('Conflicting installation targets');
  return {
    command,
    tools,
    agents: path.join(root, agents),
    skills,
    hooks: { stop: claude ? path.join(root, CLAUDE_SETTINGS) : undefined, prePush },
    from: previous?.cliVersion ?? null,
    to: version,
    changes,
    localSetup,
    findings,
    apply() {
      for (const edit of edits) {
        const file = projectFile(root, edit.file);
        if (edit.body === undefined) {
          fs.unlinkSync(file);
          continue;
        }
        fs.mkdirSync(path.dirname(file), { recursive: true });
        fs.writeFileSync(file, edit.body);
        if (edit.executable) fs.chmodSync(file, 0o755);
      }
    },
  };
}
