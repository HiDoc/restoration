import { createServer } from 'node:http'
import { createReadStream, existsSync, statSync } from 'node:fs'
import { dirname, extname, resolve, sep } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../dist/bevy-web')
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.wasm': 'application/wasm', '.json': 'application/json' }
if (!existsSync(resolve(root, 'index.html'))) {
  console.error('Build the browser game first: npm run build:bevy:web')
  process.exit(1)
}

createServer((request, response) => {
  let pathname
  try { pathname = decodeURIComponent(new URL(request.url || '/', 'http://localhost').pathname) } catch {
    response.writeHead(400).end('Invalid URL')
    return
  }
  const file = resolve(root, `.${pathname === '/' ? '/index.html' : pathname}`)
  if (!file.startsWith(root + sep) || !existsSync(file) || !statSync(file).isFile()) {
    response.writeHead(404).end('Not found')
    return
  }
  response.writeHead(200, { 'Content-Type': types[extname(file)] || 'application/octet-stream', 'Cache-Control': 'no-store' })
  createReadStream(file).on('error', () => response.destroy()).pipe(response)
}).on('error', error => {
  console.error(`Could not start the EcoSim preview on 127.0.0.1:3001: ${error.message}`)
  process.exitCode = 1
}).listen(3001, '127.0.0.1', () => {
  console.log('EcoSim Bevy browser preview: http://127.0.0.1:3001')
})
