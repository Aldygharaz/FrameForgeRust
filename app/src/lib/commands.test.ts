import { describe, expect, it } from 'vitest';
import rust from '../../src-tauri/src/commands.rs?raw';
import ts from './tauri.ts?raw';

const camel = (s: string) => s.replace(/_(\w)/g, (_, c: string) => c.toUpperCase());

/** Argument names each Rust command expects from the webview. */
const expected = Object.fromEntries(
  [...rust.matchAll(/#\[tauri::command\]\s*pub async fn (\w+)\(([\s\S]*?)\)\s*->/g)].map(
    ([, name, params]) => [
      name,
      [...params.matchAll(/(\w+)\s*:(?!:)\s*([^,\n]+)/g)]
        .filter(([, , type]) => !/AppHandle|State</.test(type))
        .map(([, arg]) => camel(arg))
        .sort(),
    ]
  )
);

describe('tauri.ts matches commands.rs', () => {
  const calls = [...ts.matchAll(/invoke<[^(]*\('(\w+)'(?:,\s*\{([^}]*)\})?\)/g)];

  it('finds the commands', () => {
    expect(calls.length).toBeGreaterThan(30);
  });

  it.each(calls.map(([, name, args]) => [name, args ?? '']))('%s', (name, args) => {
    const sent = args
      .split(',')
      .map((a) => a.split(':')[0].trim())
      .filter(Boolean)
      .sort();
    expect(sent).toEqual(expected[name]);
  });
});
