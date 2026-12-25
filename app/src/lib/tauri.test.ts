import { describe, expect, it, vi } from 'vitest';

const invoke = vi.fn().mockResolvedValue(undefined);
vi.mock('@tauri-apps/api/core', () => ({ invoke, convertFileSrc: (p: string) => p }));

describe('command arguments', () => {
  it('sends the names the Rust commands expect', async () => {
    const { api } = await import('./tauri');
    await api.removeFile('f1');
    expect(invoke).toHaveBeenCalledWith('remove_file', { fileId: 'f1' });
  });
});

describe('store', () => {
  it('drops cached reports when new results arrive for a file', async () => {
    const { useStore } = await import('../store');
    const report = {} as never;
    useStore.setState({ compat: { 'a:yt': report, 'b:yt': report } });
    useStore.getState().setCompatAll('a', []);
    expect(Object.keys(useStore.getState().compat)).toEqual(['b:yt']);
  });
});
