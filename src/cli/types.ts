export type OutputFormat = 'json' | 'text' | 'markdown' | 'ndjson';

export interface CommandMode {
  name: string;
  description: string;
  required_parameters: string[];
  optional_parameters?: string[];
  condition?: string;
}

export interface Guidance {
  description: string;
  when: string;
  prerequisites: string;
  examples: [string, ...string[]];
  evidence: string;
  limits: string;
  failure: string;
}

export interface CommandDefinition extends Guidance {
  name: string;
  parameters: ParameterDefinition[];
  modes?: CommandMode[];
}

export interface ParameterDefinition {
  name: string;
  type: 'string' | 'number' | 'boolean';
  required: boolean;
  description: string;
  default?: unknown;
}

export interface CliContext {
  outputFormat: OutputFormat;
  fields?: string[];
  quiet: boolean;
}
