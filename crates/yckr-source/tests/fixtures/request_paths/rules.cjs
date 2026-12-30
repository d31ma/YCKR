const { readFileSync } = require('node:fs')

class Configuration {
  static configure() {
    return { authorize: () => true, http: { server: { exchange: (command) => command.path } } }
  }
}

class Client {
  constructor(behaviors) { this.behaviors = behaviors }
  async read() { return {} }
}

class RequestPathRules {
  static httpExchange = { client: 'server', method: 'GET', path: '/{name}', pathVariables: { name: 0 }, generated: true }
  static async written(kind, text) {
    const behaviors = __tachyon_create_behaviors__([
      { type: Configuration, name: 'Configuration', configuration: true, methods: [] },
      { type: Client, name: 'Client', methods: [{ name: 'read', httpExchange: RequestPathRules.httpExchange }] },
    ], 'yon', 'a'.repeat(64))
    const context = await behaviors.create(Configuration, { partition: 'rules', signal: new AbortController().signal })
    try {
      return kind === 'path'
        ? await context.restClient('server').get(text).retrieve()
        : (await new Client(context).read(text)).slice(1)
    } catch (error) {
      if (error.code !== 'invalid') throw error
      return null
    } finally { context.dispose() }
  }
  static async check(line) {
    const [kind, hexadecimal, expected] = line.split('\t')
    const text = Buffer.from(hexadecimal, 'hex').toString('utf8')
    const written = await RequestPathRules.written(kind, text)
    const answer = written === null ? 'refused' : Buffer.from(written, 'utf8').toString('hex')
    if (answer !== expected) throw new Error(`${kind} ${JSON.stringify(text)}: ${written}`)
  }
  static async run() {
    const lines = readFileSync('table.txt', 'utf8').trimEnd().split('\n')
    for (const line of lines) await RequestPathRules.check(line)
    for (const text of ['\ud800', 'a\udc00b']) {
      if (await RequestPathRules.written('path', `/${text}`) !== null) throw new Error('path with half a character')
      if (await RequestPathRules.written('value', text) !== null) throw new Error('value with half a character')
    }
    console.log(`request path rules passed: ${lines.length}`)
  }
}

RequestPathRules.run()
