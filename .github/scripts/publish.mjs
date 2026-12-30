import { execFileSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'

const stable = /^v\d+\.\d+\.\d+$/
const versions = new Intl.Collator('en', { numeric: true })

export function publish({ repo, tag, sha }, gh) {
  if (!stable.test(tag) || !repo || !sha) throw Error('Invalid release context')
  const base = `repos/${repo}`
  const list = resource => JSON.parse(
    gh('api', `${base}/${resource}?per_page=100`, '--paginate', '--slurp')
  ).flat()
  const releases = list('releases')
  const official = releases.filter(r => !r.draft && !r.prerelease && stable.test(r.tag_name))
  if (official.some(r => versions.compare(r.tag_name, tag) > 0)) {
    console.log(`Skipping ${tag} because a newer release exists`)
    return
  }

  const exe = `Offwork-${tag.slice(1)}-x64-portable.exe`
  const existing = releases.find(r => r.tag_name === tag)
  if (!existing) {
    gh('release', 'create', tag, '--verify-tag', '--draft', '--title', `下班啦 ${tag}`,
      '--notes', 'Windows x64 免安装版。下载 EXE 后双击运行，需要 Microsoft Edge WebView2 Runtime。')
  }
  if (!existing || existing.draft) {
    gh('release', 'upload', tag, exe, 'SHA256SUMS.txt', 'LICENSE.txt', '使用说明.md', '--clobber')
    gh('release', 'edit', tag, '--draft=false', '--latest')
  }

  const latest = JSON.parse(gh('api', `${base}/releases/latest`))
  const tags = list('tags')
  const uploaded = new Set(latest.assets.filter(a => a.state === 'uploaded' && a.size > 0).map(a => a.name))
  // GitHub can rename the Chinese instructions to default.md on upload.
  if (latest.tag_name !== tag || latest.draft || latest.prerelease ||
      !tags.some(t => t.name === tag && t.commit.sha === sha) ||
      !uploaded.has(exe) || !uploaded.has('SHA256SUMS.txt') || !uploaded.has('LICENSE.txt') ||
      !(uploaded.has('使用说明.md') || uploaded.has('default.md'))) {
    throw Error(`Release verification failed for ${tag}. Keeping previous versions.`)
  }

  const older = name => stable.test(name) && versions.compare(name, tag) < 0
  const protectedTags = new Set(releases.filter(r => r.draft || r.prerelease).map(r => r.tag_name))
  for (const { id, tag_name } of official) {
    if (!older(tag_name) || id === latest.id) continue
    console.log(`Deleting release ${tag_name}`)
    gh('api', `${base}/releases/${id}`, '--method', 'DELETE')
  }
  // A retry can finish removing orphan tags after a partially completed cleanup.
  for (const { name } of tags) {
    if (!older(name) || protectedTags.has(name)) continue
    console.log(`Deleting tag ${name}`)
    gh('api', `${base}/git/refs/tags/${name}`, '--method', 'DELETE')
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { GH_REPO: repo, GITHUB_REF_NAME: tag, GITHUB_SHA: sha } = process.env
  publish({ repo, tag, sha }, (...args) => execFileSync('gh', args, {
    encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 32 * 1024 * 1024,
  }))
}
