import { createRouter, createMemoryHistory } from 'vue-router'
import App from './App.vue'

const routes = [{ path: '/', component: App }]

export default createRouter({
  history: createMemoryHistory(),
  routes,
})
