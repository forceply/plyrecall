import {FSRS6Model,FSRS6_DEFAULT_WEIGHTS} from 'ts-fsrs/models/fsrs-6';
import {FSRS7Model,FSRS7_DEFAULT_WEIGHTS} from 'ts-fsrs/models/fsrs-7';
import readline from 'node:readline';
import assert from 'node:assert/strict';
const DAY=86400;
const mode=process.argv[2], retention=Number(process.argv[3]);
assert(['6-floor','6-round','7'].includes(mode));
assert(retention>0 && retention<1);
const model=mode==='7'?FSRS7Model.create({config:{weights:FSRS7_DEFAULT_WEIGHTS}}):FSRS6Model.create({config:{weights:FSRS6_DEFAULT_WEIGHTS,enableShortTerm:true,numRelearningSteps:1}});
const elapsed=d=>mode==='7'?d:mode==='6-floor'?Math.floor(d):Math.round(d);
const step=(state,d,y)=>model.step({memoryState:state,elapsedDays:elapsed(d),rating:y?3:1});
function interval(state){const days=model.nextInterval(state,retention);assert(Number.isFinite(days)&&days>=0);return Math.max(60,Math.round(Math.min(365,days)*DAY));}
if(process.argv[4]==='test'){
  const s=step(null,0,true);
  if(mode==='7'){assert(Math.abs(s.stability-3.9221)<1e-6);assert(Math.abs(s.stabilityFast-3.13768)<1e-6);assert(Math.abs(model.nextInterval(s,.9)-4.777721809269842)<1e-9);}
  else{assert(Math.abs(s.stability-2.3065)<1e-6);assert.equal(model.nextInterval(s,.9),2);}
  assert.equal(elapsed(.75),mode==='7'?.75:mode==='6-floor'?0:1);
  let m=s; for(let i=0;i<200;i++){m=step(m,.25+i%7,i%3!==0);assert(interval(m)>=60);assert(Object.values(m).every(Number.isFinite));}
  console.log(JSON.stringify({mode,retention,initial:s,interval_seconds:interval(s),weights:mode==='7'?FSRS7_DEFAULT_WEIGHTS:FSRS6_DEFAULT_WEIGHTS}));process.exit(0);
}
// Explicit compact protocol; only public policy-owned memory and completed review.
for await(const line of readline.createInterface({input:process.stdin,crlfDelay:Infinity})){
  const req=JSON.parse(line),p=req.payload;
  assert(req.schema_version===1);
  let payload;
  if(req.operation==='model-ping-v1')payload='ready';
  else if(req.operation==='model-update-v1'){
    assert(Number.isFinite(p.elapsed_days)&&p.elapsed_days>=0&&typeof p.recalled==='boolean');
    const state=step(p.state,p.elapsed_days,p.recalled);
    assert(Object.values(state).every(Number.isFinite));
    payload={state,interval_seconds:p.recalled?interval(state):600};
  } else throw Error('unknown operation');
  console.log(JSON.stringify({schema_version:1,request_id:req.request_id,payload}));
}
