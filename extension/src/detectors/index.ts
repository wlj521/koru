import { Candidate } from './types'
import { detectYouTube } from './youtube'
import { detectBilibili } from './bilibili'
import { detectDouyin } from './douyin'
import { detectXiaohongshu } from './xiaohongshu'
import { detectGeneric } from './generic'

export function detectPlatform(): string {
  const host = window.location.hostname
  if (host.includes('youtube.com') || host.includes('youtu.be')) return 'youtube'
  if (host.includes('bilibili.com')) return 'bilibili'
  if (host.includes('douyin.com')) return 'douyin'
  if (host.includes('xiaohongshu.com')) return 'xiaohongshu'
  return 'generic'
}

export function detectCandidates(): Candidate[] {
  const platform = detectPlatform()

  switch (platform) {
    case 'youtube':
      return detectYouTube()
    case 'bilibili':
      return detectBilibili()
    case 'douyin':
      return detectDouyin()
    case 'xiaohongshu':
      return detectXiaohongshu()
    default:
      return detectGeneric()
  }
}
