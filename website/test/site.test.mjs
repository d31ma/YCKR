import { test } from 'node:test'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { existsSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const WEBSITE = fileURLToPath(new URL('..', import.meta.url))
const OUTPUT = path.join(WEBSITE, 'dist/web')
const CLIENT = path.join(WEBSITE, 'client')
const ROUTES = { home: 'index.html', install: 'install/index.html', commands: 'commands/index.html', config: 'config/index.html', howItFits: 'how-it-fits/index.html', download: 'download/index.html' }
const PATHS = ['/', '/install', '/commands', '/config', '/how-it-fits', '/download']
const TITLES = { home: 'YCKR, one command for every tool', install: 'Install | YCKR', commands: 'Commands | YCKR', config: 'Config | YCKR', howItFits: 'How it fits | YCKR', download: 'Download | YCKR' }
const REPOSITORY = 'https://github.com/d31ma/YCKR'
const FAMILY_HOSTS = ['https://kw.yckr.dev', 'https://k.yckr.dev', 'https://b.yckr.dev']
const RETIRED_SHARED_NAME = ['d', 'yckr'].join('')
const RETIRED_NAMES = new RegExp(`\\b(tachyon|tac|yon|ty|fylo|${RETIRED_SHARED_NAME})\\b`, 'i')

const PIN = JSON.parse(readFileSync(path.join(WEBSITE, 'kwyckr-pin.json'), 'utf8'))

assert.ok(existsSync(OUTPUT), `Build the site first, with the kwyckr binary of KWYCKR commit ${PIN.commit}: npm run build -- --kwyckr <path to that binary>`)

const json = (file) => JSON.parse(readFileSync(path.join(CLIENT, file), 'utf8'))
const page = (route) => readFileSync(path.join(OUTPUT, route), 'utf8')
const plan = (route) => JSON.parse(page(route).match(/<script id="tachyon-view"[^>]*>([\s\S]*?)<\/script>/)[1])
const DATA = { data: Object.fromEntries(['navigation', 'examples', 'family', 'site'].map((name) => [name, JSON.parse(readFileSync(path.join(CLIENT, `shared/data/${name}.json`), 'utf8'))])) }
const resolve = (expression) => {
  if (expression?.k === 'id') return DATA[expression.n]
  if (expression?.k === 'get') return resolve(expression.o)?.[expression.p]
  return undefined
}
const reads = (route, name) => JSON.stringify(plan(route)).includes(`{"k":"get","o":{"k":"id","n":"data"},"p":"navigation"},"p":"${name}"}`)
const collect = (node, found) => {
  if (Array.isArray(node)) node.forEach((child) => collect(child, found))
  if (node === null || typeof node !== 'object') return found
  if (node.k === 'text') found.text.push(...node.parts.map((part) => part.value ?? resolve(part.expression) ?? ''))
  for (const attribute of node.attributes ?? []) found.attributes.push(attribute)
  Object.values(node).forEach((child) => collect(child, found))
  return found
}
const strings = (route) => collect(plan(route).nodes, { text: [], attributes: [] })
const visible = (route) => strings(route).text.join('')
const hrefs = (route) => strings(route).attributes.filter((attribute) => attribute.name === 'href').map((attribute) => attribute.value)
const shipped = (file) => JSON.parse(readFileSync(path.join(OUTPUT, file), 'utf8'))
const family = json('shared/data/family.json')

test('the build writes the six pages', () => {
  for (const route of Object.values(ROUTES)) assert.ok(existsSync(path.join(OUTPUT, route)), route)
})

test('the home page makes the one-command promise', () => {
  assert.match(visible(ROUTES.home), /One command for every tool\./)
})

for (const [name, route] of Object.entries(ROUTES)) {
  test(`the ${name} page has its title`, () => {
    assert.ok(page(route).includes(`<title>${TITLES[name]}</title>`), route)
  })
}

test('the old routes are gone', () => {
  for (const route of ['tools/index.html', 'command-line/index.html']) assert.ok(!existsSync(path.join(OUTPUT, route)), route)
})

test('the install line is marked Planned wherever it appears', () => {
  for (const route of [ROUTES.home, ROUTES.install]) {
    assert.ok(visible(route).includes('install.sh | sh'), route)
    assert.ok(visible(route).includes('Planned'), route)
  }
  assert.ok(visible(ROUTES.download).includes('Planned'))
})

test('the commands page shows the exact usage text and version', () => {
  const text = visible(ROUTES.commands)
  assert.ok(text.includes('usage: yckr --kw|--k|--b|--h [--<flag>-version <version>] [--quiet] [--start-limit <seconds>] <args…>'))
  assert.ok(text.includes('yckr --kw|--k|--b|--h --<flag>-path <file> [--quiet] [--start-limit <seconds>] <args…>   (a local build; never downloads)'))
  assert.ok(text.includes('yckr doctor [root] [flags]'))
  assert.ok(text.includes('yckr 0.1.0'))
})

test('the status lines match the forms in status_lines.rs', () => {
  const text = visible(ROUTES.commands)
  for (const line of ['exited (exit <code>), retry in 0.5 s', 'exited (exit <code>) 5 times within 60 s; giving up', 'did not stop within 11 s; it was killed', 'linked to kyckr <version> at <address>', 'is not answering status', 'answers status again', 'closed its control link', 'lost its backend']) {
    assert.ok(text.includes(line), line)
  }
})

test('the error code prefixes are on the how it fits page', () => {
  for (const prefix of ['KW', 'KY', 'YC', 'BY']) assert.ok(visible(ROUTES.howItFits).includes(prefix), prefix)
})

test('the download page lists all six release files with their checksums', () => {
  for (const file of ['yckr-macos-arm64', 'yckr-macos-x64', 'yckr-linux-x64', 'yckr-linux-arm64', 'yckr-windows-x64.exe', 'yckr-windows-arm64.exe']) {
    assert.ok(visible(ROUTES.download).includes(`${file}.sha256`), file)
  }
})

test('the config page names every config key', () => {
  for (const key of ['launcher.releaseBase', 'launcher.engineCacheDir', 'cache.dir', 'cache.probeDir', 'handlers.compileSeconds']) assert.ok(visible(ROUTES.config).includes(key), key)
})

test('the phone menu and the guide menu are closed by default', () => {
  for (const route of Object.values(ROUTES)) assert.doesNotMatch(page(route), /<details[^>]*\bopen\b/, route)
  assert.doesNotMatch(readFileSync(path.join(CLIENT, 'components/site/header/tac.html'), 'utf8'), /<details[^>]*open/)
  assert.doesNotMatch(readFileSync(path.join(CLIENT, 'components/site/guide/tac.html'), 'utf8'), /<details[^>]*open/)
})

test('headings never skip a level', () => {
  for (const route of Object.values(ROUTES)) {
    const levels = [...JSON.stringify(plan(route)).matchAll(/"tag":"h([1-6])"/g)].map((match) => Number(match[1]))
    assert.equal(levels.filter((level) => level === 1).length, 1, route)
    levels.reduce((before, level) => { assert.ok(level <= before + 1, `${route} h${before} to h${level}`); return level }, 1)
  }
})

test('the built site ships the product and family data it renders', () => {
  for (const name of ['navigation', 'examples', 'family', 'site']) assert.deepEqual(shipped(`shared/data/${name}.json`), json(`shared/data/${name}.json`), name)
  assert.equal(json('shared/data/site.json').id, 'yckr')
})

test('the repository link appears on every page', () => {
  for (const route of Object.values(ROUTES)) assert.ok(hrefs(route).includes(REPOSITORY), route)
})

test('the home page shows the family strip and every page has it in the footer', () => {
  assert.ok(JSON.stringify(plan(ROUTES.home)).includes('"name":"site-family"'))
  for (const route of Object.values(ROUTES)) assert.ok(visible(route).includes('(this site)'), route)
})

test('the family data has the shared title and names no company', () => {
  assert.equal(family.title, 'One family of tools')
  assert.ok(!('company' in family))
})

test('the footer says the site is part of one family of tools', () => {
  for (const route of Object.values(ROUTES)) assert.ok(visible(route).includes('Part of one family of tools.'), route)
})

test('the family data uses the yckr.dev names', () => {
  assert.deepEqual(family.tools.map((tool) => tool.href), [...FAMILY_HOSTS, 'https://yckr.dev'])
})

test('the main navigation and the guide link every page', () => {
  assert.deepEqual(DATA.data.navigation.main.map((link) => link.href), PATHS)
  assert.deepEqual(DATA.data.navigation.guide.map((link) => link.href), PATHS.slice(1))
  for (const route of Object.values(ROUTES)) assert.ok(reads(route, 'main'), route)
  for (const route of Object.values(ROUTES).slice(1)) assert.ok(reads(route, 'guide'), route)
})

test('no visible text names a retired product or command', () => {
  for (const route of Object.values(ROUTES)) assert.doesNotMatch(visible(route), RETIRED_NAMES, route)
})

test('no page or data names a host under del.ma', () => {
  for (const route of Object.values(ROUTES)) assert.doesNotMatch(page(route), /del\.ma/, route)
  assert.doesNotMatch(JSON.stringify(family), /del\.ma/)
})

test('every yckr command on the commands page is a real form', () => {
  const lines = strings(ROUTES.commands).text.flatMap((text) => text.split('\n')).map((line) => line.trim())
  const commands = lines.filter((line) => line.startsWith('yckr --') || line.startsWith('yckr doctor'))
  assert.ok(commands.length > 0)
  for (const command of commands) assert.match(command, /^yckr (--(kw|k|b|h)(\|--(kw|k|b|h))* |--version$|doctor)/, command)
})

test('every DuVay asset matches the sha256 pinned in PROVENANCE.json and the manifest', () => {
  const provenance = json('shared/assets/duvay/PROVENANCE.json')
  const manifest = json('manifest.json').tac
  const sources = { ...manifest.scriptSources, ...manifest.styleSources }
  for (const [asset, pin] of Object.entries(provenance.assets)) {
    const bytes = readFileSync(path.join(CLIENT, asset))
    assert.equal(createHash('sha256').update(bytes).digest('hex'), pin.sha256, asset)
    assert.equal(sources[asset].sha256, pin.sha256, `manifest ${asset}`)
  }
})

test('the kwyckr tool is pinned to a full KWYCKR develop commit', () => {
  assert.equal(PIN.branch, 'develop')
  assert.match(PIN.commit, /^[0-9a-f]{40}$/)
})

test('DuVay is pinned to a full develop commit', () => {
  assert.match(json('shared/assets/duvay/PROVENANCE.json').build.commit, /^[0-9a-f]{40}$/)
})

const LIGHT = { surface: '#f8faf9', white: '#ffffff' }
const DARK = { surface: '#07090d', onPrimary: '#0b1530' }

const accent = () => {
  const css = readFileSync(path.join(CLIENT, 'components/site/layout/tac.css'), 'utf8')
  const block = css.match(/\[data-site="yckr"\] \{([^}]*)\}/)[1]
  const pair = (name) => block.match(new RegExp(`--${name}: light-dark\\((#[0-9a-f]{6}), (#[0-9a-f]{6})\\)`)).slice(1)
  return { primary: pair('w-primary'), onPrimary: pair('w-on-primary'), from: pair('site-from'), to: pair('site-to') }
}

