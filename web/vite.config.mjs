import { existsSync } from 'node:fs'
import { samplePeople } from './sample.mjs'

const missing = () => !existsSync(new URL('./public/people.json', import.meta.url))
export default {
  base: './',
  plugins: [{
    name: 'local-sample',
    configureServer(server) {
      server.middlewares.use('/people.json', (_request, response, next) => {
        if (!missing()) return next()
        response.setHeader('Content-Type', 'application/json')
        response.end(JSON.stringify(samplePeople()))
      })
    },
    generateBundle() {
      if (missing()) this.emitFile({type:'asset',fileName:'people.json',source:JSON.stringify(samplePeople())})
    }
  }]
}
