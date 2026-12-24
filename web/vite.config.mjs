import { existsSync } from 'node:fs'
import { samplePeople } from './sample.mjs'
import { summary } from './summary.mjs'

const missing = () => !existsSync(new URL('./public/people.json', import.meta.url))
// A link to the site carries a picture. Readers of such links want a full address, so the build is told where it will live.
const home = (process.env.SITE_URL ?? '.').replace(/\/+$/, '')
const card = {
  'og:type': 'website', 'og:url': home + '/', 'og:image': home + '/share.jpg', 'og:image:width': '1200', 'og:image:height': '630',
  'og:title': 'Shut Out. Approved for you, tested without you',
  'og:description': 'A drug label says who a medicine is for. Its trial had its own rules about who could join. Walk people from the US health survey up to those rules and see who would have been turned away.',
  'og:image:alt': 'A small figure stands before a tall shut door. Above it, words from a trial: History of type 1 or type 2 diabetes'
}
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
    transformIndexHtml: (html) => ({ html: html.replace('<!--summary-->', () => summary()), tags: [
      ...(home === '.' ? [] : [{ tag: 'link', attrs: { rel: 'canonical', href: home + '/' }, injectTo: 'head' }]),
      ...Object.entries(card).map(([property, content]) => ({ tag: 'meta', attrs: { property, content }, injectTo: 'head' })),
      { tag: 'meta', attrs: { name: 'twitter:card', content: 'summary_large_image' }, injectTo: 'head' }
    ] }),
    generateBundle() {
      if (missing()) this.emitFile({type:'asset',fileName:'people.json',source:JSON.stringify(samplePeople())})
    }
  }]
}