const channel = (pair) => {
  const value = parseInt(pair, 16) / 255
  return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4
}
const luminance = (hex) => {
  const [red, green, blue] = [1, 3, 5].map((offset) => channel(hex.slice(offset, offset + 2)))
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue
}
const contrast = (first, second) => {
  const [high, low] = [luminance(first), luminance(second)].sort((a, b) => b - a)
  return (high + 0.05) / (low + 0.05)
}

test('the blue accent is the approved one', () => {
  assert.deepEqual(accent(), {
    primary: ['#1e40af', '#93c5fd'],
    onPrimary: ['#ffffff', '#0b1530'],
    from: ['#1d4ed8', '#60a5fa'],
    to: ['#4338ca', '#818cf8'],
  })
})

test('the blue accent meets WCAG AA in the light theme', () => {
  const tokens = accent()
  for (const background of Object.values(LIGHT)) assert.ok(contrast(tokens.primary[0], background) >= 4.5, background)
  assert.ok(contrast(tokens.onPrimary[0], tokens.primary[0]) >= 4.5)
  for (const stop of [tokens.from[0], tokens.to[0]]) assert.ok(contrast(stop, LIGHT.surface) >= 4.5, stop)
})

test('the blue accent meets WCAG AA in the dark theme', () => {
  const tokens = accent()
  for (const background of Object.values(DARK)) assert.ok(contrast(tokens.primary[1], background) >= 4.5, background)
  assert.ok(contrast(tokens.onPrimary[1], tokens.primary[1]) >= 4.5)
  for (const stop of [tokens.from[1], tokens.to[1]]) assert.ok(contrast(stop, DARK.surface) >= 4.5, stop)
})

