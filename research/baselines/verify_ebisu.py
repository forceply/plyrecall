import json,math,subprocess,sys
import ebisu
from scipy.special import betaln
from pathlib import Path
events=[(0,True),(.49,True),(.51,False),(.013,True),(3.25,True),(1.5,False),(.1,True),(7.75,True)]
state=None
for d,y in events:
    expected=ebisu.defaultModel(1.,3.) if state is None else ebisu.updateRecall(state,int(y),1,max(d,1/86400))
    days=float(ebisu.modelToPercentileDecay(expected,percentile=.9))
    a,b,h=expected
    probability=math.exp(betaln(a+days/h,b)-betaln(a,b))
    assert abs(probability-.9)<.002,probability
    interval=max(60,round(min(365,days)*86400)) if y else 600
    req={"schema_version":1,"request_id":1,"operation":"model-update-v1","payload":{"state":state,"elapsed_days":d,"recalled":y}}
    proc=subprocess.run([sys.executable,str(Path(__file__).with_name("ebisu_policy.py")),".9"],input=json.dumps(req)+"\n",text=True,capture_output=True,check=True,timeout=30)
    actual=json.loads(proc.stdout)["payload"]
    assert all(abs(x-z)<1e-10*max(1,abs(x)) for x,z in zip(expected,actual["state"]))
    assert interval==actual["interval_seconds"]
    print(json.dumps({"elapsed_days":d,"recalled":y,"state":list(map(float,expected)),"interval_seconds":interval,"root_probability":probability}))
    state=list(map(float,expected))

