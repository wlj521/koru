import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { taskKindOf } from './fileKind'

/**
 * 分类树的子节点 key，直接从 CategoryTree.vue 的 `tree` 字面量里提取。
 * 不在测试里复制一份清单——否则组件和测试可以各自漂移，测试永远绿。
 */
function treeChildKeys(): string[] {
  const source = readFileSync(new URL('../components/CategoryTree.vue', import.meta.url), 'utf8')
  const start = source.indexOf('const tree: TreeNode[]')
  const end = source.indexOf('function isActive', start)
  const block = source.slice(start, end)
  return [...block.matchAll(/\{\s*key:\s*'([^']+)'/g)].map(match => match[1])
}

/** 每个文件类型一个代表扩展名。 */
const SAMPLE_BY_KIND: Record<string, string> = {
  video: 'movie.mp4',
  music: 'song.mp3',
  archive: 'bundle.zip',
  document: 'manual.pdf',
  image: 'photo.jpg',
  program: 'setup.exe',
  file: 'unknown.xyz',
}

describe('分类树覆盖 taskKindOf 的每一种返回值', () => {
  const keys = treeChildKeys()

  it('能从组件源码里读到分类节点', () => {
    // 提取失败会让下面每条断言都变成假绿，所以先钉住。
    expect(keys.length).toBeGreaterThan(1)
  })

  for (const [kind, filename] of Object.entries(SAMPLE_BY_KIND)) {
    it(`${kind}（${filename}）能落进分类树里的某个节点`, () => {
      const key = taskKindOf(filename)
      expect(
        keys.includes(key),
        `taskKindOf 返回 '${key}'，但分类树只有 ${keys.join('/')}——` +
          `这类任务在分类视图里不可达`,
      ).toBe(true)
    })
  }
})
