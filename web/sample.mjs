// Synthetic inputs for the exhibition build. Never combine them with survey rows.
export function samplePeople() {
  let seed = 4184622
  const unit = () => ((seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296)
  const int = (a,b) => Math.floor(a + unit() * (b-a+1))
  const yes = p => Number(unit() < p)
  const facts = {}, weight = []
  for (let i=0; i<3600; i++) {
    const age = int(18,80), male = yes(.48), bmi = i<3500 ? int(300,470)/10 : 23
    const diabetes = yes(.19), hypertension = yes(.4)
    const on_metformin = diabetes ? yes(.6) : yes(.036)
    const row = {
      age, male, bmi, weight_kg: Math.round(bmi * (int(151,192)/100)**2),
      pregnant: !male && age>=20 && age<=44 ? yes(.052) : 0, breastfeeding: 0,
      past_menopause: +(!male && age>55), diabetes, hypertension,
      high_cholesterol: yes(.37), egfr: yes(.032) ? int(12,29) : int(30,120),
      systolic_bp: hypertension ? int(124,174) : int(95,135),
      diastolic_bp: hypertension ? int(72,102) : int(65,89),
      a1c: diabetes ? int(58,99)/10 : int(46,66)/10,
      depression_score: yes(.055) ? int(15,24) : int(0,12),
      on_metformin, on_any_diabetes_drug: +(on_metformin || (diabetes && yes(.52))),
      on_steroid_pills: yes(.025), on_thyroid_hormone: yes(.075),
      hepatitis_b_now: yes(.008), hepatitis_c_now: yes(.01),
      alt_x_upper_limit: yes(.021) ? 3.5 : .85
    }
    for (const [name,value] of Object.entries(row)) (facts[name] ??= []).push(value)
    weight.push(int(18000,36000))
  }
  return {sample:true,n:weight.length, weight, facts}
}
