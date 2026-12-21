import { execFileSync } from 'node:child_process'
import { existsSync, mkdtempSync, readFileSync, statSync, watch } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { extname, join, relative, resolve, isAbsolute } from 'node:path'

const root = mkdtempSync(join(tmpdir(), 'noctrinth-'))
const build = 'scripts/build-changelog-site.mjs'
const clients = new Set()
const types = {
	'.html': 'text/html; charset=utf-8',
	'.xml': 'application/xml',
	'.json': 'application/json',
	'.txt': 'text/plain',
	'.png': 'image/png',
	'.webp': 'image/webp',
	'.jpg': 'image/jpeg',
	'.svg': 'image/svg+xml',
	'.gif': 'image/gif',
}

function rebuild() {
	execFileSync(process.execPath, [build, root], { stdio: 'inherit' })
	for (const client of clients) client.write('data: reload\n\n')
}

rebuild()
let timer
for (const source of [
	build, 'scripts/lib', 'news', '.github/assets', 'apps/app/icons/noctrinth.svg',
	'apps/app-frontend/src/changelog/screenshots', 'apps/app-frontend/src/helpers/noctrinth-changelog.ts',
	'apps/app-frontend/src/helpers/modrinth-changelog-ru.ts', 'packages/blog/changelog.ts',
]) {
	if (!existsSync(source)) continue
	watch(source, { recursive: statSync(source).isDirectory() }, () => {
		clearTimeout(timer)
		timer = setTimeout(() => {
			try {
				rebuild()
			} catch {
				console.error('Build failed. Waiting for changes…')
			}
		}, 150)
	})
}

const server = createServer((req, res) => {
	try {
		const path = decodeURIComponent(new URL(req.url, 'http://localhost').pathname)
		if (path === '/__reload') {
			res.writeHead(200, { 'Content-Type': 'text/event-stream', 'Cache-Control': 'no-store' })
			res.flushHeaders()
			clients.add(res)
			res.on('close', () => clients.delete(res))
			return
		}
		const file = resolve(root, '.' + path, path.endsWith('/') ? 'index.html' : '')
		const local = relative(root, file)
		if (local.startsWith('..') || isAbsolute(local)) throw new Error()
		if (!extname(file)) {
			res.writeHead(308, { Location: './' + encodeURIComponent(path.split('/').pop()) + '/' }).end()
			return
		}
		const data = readFileSync(file)
		res.writeHead(200, { 'Content-Type': types[extname(file)] ?? 'application/octet-stream', 'Cache-Control': 'no-store' })
		if (extname(file) === '.html') {
			res.end(data.toString().replace('</body>', '<script>new EventSource("/__reload").onmessage = () => location.reload()</script></body>'))
		} else res.end(data)
	} catch {
		res.writeHead(404).end('Not found')
	}
})

let port = Number(process.env.PORT) || 4173
server.on('error', (error) => {
	if (error.code === 'EADDRINUSE') {
		port += 1
		server.listen(port, '127.0.0.1')
		return
	}
	throw error
})
server.listen(port, '127.0.0.1', () => console.log(`http://127.0.0.1:${port}/`))
