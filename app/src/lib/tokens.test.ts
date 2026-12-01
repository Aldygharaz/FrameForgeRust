import { describe, it, expect } from 'vitest';

interface DirentLike {
  name: string;
  isDirectory(): boolean;
}

interface FsLike {
  readFileSync(path: URL, encoding: 'utf8'): string;
  readdirSync(path: URL, options: { withFileTypes: true }): DirentLike[];
}

const BUILTIN_COLORS = new Set([
  'transparent',
  'current',
  'white',
  'black',
  'inherit',
]);

const TEXT_UTILITIES = new Set([
  'left',
  'center',
  'right',
  'justify',
  'start',
  'end',
  'wrap',
  'nowrap',
  'balance',
  'pretty',
  'ellipsis',
  'clip',
  'xs',
  'sm',
  'base',
  'lg',
  'xl',
  '2xl',
  '3xl',
  '4xl',
]);

const BORDER_UTILITIES = new Set([
  '0',
  '2',
  '4',
  '8',
  'b',
  't',
  'l',
  'r',
  'x',
  'y',
  's',
  'e',
  'b-0',
  'b-2',
  't-0',
  't-2',
  'l-0',
  'l-2',
  'r-0',
  'r-2',
  'x-0',
  'y-0',
  'solid',
  'dashed',
  'dotted',
  'double',
  'hidden',
  'none',
  'collapse',
  'separate',
]);

const BG_UTILITIES = new Set(['none', 'fixed', 'local', 'scroll']);
const RING_UTILITIES = new Set(['0', '1', '2', '4', '8', 'inset']);
const OUTLINE_UTILITIES = new Set([
  'none',
  '0',
  '1',
  '2',
  '4',
  '8',
  'dashed',
  'dotted',
  'double',
  'offset-0',
  'offset-1',
  'offset-2',
  'offset-4',
]);
const SVG_UTILITIES = new Set(['none', '0', '1', '2']);

function collectTokenNames(css: string, prefix: 'color' | 'text'): Set<string> {
  const names = new Set<string>();
  const re = new RegExp(`--${prefix}-([a-z0-9-]+)\\s*:`, 'g');
  let m: RegExpExecArray | null;
  while ((m = re.exec(css)) !== null) {
    names.add(m[1]);
  }
  return names;
}

function collectTsxFiles(fs: FsLike, dirUrl: URL, relDir: string): { path: string; url: URL }[] {
  const results: { path: string; url: URL }[] = [];
  for (const entry of fs.readdirSync(dirUrl, { withFileTypes: true })) {
    const relPath = relDir ? `${relDir}/${entry.name}` : entry.name;
    if (entry.isDirectory()) {
      const subUrl = new URL(`${entry.name}/`, dirUrl);
      results.push(...collectTsxFiles(fs, subUrl, relPath));
    } else if (entry.name.endsWith('.tsx')) {
      results.push({ path: `src/${relPath}`, url: new URL(entry.name, dirUrl) });
    }
  }
  return results;
}

function stripLineComments(line: string, inBlockComment: { value: boolean }): string {
  let out = '';
  let i = 0;
  while (i < line.length) {
    if (inBlockComment.value) {
      const end = line.indexOf('*/', i);
      if (end === -1) {
        return out;
      }
      inBlockComment.value = false;
      i = end + 2;
      continue;
    }
    if (line[i] === '/' && line[i + 1] === '*') {
      inBlockComment.value = true;
      i += 2;
      continue;
    }
    if (
      line[i] === '/' &&
      line[i + 1] === '/' &&
      (i === 0 || /\s/.test(line[i - 1]))
    ) {
      break;
    }
    out += line[i];
    i++;
  }
  return out;
}

function isValidClass(
  prefix: string,
  suffix: string,
  colorTokens: Set<string>,
  textTokens: Set<string>
): boolean {
  if (colorTokens.has(suffix) || BUILTIN_COLORS.has(suffix)) {
    return true;
  }

  switch (prefix) {
    case 'text':
      return textTokens.has(suffix) || TEXT_UTILITIES.has(suffix);
    case 'border': {
      if (BORDER_UTILITIES.has(suffix)) {
        return true;
      }
      const sideMatch = /^(?:t|r|b|l|x|y|s|e)-([a-z0-9-]+)$/.exec(suffix);
      if (sideMatch) {
        const inner = sideMatch[1];
        return colorTokens.has(inner) || BUILTIN_COLORS.has(inner);
      }
      return false;
    }
    case 'bg':
      return BG_UTILITIES.has(suffix);
    case 'ring':
      return RING_UTILITIES.has(suffix);
    case 'outline':
      return OUTLINE_UTILITIES.has(suffix);
    case 'fill':
    case 'stroke':
      return SVG_UTILITIES.has(suffix);
    default:
      return false;
  }
}

describe('Design token CSS classes guard', () => {
  it('ensures every color utility class in .tsx files maps to a real token or Tailwind built-in', async () => {
    const fsModuleId = 'node:fs';
    const fs = (await import(/* @vite-ignore */ fsModuleId)) as FsLike;

    const srcRootUrl = new URL('../', import.meta.url);
    const tokensUrl = new URL('styles/tokens.css', srcRootUrl);
    const tokensCss = fs.readFileSync(tokensUrl, 'utf8');

    const colorTokens = collectTokenNames(tokensCss, 'color');
    const textTokens = collectTokenNames(tokensCss, 'text');

    expect(colorTokens.size).toBeGreaterThan(10);
    expect(textTokens.size).toBeGreaterThan(3);

    const tsxFiles = collectTsxFiles(fs, srcRootUrl, '');
    expect(tsxFiles.length).toBeGreaterThan(10);
    expect(tsxFiles.some((f) => f.path === 'src/screens/settings/SettingsScreen.tsx')).toBe(true);

    const failures: string[] = [];
    const tokenRe =
      /(?:^|[\s"'`:])(?:[a-z0-9-]+:)*(bg|text|border|ring|outline|fill|stroke|from|to)-([a-z0-9-]+)(?:\/[0-9]{1,3})?(?=$|[\s"'`}])/g;

    for (const file of tsxFiles) {
      const source = fs.readFileSync(file.url, 'utf8');
      const lines = source.split(/\r?\n/);
      const inBlockComment = { value: false };
      for (let idx = 0; idx < lines.length; idx++) {
        const cleanLine = stripLineComments(lines[idx], inBlockComment);
        tokenRe.lastIndex = 0;
        let match: RegExpExecArray | null;
        while ((match = tokenRe.exec(cleanLine)) !== null) {
          const prefix = match[1];
          const suffix = match[2];
          if (!isValidClass(prefix, suffix, colorTokens, textTokens)) {
            failures.push(`${file.path}:${idx + 1} ${prefix}-${suffix}`);
          }
        }
      }
    }

    expect(failures, `Unknown token classes found:\n${failures.join('\n')}`).toEqual([]);
  });
});
