import {plain} from './expression.ts'

// The drug classes behind facts such as "takes a statin". The same table reads the survey in
// crates/shutout/src/survey/drugs.rs, and a test fails if the two ever differ.
// 1 counts as a kind of diabetes pill, 2 as a kind of blood pressure drug, 4 is an injected diabetes drug.
export const classes:[name:string,kind:number,drugs:string][]=[
  ['on_insulin',4,'insulin|insulin aspart|insulin aspart protamine|insulin degludec|insulin detemir|insulin glargine|insulin glulisine|insulin isophane|insulin isophane (nph)|insulin isophane, human|insulin lispro|insulin lispro protamine|insulin regular|insulin regular, human|insulin human inhaled'],
  ['on_glp1',4,'albiglutide|dulaglutide|exenatide|liraglutide|lixisenatide|semaglutide|tirzepatide'],
  ['on_dpp4',1,'alogliptin|linagliptin|saxagliptin|sitagliptin'],
  ['on_sglt2',1,'canagliflozin|dapagliflozin|empagliflozin|ertugliflozin|bexagliflozin|sotagliflozin'],
  ['on_metformin',1,'metformin'],
  ['on_sulfonylurea',1,'acetohexamide|chlorpropamide|glimepiride|glipizide|glyburide|tolazamide|tolbutamide'],
  ['on_glitazone',1,'pioglitazone|rosiglitazone|troglitazone'],
  ['',1,'acarbose|miglitol'],
  ['',1,'nateglinide|repaglinide'],
  ['',1,'bromocriptine'],
  ['',1,'colesevelam'],
  ['',4,'pramlintide'],
  ['on_statin',0,'atorvastatin|fluvastatin|lovastatin|pitavastatin|pravastatin|rosuvastatin|simvastatin'],
  ['on_ace_or_arb',2,'benazepril|captopril|enalapril|enalaprilat|fosinopril|lisinopril|moexipril|perindopril|quinapril|ramipril|trandolapril'],
  ['on_ace_or_arb',2,'azilsartan|azilsartan medoxomil|candesartan|eprosartan|irbesartan|losartan|olmesartan|olmesartan medoxomil|telmisartan|valsartan'],
  ['on_diuretic',2,'bendroflumethiazide|chlorothiazide|chlorthalidone|hydrochlorothiazide|indapamide|methyclothiazide|metolazone|polythiazide|trichlormethiazide'],
  ['on_diuretic',2,'bumetanide|ethacrynic acid|furosemide|torsemide'],
  ['on_diuretic',2,'amiloride|triamterene'],
  ['on_diuretic',0,'acetazolamide|dichlorphenamide|methazolamide|mannitol'],
  ['on_mineralocorticoid_blocker',2,'eplerenone|spironolactone'],
  ['',2,'finerenone'],
  ['',2,'acebutolol|atenolol|betaxolol|bisoprolol|carvedilol|labetalol|metoprolol|nadolol|nebivolol|penbutolol|pindolol|propranolol|timolol'],
  ['',2,'amlodipine|clevidipine|diltiazem|felodipine|isradipine|nicardipine|nifedipine|nimodipine|nisoldipine|verapamil'],
  ['',2,'doxazosin|prazosin|terazosin'],
  ['',2,'clonidine|guanabenz|guanfacine|methyldopa'],
  ['',2,'aliskiren'],
  ['',2,'hydralazine|minoxidil'],
  ['on_blood_thinner',0,'apixaban|argatroban|bivalirudin|dabigatran|dabigatran etexilate|dalteparin|edoxaban|enoxaparin|fondaparinux|heparin|rivaroxaban|tinzaparin|warfarin'],
  ['on_steroid_pills',0,'cortisone|dexamethasone|fludrocortisone|hydrocortisone|methylprednisolone|prednisolone|prednisone'],
  ['on_antidepressant',0,'amitriptyline|amoxapine|bupropion|citalopram|clomipramine|desipramine|desvenlafaxine|doxepin|duloxetine|escitalopram|esketamine|fluoxetine|fluvoxamine|imipramine|isocarboxazid|levomilnacipran|maprotiline|milnacipran|mirtazapine|nefazodone|nortriptyline|paroxetine|phenelzine|protriptyline|selegiline|sertraline|tranylcypromine|trazodone|trimipramine|venlafaxine|vilazodone|vortioxetine'],
  ['on_antipsychotic',0,'aripiprazole|asenapine|brexpiprazole|cariprazine|chlorpromazine|clozapine|fluphenazine|haloperidol|iloperidone|loxapine|lumateperone|lurasidone|molindone|olanzapine|paliperidone|perphenazine|pimavanserin|pimozide|quetiapine|risperidone|thioridazine|thiothixene|trifluoperazine|ziprasidone'],
  ['on_opioid',0,'buprenorphine|butorphanol|codeine|dihydrocodeine|fentanyl|hydrocodone|hydromorphone|levorphanol|meperidine|methadone|morphine|nalbuphine|oxycodone|oxymorphone|pentazocine|propoxyphene|tapentadol|tramadol'],
  ['on_thyroid_hormone',0,'levothyroxine|liothyronine|liotrix|thyroid|thyroid desiccated'],
  ['on_immune_suppressant',0,'abatacept|adalimumab|anakinra|apremilast|azathioprine|baricitinib|belatacept|belimumab|brodalumab|canakinumab|certolizumab|certolizumab pegol|cyclophosphamide|cyclosporine|etanercept|everolimus|golimumab|guselkumab|infliximab|ixekizumab|leflunomide|mercaptopurine|methotrexate|mycophenolate mofetil|mycophenolic acid|natalizumab|ocrelizumab|risankizumab|rituximab|sarilumab|secukinumab|sirolimus|tacrolimus|tildrakizumab|tocilizumab|tofacitinib|upadacitinib|ustekinumab|vedolizumab']
]
// Names on the box, for people who know their medicine by its brand.
const brands:Record<string,string>={
  ozempic:'semaglutide',wegovy:'semaglutide',rybelsus:'semaglutide',mounjaro:'tirzepatide',zepbound:'tirzepatide',
  trulicity:'dulaglutide',victoza:'liraglutide',saxenda:'liraglutide',byetta:'exenatide',bydureon:'exenatide',
  januvia:'sitagliptin',tradjenta:'linagliptin',onglyza:'saxagliptin',janumet:'metformin; sitagliptin',
  jardiance:'empagliflozin',farxiga:'dapagliflozin',invokana:'canagliflozin',synjardy:'empagliflozin; metformin',xigduo:'dapagliflozin; metformin',
  glucophage:'metformin',glucotrol:'glipizide',amaryl:'glimepiride',actos:'pioglitazone',inpefa:'sotagliflozin',
  lantus:'insulin glargine',basaglar:'insulin glargine',toujeo:'insulin glargine',levemir:'insulin detemir',tresiba:'insulin degludec',
  humalog:'insulin lispro',novolog:'insulin aspart',
  lipitor:'atorvastatin',crestor:'rosuvastatin',zocor:'simvastatin',pravachol:'pravastatin',livalo:'pitavastatin',zetia:'ezetimibe',
  norvasc:'amlodipine',diovan:'valsartan',cozaar:'losartan',benicar:'olmesartan',micardis:'telmisartan',avapro:'irbesartan',atacand:'candesartan',
  hyzaar:'hydrochlorothiazide; losartan',entresto:'sacubitril; valsartan',zestril:'lisinopril',prinivil:'lisinopril',vasotec:'enalapril',altace:'ramipril',
  coreg:'carvedilol',toprol:'metoprolol',lopressor:'metoprolol',tenormin:'atenolol',bystolic:'nebivolol',cardizem:'diltiazem',
  lasix:'furosemide',aldactone:'spironolactone',inspra:'eplerenone',kerendia:'finerenone',
  eliquis:'apixaban',xarelto:'rivaroxaban',pradaxa:'dabigatran',coumadin:'warfarin',plavix:'clopidogrel',brilinta:'ticagrelor',
  zoloft:'sertraline',prozac:'fluoxetine',lexapro:'escitalopram',celexa:'citalopram',paxil:'paroxetine',wellbutrin:'bupropion',
  effexor:'venlafaxine',cymbalta:'duloxetine',pristiq:'desvenlafaxine',abilify:'aripiprazole',seroquel:'quetiapine',zyprexa:'olanzapine',
  synthroid:'levothyroxine',humira:'adalimumab',enbrel:'etanercept',xeljanz:'tofacitinib',rinvoq:'upadacitinib',olumiant:'baricitinib',
  nexletol:'bempedoic acid',leqvio:'inclisiran',vascepa:'icosapent'
}
const salts=/ (hydrochloride|hcl|sodium|potassium|calcium|maleate|besylate|mesylate|succinate|tartrate|fumarate|citrate|acetate|sulfate|phosphate|er|xl|xr|sr|cr)$/
// A dose or a form after the name is not part of the name: "Metformin 500 mg ER".
function generic(typed:string) {
  let name=plain(typed).replace(/ ?\d[\d.,/]* ?(mg|mcg|g|ml|units?|iu|%)?.*$/,'').trim()
  while (salts.test(name)) name=name.replace(salts,'')
  return brands[name]??name
}

