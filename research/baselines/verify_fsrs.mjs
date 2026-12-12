import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {FSRS6Model,FSRS6_DEFAULT_WEIGHTS} from 'ts-fsrs/models/fsrs-6';
import {FSRS7Model,FSRS7_DEFAULT_WEIGHTS} from 'ts-fsrs/models/fsrs-7';
const events=[[0,true],[.49,true],[.51,false],[.013,true],[3.25,true],[1.5,false],[.1,true],[7.75,true]];
for(const mode of ['6-floor','6-round','7']){
  const model=mode==='7'?FSRS7Model.create({config:{weights:FSRS7_DEFAULT_WEIGHTS}}):FSRS6Model.create({config:{weights:FSRS6_DEFAULT_WEIGHTS,enableShortTerm:true,numRelearningSteps:1}});
  let state=null;
  for(const [delta,y] of events){
    const t=mode==='7'?delta:mode==='6-floor'?Math.floor(delta):Math.round(delta);
    const expected=model.step({memoryState:state,elapsedDays:t,rating:y?3:1});
    const interval=y?Math.max(60,Math.round(Math.min(365,model.nextInterval(expected,.9))*86400)):600;
    const req={schema_version:1,request_id:1,operation:'model-update-v1',payload:{state,elapsed_days:delta,recalled:y}};
    const proc=spawnSync(process.execPath,['fsrs.mjs',mode,'.9'],{input:JSON.stringify(req)+'\n',encoding:'utf8',timeout:30000});
    assert.equal(proc.status,0,proc.stderr);
    const actual=JSON.parse(proc.stdout).payload;
    assert.deepEqual(actual,{state:expected,interval_seconds:interval});
    console.log(JSON.stringify({mode,delta,quantized_delta:t,recalled:y,state:expected,interval_seconds:interval}));
    state=expected;
  }
}

