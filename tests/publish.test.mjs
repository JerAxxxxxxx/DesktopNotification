import assert from 'node:assert/strict'
import test from 'node:test'
import { publish } from '../.github/scripts/publish.mjs'

const context = { repo: 'owner/app', tag: 'v0.10.0', sha: 'abc' }
const base = 'repos/owner/app'
const current = {
  id: 10, tag_name: context.tag, draft: false, prerelease: false,
  assets: ['Offwork-0.10.0-x64-portable.exe', 'SHA256SUMS.txt', 'LICENSE.txt', 'default.md']
    .map(name => ({ name, state: 'uploaded', size: 100 })),
}
const old = { ...current, id: 9, tag_name: 'v0.9.9' }

// Simulate only the GitHub CLI boundary. Unexpected writes must fail the test.
function run({ releases = [current, old], latest = current, sha = 'abc', fail = '' } = {}) {
  const writes = []
  const tags = ['v0.9.9', 'v0.8.1', 'v0.11.0', 'v0.7.0', 'v0.6.0', 'v1', 'demo', 'v0.9.0-rc1']
    .map(name => ({ name, commit: { sha: 'other' } }))
  tags.push({ name: context.tag, commit: { sha } })
  const execute = () => publish(context, (...args) => {
    const [cmd, path, ...flags] = args
    if (cmd === 'api' && flags.includes('--paginate') && flags.includes('--slurp')) {
      if (path === base + '/releases?per_page=100') return JSON.stringify([releases.slice(0, 1), releases.slice(1)])
      if (path === base + '/tags?per_page=100') return JSON.stringify([tags.slice(0, 1), tags.slice(1)])
    }
    if (cmd === 'api' && path === base + '/releases/latest') return JSON.stringify(latest)
    if (cmd === 'release' || (cmd === 'api' && flags.includes('DELETE'))) {
      writes.push(args.join(' '))
      if (path === fail) throw Error('GitHub error')
      return ''
    }
    throw Error('Unexpected request ' + args.join(' '))
  })
  return { execute, writes }
}

test('publish before pruning lower stable releases and orphan tags across pages', () => {
  const { execute, writes } = run({ releases: [
    old, { ...old, id: 7, tag_name: 'v0.7.0', draft: true }, { ...old, id: 6, tag_name: 'v0.6.0', prerelease: true },
  ] })
  execute()
  assert.match(writes[0], /^release create v0\.10\.0 .*--draft/)
  assert.match(writes[1], /^release upload v0\.10\.0 /)
  assert.match(writes[2], /^release edit v0\.10\.0 --draft=false/)
  assert.deepEqual(writes.slice(3), [
    'api repos/owner/app/releases/9 --method DELETE',
    'api repos/owner/app/git/refs/tags/v0.9.9 --method DELETE',
    'api repos/owner/app/git/refs/tags/v0.8.1 --method DELETE',
  ])
})

test('an older job cannot publish over a newer release', () => {
  const { execute, writes } = run({ releases: [old, { ...current, tag_name: 'v0.11.0' }] })
  execute()
  assert.deepEqual(writes, [])
})

test('no deletions on failed upload or publication', () => {
  for (const fail of ['upload', 'edit']) {
    const { execute, writes } = run({ releases: [old], fail })
    assert.throws(execute, /GitHub error/)
    assert.ok(writes.every(write => write.startsWith('release ')))
  }
})

test('a retry requires the published latest release, complete assets and matching tag commit', () => {
  for (const latest of [old, { ...current, draft: true }, { ...current, prerelease: true },
    { ...current, assets: current.assets.slice(1) },
    { ...current, assets: current.assets.map(a => ({ ...a, state: 'starter' })) }]) {
    const { execute, writes } = run({ latest })
    assert.throws(execute, /verification failed/)
    assert.deepEqual(writes, [])
  }
  const { execute, writes } = run({ sha: 'moved' })
  assert.throws(execute, /verification failed/)
  assert.deepEqual(writes, [])
})

test('a failed release deletion stops before deleting any tag', () => {
  const { execute, writes } = run({ fail: base + '/releases/9' })
  assert.throws(execute, /GitHub error/)
  assert.deepEqual(writes, ['api repos/owner/app/releases/9 --method DELETE'])
})

test('a retry after removing releases finishes orphan tag cleanup without uploading again', () => {
  const { execute, writes } = run({ releases: [current] })
  execute()
  assert.deepEqual(writes, ['v0.9.9', 'v0.8.1', 'v0.7.0', 'v0.6.0'].map(
    tag => `api repos/owner/app/git/refs/tags/${tag} --method DELETE`
  ))
})