test('every manifest icon and the social image exist in the built site', () => {
  const manifest = json('manifest.json')
  const files = [...manifest.icons.map((icon) => icon.src), manifest.tac.metadata.defaults.image]
  for (const file of files) assert.ok(existsSync(path.join(OUTPUT, file)), file)
})

test('every page links the YCKR favicon and the social image', () => {
  for (const route of Object.values(ROUTES)) {
    assert.ok(page(route).includes('<link rel="icon" href="/shared/assets/favicon.svg"'), route)
    assert.ok(page(route).includes('content="https://yckr.dev/shared/assets/social.png"'), route)
  }
})

test('the header shows the YCKR mark', () => {
  assert.ok(hrefs(ROUTES.home).includes('/'))
  assert.match(JSON.stringify(plan(ROUTES.home)), /"name":"src","value":"\/shared\/assets\/yckr-mark\.svg"/)
})

test('the family strip is the vy-family-strip SDK component and its styles ship', () => {
  assert.match(readFileSync(path.join(CLIENT, 'components/site/family/tac.html'), 'utf8'), /<vy-family-strip /)
  assert.ok(json('manifest.json').tac.styles.includes('/shared/assets/duvay/vy-components.css'))
  assert.ok(existsSync(path.join(OUTPUT, 'shared/assets/duvay/vy-components.css')))
})
