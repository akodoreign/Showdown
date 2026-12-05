from pathlib import Path
import json,subprocess,concurrent.futures,sys
w=Path('work/mixamo-native');r=Path('C:/Users/akodo/OneDrive/Documents/GitHub/Showdown/art/True3d')
source,slug,title=sys.argv[1:]
def run(f):
 subprocess.run(['C:/AI/comfy-3d/venv/Scripts/python.exe',str(w/'retarget.py'),str(w/'private'/source),str(r/f['file']),str(w/'private'/slug/f"{f['id']}.json"),'--name',title],check=True)
with concurrent.futures.ThreadPoolExecutor(4)as pool:list(pool.map(run,json.loads((r/'roster-receipt.json').read_text())['fighters']))
