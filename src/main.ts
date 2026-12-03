import '@carbon/styles/css/styles.css'
import { createApp } from 'vue'
import App from './App.vue'

const systemTheme = window.matchMedia('(prefers-color-scheme: dark)')
function applyTheme({ matches: dark }: { matches: boolean }) {
  document.documentElement.classList.toggle('cds--g100', dark)
  document.documentElement.classList.toggle('cds--white', !dark)
}
applyTheme(systemTheme)
systemTheme.addEventListener('change', applyTheme)

createApp(App).mount('#app')
