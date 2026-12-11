from pathlib import Path
import json,subprocess,concurrent.futures,sys
scripts=Path(__file__).resolve().parent
w=Path('work/mixamo-native');r=scripts.parents[1]/'art/True3d'
source,slug,title=sys.argv[1:]
def run(f):
 subprocess.run(['C:/AI/comfy-3d/venv/Scripts/python.exe',str(scripts/'retarget.py'),str(w/'private'/source),str(r/f['file']),str(w/'private'/slug/f"{f['id']}.json"),'--name',title],check=True)
with concurrent.futures.ThreadPoolExecutor(4)as pool:list(pool.map(run,json.loads((r/'roster-receipt.json').read_text())['fighters']))
