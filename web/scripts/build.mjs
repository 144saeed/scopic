    import * as esbuild from 'esbuild';
    import { mkdirSync } from 'node:fs';
    import { dirname, resolve } from 'node:path';
    import { fileURLToPath } from 'node:url';

    const here = dirname(fileURLToPath(import.meta.url));
    const webRoot = resolve(here, '..');
    const distDir = resolve(webRoot, 'dist');
    mkdirSync(distDir, { recursive: true });

    await esbuild.build({
      entryPoints: [resolve(webRoot, 'src/main.ts')],
      bundle: true,
      minify: true,
      format: 'iife',
      target: ['es2022'],
      outfile: resolve(distDir, 'app.js'),
    });

    await esbuild.build({
      entryPoints: [resolve(webRoot, 'src/styles/main.css')],
      bundle: true,
      minify: true,
      outfile: resolve(distDir, 'app.css'),
    });

    console.log('[OK] Built web/dist/app.js and web/dist/app.css');
    