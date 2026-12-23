// The same medicine under another name, tested on the very people one of our trials turned away.
// Read by hand from the label named in `url`; not one of the trials behind the counts.
export type Kin={fact:string,brand:string,trial:string,nct:string,people:number,who:string,dose:string,part:string,url:string}
const kin:Record<string,Kin>={
  // OZEMPIC (semaglutide) injection, label of Jun 10, 2026, section 14, "Cardiovascular Outcomes Trial".
  semaglutide:{fact:'diabetes',brand:'Ozempic',trial:'SUSTAIN 6',nct:'NCT01720446',people:3297,
    who:'people with type 2 diabetes and heart disease',dose:'0.5 or 1 mg a week, less than Wegovy’s',part:'section 14',
    url:'https://dailymed.nlm.nih.gov/dailymed/drugInfo.cfm?setid=adec4fd2-6858-4c99-91d4-531f5f2a2d79'}
}
export const kinOf=(generic:string,facts:Record<string,unknown>)=>{
  const found=kin[generic]
  return found&&(facts[found.fact]===1||facts[found.fact]===true)?found:undefined
}
