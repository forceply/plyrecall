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
let states=[],last=[],due=[],consumed=0;
for await(const line of readline.createInterface({input:process.stdin,crlfDelay:Infinity})){
  const req=JSON.parse(line),p=req.payload;
  assert(req.schema_version===1&&req.operation==='choose');
  if(!states.length){states=Array(p.items).fill(null);last=Array(p.items).fill(0);due=Array(p.items).fill(0);}
  assert(states.length===p.items&&consumed<=p.history.length);
  for(const o of p.history.slice(consumed)){
    assert(o.at>=last[o.item]);
    const s=step(states[o.item],states[o.item]===null?0:(o.at-last[o.item])/DAY,o.recalled);
    states[o.item]=s;last[o.item]=o.at+o.duration;due[o.item]=last[o.item]+interval(s);consumed++;
  }
  let i=null;
  for(const j of p.available_items)if(i===null||due[j]<due[i]||(due[j]===due[i]&&j<i))i=j;
  const payload=i===null?'stop':due[i]>p.now?{wait:due[i]-p.now}:{review:i};
  console.log(JSON.stringify({schema_version:1,request_id:req.request_id,payload}));
}

