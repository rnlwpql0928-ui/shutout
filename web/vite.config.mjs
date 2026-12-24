import { existsSync } from 'node:fs'
import { samplePeople } from './sample.mjs'
import { summary } from './summary.mjs'

const missing = () => !existsSync(new URL('./public/people.json', import.meta.url))
// A link to the site carries a picture. Readers of such links want a full address, so the build is told where it will live.
const home = (process.env.SITE_URL ?? '.').replace(/\/+$/, '')
const card = {
  'og:type': 'website', 'og:url': home + '/', 'og:image': home + '/share.jpg', 'og:image:width': '1200', 'og:image:height': '630',
  'og:title': 'Shut Out. Approved for you, tested without you',
  'og:description': 'At least 54 in 100 people on the Wegovy heart label couldn’t have joined the trial behind it. See who gets turned away, for 21 uses of approved drugs, and whether you would have got in.',
  'og:image:alt': 'At least 54 in 100 people on the Wegovy label couldn’t have joined SELECT, the trial behind it. A crowd stands before a tall page of the label, 54 in 100 of them in red.'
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
