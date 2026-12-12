"""Engineering-only negative controls. Never takes reviewer keys or executes candidates."""
import json, pathlib, sys, tempfile, time
import phase2_final as spec

def main():
    results={}
    with tempfile.TemporaryDirectory() as d:
        exe=pathlib.Path(d)/"fixture"
        exe.write_text("#!"+sys.executable+"\nimport json,sys,time\nq=json.load(sys.stdin)\nif q['mode']=='wait':time.sleep(10)\nif q['mode']=='allocate':\n    a=bytearray(128*1024*1024)\n    time.sleep(1)\nprint(json.dumps({'status':'ok'}))\n")
        exe.chmod(0o700)
        r=spec.invoke(exe,{"mode":"wait"},limit=.2)
        assert r["status"]=="resource_limit" and r["error"]=="wall_limit",r
        results["wall_timeout"]=r
        r=spec.invoke(exe,{"mode":"allocate"},memory=32*1024*1024)
        assert r["status"]=="resource_limit" and r["error"]=="rss_limit",r
        results["rss_timeout"]=r
        root=pathlib.Path("/sys/fs/cgroup")
        cg=root/("plyrecall-qualification-"+str(__import__('os').getpid()))
        # No controller reconfiguration outside the ephemeral runner.
        try:
            cg.mkdir()
            assert (cg/"memory.max").exists(),"memory controller not delegated"
            assert (cg/"cgroup.kill").exists(),"cgroup.kill unavailable"
            assert "memory" in (cg/"cgroup.controllers").read_text().split(),"memory controller unavailable for child"
            (cg/"cgroup.subtree_control").write_text("+memory")
        except (OSError,AssertionError) as e:
            results["cgroup"]={"status":"unsupported","reason":str(e)}
            if cg.exists():cg.rmdir()
        else:
            try:
                r=spec.invoke(exe,{"mode":"ok"},memory=32*1024*1024,cgroup_root=cg)
                assert r["status"]=="ok" and 0<r["resources"]["cgroup_charged_peak_bytes"]<=32*1024*1024,r
                results["cgroup_normal"]=r
                r=spec.invoke(exe,{"mode":"allocate"},memory=32*1024*1024,cgroup_root=cg)
                assert r["status"]=="resource_limit" and r["error"]=="cgroup_memory_limit",r
                results["cgroup_memory"]=r
                r=spec.invoke(exe,{"mode":"wait"},limit=.2,cgroup_root=cg)
                assert r["status"]=="resource_limit" and r["error"]=="wall_limit",r
                results["cgroup_wall"]=r
            finally:cg.rmdir()
    print(json.dumps(results,indent=2))
if __name__=="__main__":main()
