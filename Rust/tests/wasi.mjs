// Run trusted WASI programs with a fresh temporary directory.
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { WASI } from 'node:wasi';

const args = process.argv.slice(2);
if (!args.length) {
  console.error('usage: node wasi.mjs APP.wasm [ARGS...]');
  process.exit(2);
}
const tmp = mkdtempSync(join(tmpdir(), 'lil-wasi-'));
try {
  const wasi = new WASI({
    version: 'preview1',
    args,
    env: { TMPDIR: '/tmp' },
    preopens: { '/tmp': tmp },
    returnOnExit: true,
  });
  const { instance } = await WebAssembly.instantiate(readFileSync(args[0]), wasi.getImportObject());
  process.exitCode = wasi.start(instance);
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
