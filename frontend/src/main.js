import { createApp } from 'vue'
import { createPinia } from 'pinia'

// Tabler CSS + icons
import '@tabler/core/dist/css/tabler.min.css'
import '@tabler/icons-webfont/dist/tabler-icons.min.css'

// Inter font
import '@/assets/css/main.css'

import App from '@/App.vue'
import router from '@/router'

const app = createApp(App)

app.use(createPinia())
app.use(router)

app.mount('#app')
