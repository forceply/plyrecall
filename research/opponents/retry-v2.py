"""One finite source/eligibility retry; no raw games or IDs persisted."""
import collections as C, datetime as dt, hashlib, io, json, logging, os, pathlib, runpy, sys, urllib.request
from urllib.parse import urlsplit
import chess, chess.pgn, zstandard as zstd
root=pathlib.Path.cwd()
source_dir=pathlib.Path(sys.argv[1]).resolve()
out=root/"evidence/eligibility-v2.json"
out.parent.mkdir(exist_ok=True)
sys.path.insert(0,str(source_dir/"research/chess-proxies"))
os.chdir(source_dir)
import pilot
os.chdir(root)
logging.getLogger("chess.pgn").disabled=True
report={"protocol":"I-retry-v2","source_pin":"e76878430ecb22a25520b4700995acca31ef1f95","status":"started","months":{}}
def persist():out.write_text(json.dumps(report,indent=2,sort_keys=True)+"\n")
def speed(base,inc):
    t=base+40*inc
    return "bullet" if t<180 else "blitz" if t<480 else "rapid" if t<1500 else "classical"
def c_eligible(g,month,counts):
    h=g.headers
    if g.errors:counts["parse_error"]+=1;return None
    if h.get("Termination")!="Normal":counts["termination_rejected"]+=1;return None
    date=h.get("UTCDate","")
    if not date.startswith(month.replace("-",".")):counts["outside_month"]+=1;return None
    try:
        ratings=int(h["WhiteElo"]),int(h["BlackElo"])
        base,inc=map(int,h["TimeControl"].split("+"))
        stamp=dt.datetime.strptime(date+" "+h["UTCTime"],"%Y.%m.%d %H:%M:%S").replace(tzinfo=dt.timezone.utc).timestamp()
    except (KeyError,ValueError):counts["invalid_metadata"]+=1;return None
    counts["speed_before_rating_"+speed(base,inc)]+=1
    if len(list(g.mainline()))<12 or min(ratings)<600 or max(ratings)>3000:counts["rating_or_length_rejected"]+=1;return None
    return g,ratings,base,inc,stamp
def diagnostic(g,counts,seen,ids):
    h=g[0].headers
    counts["C_eligible"]+=1
    sp=speed(g[2],g[3]);counts["C_speed_"+sp]+=1
    u=urlsplit(h.get("Site",""));gid=u.path.strip("/")
    counts["site_missing" if not h.get("Site") or h.get("Site")=="?" else "site_lichess" if u.netloc=="lichess.org" else "site_other"]+=1
    if u.netloc!="lichess.org" or len(gid)!=8 or not gid.isalnum():counts["site_invalid_id"]+=1;return False
    if any(h.get(c+"Title")=="BOT" or h.get(c,"?") in ("?","") for c in ("White","Black")):counts["bot_or_missing_player"]+=1;return False
    if g[2]<0 or g[3]<0:counts["invalid_clock"]+=1;return False
    b=g[0].board()
    if b.chess960 or b.fen()!=chess.STARTING_FEN:counts["nonstandard_start"]+=1;return False
    if gid in seen:counts["duplicate"]+=1;return False
    seen.add(gid);ids.update(gid.encode()+b"\0")
    counts["eligible_speed_"+sp]+=1
    return True
def source(month,count):
    cap=64*1024*1024
    url=f"https://database.lichess.org/standard/lichess_db_standard_rated_{month}.pgn.zst"
    counters=C.Counter();original=C.Counter();seen=set();original_seen=set();ids=hashlib.sha256();original_ids=hashlib.sha256()
    m={"url":url,"requested_range":f"bytes=0-{cap-1}","original_requested_C_pool":count,"corrected_C_pool_cap":30000,"parse_cap":60000}
    report["months"][month]=m;persist()
    req=urllib.request.Request(url,headers={"Range":m["requested_range"],"User-Agent":"PlyRecall-research/0.1 (github.com/forceply/plyrecall)"})
    with urllib.request.urlopen(req,timeout=60) as response:
        data=response.read(cap)
        m.update(http_status=response.status,content_range=response.headers.get("Content-Range"),prefix_bytes=len(data),prefix_sha256=hashlib.sha256(data).hexdigest())
    games=[];c_count=0;dates=[];pending=None
    stream=zstd.ZstdDecompressor().stream_reader(io.BytesIO(data))
    pgn=io.TextIOWrapper(stream,encoding="utf-8")
    try:
        while counters["parsed"]<60000 and c_count<30000:
            try:g=chess.pgn.read_game(pgn)
            except (zstd.ZstdError,UnicodeError,EOFError) as e:
                counters["truncated_or_decode_error"]+=1;m["truncation_reason"]=type(e).__name__;break
            if g is None:break
            counters["parsed"]+=1
            if pending is None:pending=g;continue
            # A subsequent game proves previous record ended before the bounded prefix.
            old,pending=pending,g
            date=old.headers.get("UTCDate","")
            if date and date!="????.??.??":dates.append(date)
            item=c_eligible(old,month,counters)
            if item is None:continue
            c_count+=1
            if c_count<=3000:diagnostic(item,original,original_seen,original_ids)
            if diagnostic(item,counters,seen,ids):games.append(item)
        if pending is not None:counters["last_unconfirmed_game_excluded"]+=1
    finally:pgn.close()
    m.update(counters=dict(counters),original_first_3000=dict(original),C_pool=c_count,eligible_pool=len(games),
             earliest_date=min(dates) if dates else None,latest_date=max(dates) if dates else None,
             prelabel_pool_sha256=ids.hexdigest(),original_prelabel_pool_sha256=original_ids.hexdigest())
    persist()
    if month in ("2026-10","2026-11"):
        quota=75 if month=="2026-10" else 125
        if any(counters[f"eligible_speed_{s}"]<quota for s in ("blitz","rapid")):
            raise RuntimeError(f"negative availability: {month}, eligible blitz={counters['eligible_speed_blitz']}, rapid={counters['eligible_speed_rapid']}, quota={quota}")
    elif c_count<30000:raise RuntimeError(f"negative availability: {month}, C pool {c_count}/30000")
    return games,{"url":url,"prefix_sha256":m["prefix_sha256"],"prefix_bytes":len(data),"games":len(games),"corrected_protocol":"I-retry-v2"}
pilot.source=source
try:
    # Cache both pre-label pools before prediction; a failed quota never reaches original scorer.
    pools={}
    failures=[]
    for month in ("2026-10","2026-11"):
        try:pools[month]=source(month,3000)
        except Exception as e:failures.append(str(e))
    if failures:raise RuntimeError("; ".join(failures))
    def cached(month,count):return pools.pop(month) if month in pools else source(month,count)
    pilot.source=cached
    report["status"]="prelabel_coverage_passed";persist()
    sys.argv=[str(root/"research/opponents/development.py"),str(source_dir)]
    runpy.run_path(sys.argv[0],run_name="__main__")
    report["status"]="completed";persist()
except BaseException as e:
    report["status"]="negative_availability" if "negative availability:" in str(e) else "failed"
    report["failure"]=str(e);persist()
    raise