// What a typed list says about each class. A name nobody knows leaves every class it might belong to open.
export function readMedicines(typed:string[],known:Set<string>) {
  const names=typed.map(generic), parts=names.flatMap(name=>name.split('; ')), facts:Record<string,number>={}
  const hit=classes.map(([,,drugs])=>{const list=drugs.split('|');return parts.some(part=>list.includes(part))})
  const strangers=typed.filter((_,i)=>!names[i].split('; ').every(part=>known.has(part)||classes.some(([,,drugs])=>drugs.split('|').includes(part))||Object.values(brands).includes(part)))
  const sure=!strangers.length
  const on=(test:(name:string,kind:number)=>boolean)=>classes.some(([name,kind],i)=>hit[i]&&test(name,kind))
  const put=(name:string,yes:boolean)=>{if (yes||sure) facts[name]=yes?1:0}
  for (const name of new Set(classes.map(([name])=>name))) if (name)
    put(name,on(at=>at===name||name==='on_diuretic'&&at==='on_mineralocorticoid_blocker'))
  put('on_any_diabetes_drug',on((_,kind)=>(kind&5)>0))
  if (sure) {
    facts.diabetes_pill_kinds=classes.filter(([,kind],i)=>hit[i]&&kind&1).length
    facts.blood_pressure_drug_kinds=classes.filter(([,kind],i)=>hit[i]&&kind&2).length
    facts.prescription_count=typed.length
  }
  return {names,facts,strangers}
}
