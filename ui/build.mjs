import { build } from 'esbuild'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
await mkdir('dist', { recursive: true })
const result = await build({
  entryPoints: ['src/main.tsx'],
  bundle: true,
  write: false,
  outdir: 'dist',
  minify: true,
  target: ['chrome110', 'safari16'],
  loader: { '.woff2': 'dataurl' },
  define: { 'process.env.NODE_ENV': '"production"' },
})
const [js, css] = ['.js', '.css'].map(
  (ext) => result.outputFiles.find((item) => item.path.endsWith(ext)).text,
)
const licenses = await Promise.all(
  [
    'react',
    'react-dom',
    'scheduler',
    'lucide-react',
    '@fontsource-variable/inter',
    '@fontsource/ibm-plex-mono',
  ].map(async (name) => {
    const base = 'node_modules/' + name + '/LICENSE'
    return name + '\n' + (await readFile(base, 'utf8').catch(() => readFile(base + '.md', 'utf8')))
  }),
)
const notices = licenses.join('\n\n')
const header =
  '<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Formation · Desktop preview</title>'
const body = '</head><body><div id="root"></div>'
const tail = '</body></html>'
await writeFile(
  'dist/index.html',
  header + '<link rel="stylesheet" href="app.css">' + body + '<script src="app.js"></script>' + tail,
)
await writeFile('dist/app.css', css)
await writeFile('dist/app.js', js)
await writeFile('dist/NOTICES.txt', licenses.join('\n\n'))
// A standalone local preview needs no dev server or platform bridge.
await writeFile(
  'dist/Formation.html',
  header +
    '<style>' +
    css +
    '</style>' +
    body +
    '<script>' +
    js.replace(/<\/script/gi, '<\\/script') +
    '</script><script type="text/plain" id="notices">' +
    notices +
    '</script>' +
    tail,
)
