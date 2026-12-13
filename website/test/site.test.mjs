import { test } from 'node:test'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { existsSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const WEBSITE = fileURLToPath(new URL('..', import.meta.url))
const OUTPUT = path.join(WEBSITE, 'dist/web')
const CLIENT = path.join(WEBSITE, 'client')
const ROUTES = { home: 'index.html', tools: 'tools/index.html', commandLine: 'command-line/index.html' }
const REPOSITORY = 'https://github.com/d31ma/YCKR'
const FAMILY_HOSTS = ['https://kw.yckr.dev', 'https://k.yckr.dev', 'https://b.yckr.dev']

assert.ok(existsSync(OUTPUT), 'Build the site first: npm run build -- --kwyckr <path to kwyckr>')

const json = (file) => JSON.parse(readFileSync(path.join(CLIENT, file), 'utf8'))
const page = (route) => readFileSync(path.join(OUTPUT, route), 'utf8')
const plan = (route) => JSON.parse(page(route).match(/<script id="tachyon-view"[^>]*>([\s\S]*?)<\/script>/)[1])
const collect = (node, found) => {
  if (Array.isArray(node)) node.forEach((child) => collect(child, found))
  if (node === null || typeof node !== 'object') return found
  if (node.k === 'text') found.text.push(...node.parts.map((part) => part.value ?? ''))
  for (const attribute of node.attributes ?? []) found.attributes.push(attribute)
  Object.values(node).forEach((child) => collect(child, found))
  return found
}
const strings = (route) => collect(plan(route).nodes, { text: [], attributes: [] })
const visible = (route) => strings(route).text.join('')
const hrefs = (route) => strings(route).attributes.filter((attribute) => attribute.name === 'href').map((attribute) => attribute.value)
const shipped = (file) => JSON.parse(readFileSync(path.join(OUTPUT, file), 'utf8'))
const products = json('shared/data/products.json')
const family = json('shared/data/family.json')

test('the build writes the three pages', () => {
  for (const route of Object.values(ROUTES)) assert.ok(existsSync(path.join(OUTPUT, route)), route)
})

test('the home page says YCKR is the hub for all Vyckr tools', () => {
  assert.match(visible(ROUTES.home), /YCKR is the hub for all Vyckr tools\./)
})

test('the built site ships the product and family data it renders', () => {
  for (const name of ['products', 'family', 'site']) assert.deepEqual(shipped(`shared/data/${name}.json`), json(`shared/data/${name}.json`), name)
  assert.equal(json('shared/data/site.json').id, 'yckr')
})

test('every product links to its repository over https', () => {
  for (const product of products) assert.match(product.url, /^https:\/\/github\.com\/d31ma\//, product.name)
})

test('the repository link appears on every page', () => {
  for (const route of Object.values(ROUTES)) assert.ok(hrefs(route).includes(REPOSITORY), route)
})

test('the home page shows the family strip and every page has it in the footer', () => {
  assert.ok(JSON.stringify(plan(ROUTES.home)).includes('"name":"site-family"'))
  for (const route of Object.values(ROUTES)) assert.ok(visible(route).includes('(this site)'), route)
})

test('the family data uses the yckr.dev names', () => {
  assert.deepEqual(family.tools.map((tool) => tool.href), [...FAMILY_HOSTS, 'https://yckr.dev'])
})

test('the main navigation links every page', () => {
  for (const route of Object.values(ROUTES)) {
    for (const target of ['/', '/tools', '/command-line']) assert.ok(hrefs(route).includes(target), `${route} ${target}`)
  }
})

test('no visible text names a retired product or command', () => {
  for (const route of Object.values(ROUTES)) assert.doesNotMatch(visible(route), /\b(tachyon|tac|yon|ty|fylo|dyckr)\b/i, route)
})

test('no page or data names a host under del.ma', () => {
  for (const route of Object.values(ROUTES)) assert.doesNotMatch(page(route), /del\.ma/, route)
  assert.doesNotMatch(JSON.stringify([products, family]), /del\.ma/)
})

test('every yckr command on the command line page starts with --kw, --k or --b', () => {
  const lines = visible(ROUTES.commandLine).split('\n').map((line) => line.trim())
  const commands = lines.filter((line) => line.startsWith('yckr --') || line.startsWith('yckr '))
  assert.ok(commands.length > 0)
  for (const command of commands) assert.match(command, /^yckr --(kw|k|b) /, command)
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
  const pin = JSON.parse(readFileSync(path.join(WEBSITE, 'kwyckr-pin.json'), 'utf8'))
  assert.equal(pin.branch, 'develop')
  assert.match(pin.commit, /^[0-9a-f]{40}$/)
})

test('DuVay is pinned to a full develop commit', () => {
  assert.match(json('shared/assets/duvay/PROVENANCE.json').build.commit, /^[0-9a-f]{40}$/)
})

const LIGHT = { surface: '#f8faf9', white: '#ffffff' }
const DARK = { surface: '#07090d', onPrimary: '#0b1a33' }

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
    onPrimary: ['#ffffff', '#0b1a33'],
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
