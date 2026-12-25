// Writes web/public/proof.json, the page "What we checked", from the result files alone.
// usage: node tools/proof.mjs
//   eval/score.json               shutout score eval/key.json
//   eval/audit/adjudication.json  both blind readings, counted, and the second look at every difference
//   eval/quotes.json              node tools/quotes.mjs
import {readFileSync, writeFileSync} from 'node:fs'
import {createHash} from 'node:crypto'
const file=path=>readFileSync(new URL('../'+path,import.meta.url))
const json=path=>JSON.parse(file(path))
const sha=path=>createHash('sha256').update(file(path)).digest('hex')
const bundle=json('web/public/bundle.json'), changed=[...new Set(bundle.uses.flatMap(u=>u.trials))].flatMap(t=>bundle.trials[t].rules??[]).filter(r=>r.corrected&&r.corrected.from!==r.expr).length
const word=v=>['None','One','Two','Three','Four','Five','Six','Seven','Eight','Nine','Ten','Eleven','Twelve'][v]??String(v)
const n=value=>value.toLocaleString('en-US'), in100=(part,whole)=>`${Math.round(100*part/whole)} in 100`

const score=json('eval/score.json'), audit=json('eval/audit/adjudication.json'), quotes=json('eval/quotes.json')
const key=json('eval/key.json'), [floor,near,better]=score.conditions
const url=Object.fromEntries(key.map(k=>[k.trial+k.paper,k.url]))
const papers=score.rows.map(r=>({trial:r.trial,paper:r.paper,url:url[r.trial+r.paper],published:r.published,ours:r.ours}))
const [oss,glm]=[audit.first['gpt-oss-120b'],audit.first['glm-5.3-flash']]
const small=papers.filter(p=>p.published<5), wide=papers.filter(p=>p.published>=5)
const away=wide.map(p=>Math.round(p.ours-p.published)).sort((a,b)=>a-b)

