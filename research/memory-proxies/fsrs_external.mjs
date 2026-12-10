// Original adapter; package implementations are installed only in ephemeral CI.
import {FSRS6Model, FSRS6_DEFAULT_WEIGHTS} from 'ts-fsrs/models/fsrs-6';
import {FSRS7Model, FSRS7_DEFAULT_WEIGHTS} from 'ts-fsrs/models/fsrs-7';
import readline from 'node:readline';
const models=[
  FSRS6Model.create({config:{weights:FSRS6_DEFAULT_WEIGHTS,enableShortTerm:true,numRelearningSteps:1}}),
  FSRS6Model.create({config:{weights:FSRS6_DEFAULT_WEIGHTS,enableShortTerm:true,numRelearningSteps:1}}),
  FSRS7Model.create({config:{weights:FSRS7_DEFAULT_WEIGHTS}})
];
let prev=null, states=[null,null,null];
for await (const line of readline.createInterface({input:process.stdin,crlfDelay:Infinity})){
  const [id,delta,y,update]=JSON.parse(line);
  if(id!==prev){states=[null,null,null];prev=id;}
  const t=[Math.floor(delta),delta,delta];
  const probs=states.map((s,i)=>s===null?0:models[i].forgettingCurve(s,t[i]));
  if(probs.some(p=>!Number.isFinite(p)||p<0||p>1))throw Error('invalid probability');
  if(update) states=states.map((s,i)=>models[i].step({memoryState:s,elapsedDays:t[i],rating:y?3:1}));
  console.log(JSON.stringify(probs));
}
