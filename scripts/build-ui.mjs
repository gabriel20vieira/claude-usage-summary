// Turns tokens-claude.html into the offline UI of the desktop app (build/ui):
// Tailwind compiled to a CSS file, fonts and script served locally, no CDN.
import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const tmp = join(root, 'build', 'tmp');
const out = join(root, 'build', 'ui');
for (const d of [tmp, out]) { rmSync(d, { recursive: true, force: true }); mkdirSync(d, { recursive: true }); }

const page = join(root, 'tokens-claude.html');
let html = readFileSync(page, 'utf8').replace(/\r\n/g, '\n');

// replaces the only match of `re` in the page and returns its first group
function take(re, replacement = '') {
  const all = [...html.matchAll(new RegExp(re.source, 'g'))];
  if (all.length !== 1) throw new Error(`expected 1 match, found ${all.length}: ${re}`);
  html = html.replace(all[0][0], () => replacement);
  return all[0][1];
}

const config = take(/<script>\n(tailwind\.config = [\s\S]*?)<\/script>\n/);
const css = take(/<style type="text\/tailwindcss">\n([\s\S]*?)<\/style>\n/, '<link rel="stylesheet" href="app.css">\n');
const js = take(/<script>\n(\(\(\) => \{\n'use strict';[\s\S]*?)<\/script>\n/, '<script src="app.js"></script>\n');
take(/(<script src="https:\/\/cdn\.tailwindcss\.com[^\n]*\n)/);
take(/((?:<link [^\n]*fonts\.(?:googleapis|gstatic)\.com[^\n]*\n)+)/);
if (/<script>|https?:\/\//.test(html)) throw new Error('inline script or remote address left in the page');

const sandbox = { tailwind: {} };
vm.runInNewContext(config, sandbox);
writeFileSync(join(tmp, 'tailwind.config.cjs'), 'module.exports = ' + JSON.stringify({ ...sandbox.tailwind.config, content: [page] }));

const fonts = [
  ['Bricolage Grotesque', '200 800', 'bricolage-grotesque', 'bricolage-grotesque-latin-opsz-normal.woff2'],
  ['Instrument Sans', '400 700', 'instrument-sans', 'instrument-sans-latin-wght-normal.woff2'],
].map(([family, weight, pkg, file]) => {
  cpSync(join(root, 'node_modules', '@fontsource-variable', pkg, 'files', file), join(out, file));
  return `@font-face { font-family: '${family}'; font-weight: ${weight}; font-display: swap; src: url('${file}') format('woff2'); }`;
}).join('\n');
writeFileSync(join(tmp, 'in.css'), `@tailwind base;\n@tailwind components;\n@tailwind utilities;\n${fonts}\n${css}`);
execFileSync(process.execPath, [join(root, 'node_modules', 'tailwindcss', 'lib', 'cli.js'),
  '-c', join(tmp, 'tailwind.config.cjs'), '-i', join(tmp, 'in.css'), '-o', join(out, 'app.css'), '--minify'], { stdio: 'inherit' });

writeFileSync(join(out, 'app.js'), js);
writeFileSync(join(out, 'index.html'), html);
rmSync(tmp, { recursive: true, force: true });
console.log('UI ready in build/ui');
