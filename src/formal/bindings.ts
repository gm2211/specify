import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

export function boundFile(root: string, file: string, directory = false): string {
  const base = fs.realpathSync(root);
  if (
    !file.trim() ||
    path.win32.parse(file).root ||
    file.includes('\\') ||
    file.split('/').some((part) => part === '..' || part.toLowerCase() === '.git')
  )
    throw new Error('Expected a project-relative path: ' + file);
  const resolved = fs.realpathSync(path.join(base, file));
  const rel = path.relative(base, resolved);
  if (rel === '..' || rel.startsWith('..' + path.sep) || path.isAbsolute(rel))
    throw new Error('Path resolves outside the project: ' + file);
  const stat = fs.statSync(resolved);
  if (directory ? !stat.isDirectory() : !stat.isFile())
    throw new Error('Invalid evidence input: ' + file);
  return resolved;
}

export function bindingHash(root: string, file: string): string {
  try {
    return createHash('sha256')
      .update(fs.readFileSync(boundFile(root, file)))
      .digest('hex');
  } catch {
    return 'missing';
  }
}
