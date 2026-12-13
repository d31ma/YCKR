import { spawnSync } from 'node:child_process'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

export class SiteBuild {
  /** @type {string} */
  static WEBSITE = fileURLToPath(new URL('..', import.meta.url))
  /** @type {string} */
  static OUTPUT = 'dist/web'
  /** @type {string} */
  static TOOL_FLAG = '--kwyckr'
  /** @type {string} */
  static DEFAULT_TOOL = 'kwyckr'

  /** @param {string[]} argumentsList @returns {number} */
  static run(argumentsList) {
    const tool = SiteBuild.tool(argumentsList)
    const result = spawnSync(tool, ['bundle', '.', '--out-dir', SiteBuild.OUTPUT], { cwd: SiteBuild.WEBSITE, stdio: 'inherit' })
    return SiteBuild._exitCode(result)
  }

  /** @param {string[]} argumentsList @returns {string} */
  static tool(argumentsList) {
    const position = argumentsList.indexOf(SiteBuild.TOOL_FLAG)
    return SiteBuild._valueAfter(argumentsList, position)
  }

  /** @param {string[]} argumentsList @param {number} position @returns {string} */
  static _valueAfter(argumentsList, position) {
    if (position < 0) return SiteBuild.DEFAULT_TOOL
    return path.resolve(argumentsList[position + 1])
  }

  /** @param {import('node:child_process').SpawnSyncReturns<Buffer>} result @returns {number} */
  static _exitCode(result) {
    if (result.error) throw result.error
    return result.status ?? 1
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) process.exitCode = SiteBuild.run(process.argv.slice(2))
