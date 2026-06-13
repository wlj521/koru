export interface CompressParams {
  mode: string
  audio_codec: string | null
  audio_bitrate: string | null
  audio_sample_rate: number | null
  audio_channels: string | null
}

export interface CompressTask {
  id: number
  input_path: string
  output_path: string
  filename: string
  preset: string | null
  params: CompressParams | null
  status: string
  file_size: number
  progress: number
  error_message: string | null
  created_at: string
}

export const MODES = [
  { key: 'convert', label: '格式转换' },
  { key: 'extract_audio', label: '提取音频' },
] as const

export const CONVERT_FORMATS = [
  { ext: 'mp4', label: 'MP4', desc: '通用兼容' },
  { ext: 'mkv', label: 'MKV', desc: '支持更多编码器' },
  { ext: 'mov', label: 'MOV', desc: 'Apple 生态兼容' },
] as const

export function defaultParams(): CompressParams {
  return {
    mode: 'convert',
    audio_codec: 'libmp3lame',
    audio_bitrate: '192k',
    audio_sample_rate: null,
    audio_channels: '原始',
  }
}
