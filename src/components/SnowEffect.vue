<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'
import { useThemeStore } from '../stores/theme'

const canvasRef = ref<HTMLCanvasElement>()
const theme = useThemeStore()

interface Flake {
  x: number
  y: number
  size: number
  speed: number
  wind: number
  opacity: number
  swingPhase: number
  swingSpeed: number
  rotation: number
  rotSpeed: number
}

let flakes: Flake[] = []
let rafId = 0
let w = 0
let h = 0

function createFlake(startTop = false): Flake {
  return {
    x: Math.random() * w,
    y: startTop ? -15 : Math.random() * h,
    size: Math.random() * 5 + 3,
    speed: Math.random() * 0.4 + 0.15,
    wind: Math.random() * 0.2 - 0.1,
    opacity: Math.random() * 0.45 + 0.12,
    swingPhase: Math.random() * Math.PI * 2,
    swingSpeed: Math.random() * 0.006 + 0.002,
    rotation: Math.random() * Math.PI * 2,
    rotSpeed: (Math.random() - 0.5) * 0.008,
  }
}

function getColor() {
  return theme.theme === 'wubai' ? '180, 190, 210' : '255, 255, 255'
}

function drawSnowflake(ctx: CanvasRenderingContext2D, x: number, y: number, size: number, rotation: number) {
  ctx.save()
  ctx.translate(x, y)
  ctx.rotate(rotation)

  const branches = 6
  const mainLen = size
  const branchLen = size * 0.38
  const branchDist = size * 0.55

  for (let i = 0; i < branches; i++) {
    const angle = (Math.PI * 2 / branches) * i
    ctx.save()
    ctx.rotate(angle)

    // 主干
    ctx.beginPath()
    ctx.moveTo(0, 0)
    ctx.lineTo(0, -mainLen)
    ctx.lineWidth = size > 5 ? 1.2 : 0.8
    ctx.stroke()

    // 分支
    ctx.beginPath()
    ctx.moveTo(0, -branchDist)
    ctx.lineTo(-branchLen * 0.5, -branchDist - branchLen * 0.5)
    ctx.moveTo(0, -branchDist)
    ctx.lineTo(branchLen * 0.5, -branchDist - branchLen * 0.5)
    ctx.stroke()

    // 末端小分叉
    if (size > 5) {
      const tipDist = mainLen * 0.82
      ctx.beginPath()
      ctx.moveTo(0, -tipDist)
      ctx.lineTo(-branchLen * 0.3, -tipDist - branchLen * 0.3)
      ctx.moveTo(0, -tipDist)
      ctx.lineTo(branchLen * 0.3, -tipDist - branchLen * 0.3)
      ctx.stroke()
    }

    ctx.restore()
  }

  // 中心小圆点
  ctx.beginPath()
  ctx.arc(0, 0, size > 5 ? 1 : 0.6, 0, Math.PI * 2)
  ctx.fill()

  ctx.restore()
}

function draw() {
  const canvas = canvasRef.value
  if (!canvas) return
  const ctx = canvas.getContext('2d')
  if (!ctx) return

  ctx.clearRect(0, 0, w, h)
  const color = getColor()

  for (const f of flakes) {
    f.swingPhase += f.swingSpeed
    f.x += f.wind + Math.sin(f.swingPhase) * 0.25
    f.y += f.speed
    f.rotation += f.rotSpeed

    if (f.y > h + 15 || f.x < -20 || f.x > w + 20) {
      Object.assign(f, createFlake(true))
      f.x = Math.random() * w
    }

    ctx.strokeStyle = `rgba(${color}, ${f.opacity})`
    ctx.fillStyle = `rgba(${color}, ${f.opacity * 0.8})`
    drawSnowflake(ctx, f.x, f.y, f.size, f.rotation)
  }

  rafId = requestAnimationFrame(draw)
}

function resize() {
  const canvas = canvasRef.value
  if (!canvas) return
  const dpr = window.devicePixelRatio || 1
  const rect = canvas.getBoundingClientRect()
  w = rect.width
  h = rect.height
  canvas.width = w * dpr
  canvas.height = h * dpr
  const ctx = canvas.getContext('2d')
  if (ctx) ctx.scale(dpr, dpr)
}

onMounted(() => {
  resize()
  const count = Math.min(25, Math.floor((w * h) / 35000))
  flakes = Array.from({ length: count }, () => createFlake(false))
  rafId = requestAnimationFrame(draw)
  window.addEventListener('resize', resize)
})

onUnmounted(() => {
  cancelAnimationFrame(rafId)
  window.removeEventListener('resize', resize)
})
</script>

<template>
  <canvas ref="canvasRef" class="snow-canvas" />
</template>

<style scoped>
.snow-canvas {
  position: fixed;
  top: 0;
  left: 0;
  width: 100vw;
  height: 100vh;
  pointer-events: none;
  z-index: 9999;
}
</style>
