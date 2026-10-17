import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import { useThemeStore } from './stores/theme'
import './styles/theme.css'

// 不使用 vue-router：应用只有主窗口一个视图，其余窗口（下载确认/进度/完成、播放器）
// 由 App.vue 依据窗口 label 分支渲染。之前注册了一个恒定指向 '/' 的 memory 路由，
// 只是多一层间接。
const pinia = createPinia()
const app = createApp(App)
app.use(pinia)

const themeStore = useThemeStore(pinia)
themeStore.initTheme()

app.mount('#app')