const tests=[
  {id:'1',title:'Our counts against published ones',verdict:score.passed?'passed':'not passed',
    short:`Our counts against ${word(papers.length).toLowerCase()} published ones`,mark:`${score.conditions.filter(c=>c.held).length} of ${score.conditions.length} conditions met`,
    said:`${word(papers.length)} times, other researchers have published a count of who could have joined one of these trials, from the same national survey. We locked our answers before we opened theirs. What we score here is the locked version, not the rules as we corrected them later.`,
    bar:'We never claim more than 3 points too many people were shut out. Half of the counts are within 10 points. We are closer than three simple answers.',
    conditions:[
      {text:'Never more than 3 points too high',held:floor.held,got:`${floor.got.toFixed(2)} at most`},
      {text:'Half of the counts within 10 points',held:near.held,got:`${near.got.toFixed(1)} points`},
      {text:'Closer than “everybody gets in”, “only age counts” and “nobody gets in”',held:better.held,
        got:`“nobody” is closer: ${better.got['nobody gets in'].toFixed(1)}`}
    ],
    notes:[
      `Why the last one failed: the papers count the people who could join among all US adults, and for ${small.length} of the ${papers.length} the answer is under 5 in 100, so “nobody” is nearly right by itself. On the ${word(wide.length).toLowerCase()} counts about obesity, where 38 in 100 could join, we were ${away.join(' and ')} points away and “nobody” was 38. We set this bar ourselves, so the result stands.`,
      'Where our ceiling is far above the paper, the survey never asked what the trial demanded, such as the highest statin dose a person can take. We leave those people in.',
      'Two things we did not do as planned: most papers used earlier years of the survey, and we compared all of them with 2017 to March 2020. And we scored all twelve, not only those whose every rule the survey can see.'
    ]},
  {id:'2',title:'The rules that matter most, read again by two other AIs',verdict:'not passed',
    short:'The rules that matter most, read again by two other AIs',mark:`${Math.round(100*glm.same/glm.doors)} and ${Math.round(100*oss.same/oss.doors)} in 100 matched. The bar was 95`,
    said:'We took every rule that turns away more than 1 in 100 people by itself. Two more AI models, from other makers, read only the page and wrote down whom the rule turns away. They never saw our version. A program compared their answer with ours for every person in the survey.',
    bar:'At least 95 in 100 of these rules match.',
    figures:[
      {n:in100(glm.same,glm.doors),label:'matched the first reader, GLM 5.3 Flash'},
      {n:in100(oss.same,oss.doors),label:'matched the second, gpt-oss-120b'},
      {n:in100(audit.first.either.same,audit.first.either.doors),label:'matched at least one of the two'}
    ],
    notes:[
      `These are the first ${audit.first.either.doors} of these rules, before we fixed anything. After the fixes there are ${audit.now.either.doors}, and the shares are ${Math.round(100*audit.now['glm-5.3-flash'].same/audit.now['glm-5.3-flash'].doors)}, ${Math.round(100*audit.now['gpt-oss-120b'].same/audit.now['gpt-oss-120b'].doors)} and ${Math.round(100*audit.now.either.same/audit.now.either.doors)} in 100.`,
      `We opened the page for each of the ${audit.rows.length} rules where one of them differed or wrote something our program could not run. ${word(audit.fixed)} of our readings were wrong or too wide, and are fixed. For the other ${audit.kept} the page backs ours: the other AI had turned the rule round, dropped half of it, asked which laboratory took the blood, or said the same in words our rule language does not have. Claude Opus did this second look and knew our answers, so it does not count towards the bar.`,
      `The differences also led to a mistake we had made many times. Some rules still asked a person for a blood count that the survey had measured. We went through all ${n(quotes.rules)} rules for it, and compared trials that use the same sentence. ${quotes.corrected} rules now carry a correction with its reason. For ${changed} of them the formula changed, and the page shows what it said before.`
    ]},
  {id:'3',title:'Every quote is on its page',verdict:quotes.missing.length?'not passed':'passed',
    short:'Every quote is on its page',mark:`${n(quotes.quotes-quotes.missing.length)} of ${n(quotes.quotes)}`,
    said:'Each rule comes with the sentence it was read from. A program looks for that sentence on the page it names.',
    bar:'All of them, letter for letter.',
    figures:[
      {n:n(quotes.quotes),label:'quotes checked'},
      {n:n(quotes.letter_for_letter),label:'the same, letter for letter'},
      {n:n(quotes.drug_name_hidden),label:'the same, but for the drug’s name, which we hid from the readers'},
      {n:n(quotes.sign_unreadable),label:'the same letters and digits, but the PDF stores a sign such as ≥ as a broken code'}
    ]},
  {id:'4',title:'Did the first two AIs agree?',verdict:'reported',
    short:'How often the first two AIs agreed',mark:`${quotes.agreement.median} in 100, in the middle trial`,
    said:'Before a third AI looked at anything, we ran both versions on every person in the survey and counted how often they gave the same answer about a rule.',
    bar:'None. Two models can share a mistake, so agreeing proves little.',
    figures:[
      {n:`${quotes.agreement.median} in 100`,label:'the middle trial'},
      {n:`${quotes.agreement.lowest} in 100`,label:'the worst'},
      {n:`${quotes.agreement.highest} in 100`,label:'the best'}
    ],
    notes:['This counts answers, one for each person and each rule. Our plan said to count whole rules. That way 1,368 rules came out the same for everybody, and we corrected 12 of those later. The other 489 groups of rules went to a third AI.']}
]
const hashes=[{name:'Our locked answers, SHA-256',sha256:sha('eval/frozen_predictions.json')},
  {name:'The published numbers, SHA-256',sha256:sha('eval/key.json')}]
writeFileSync(new URL('../web/public/proof.json',import.meta.url),JSON.stringify({tests,papers,hashes},null,1)+'\n')
console.log(tests.map(t=>`${t.id} ${t.verdict}`).join('\n'))
