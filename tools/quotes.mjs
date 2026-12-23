// Test 3 and Test 4, counted apart from the Rust checker.
// usage: node tools/quotes.mjs   (needs the protocol pages in .cache/protocols)   writes eval/quotes.json
import {readFileSync as read, writeFileSync} from 'node:fs'
const json=path=>JSON.parse(read(new URL('../'+path,import.meta.url)))
const trials=json('data/trials.json'), listed=[...new Set(json('data/drugs.json').uses.flatMap(u=>u.trials))]
const squeeze=text=>text.replace(/\s+/g,'')
// What is left when signs the PDF stores as unreadable codes are taken out on both sides.
const bare=text=>text.normalize('NFKC').replace(/[^\p{L}\p{N}]/gu,'').toLowerCase()
const out={trials:listed.length,rules:0,open:0,corrected:0,quotes:0,letter_for_letter:0,drug_name_hidden:0,sign_unreadable:0,missing:[]}
const same=[]
for (const nct of listed) {
  const file=json(`.cache/protocols/${nct}.pages.json`), pages=(Array.isArray(file)?file:file.pages).map(p=>typeof p==='string'?p:p.text)
  const names=(trials[nct].mask??[]).map(w=>new RegExp(w.replace(/[.*+?^${}()|[\]\\]/g,'\\$&'),'gi'))
  const hide=text=>names.reduce((t,name)=>t.replace(name,'[NAME]'),text)
  for (const rule of json(`data/rules/${nct}.json`)) {
    out.rules++
    if (rule.corrected) out.corrected++
    if (rule.settled_by==='open') {out.open++; continue}
    for (const quote of rule.quotes) {
      out.quotes++
      const page=(pages[quote.page-1]??'')+' '+(pages[quote.page]??'')
      if (squeeze(page).includes(squeeze(quote.text))) out.letter_for_letter++
      else if (squeeze(hide(page)).includes(squeeze(hide(quote.text)))) out.drug_name_hidden++
      else if (bare(hide(page)).includes(bare(hide(quote.text)))||bare(page).includes(bare(quote.text))) out.sign_unreadable++
      else out.missing.push(rule.id)
    }
  }
  same.push(json(`data/settle/${nct}/plan.json`).agreement*100)
}
same.sort((a,b)=>a-b)
const half=same.length/2, middle=(same[Math.ceil(half)-1]+same[Math.floor(half)])/2
out.agreement={median:+middle.toFixed(1),lowest:+same[0].toFixed(1),highest:+same.at(-1).toFixed(1)}
writeFileSync(new URL('../eval/quotes.json',import.meta.url),JSON.stringify(out,null,1)+'\n')
console.log(out)
