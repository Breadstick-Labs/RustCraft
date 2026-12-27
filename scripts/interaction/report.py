"""Create a standalone, offline interaction report from one or more actions CSVs."""

import argparse
import csv
import json
from collections import Counter
from pathlib import Path


def read_run(label, path):
    if not path.name.endswith(".actions.csv"):
        raise ValueError("Use the analyzer's .actions.csv files")
    base = path.name.removesuffix(".actions.csv")
    observed = path.with_name(base + ".observed.csv")
    pixels = {}
    if observed.exists():
        with observed.open(encoding="utf-8-sig") as f:
            for item in csv.DictReader(f):
                pixels[item["index"], item["effect"]] = float(item["observed_ms"])
    conditions = []
    artificial = path.with_name(base + ".csv.path.json")
    if artificial.exists():
        config = json.loads(artificial.read_text())
        conditions.append(
            f"Added outbound {config['delay_ms']} ms + 0–{config['jitter_ms']} ms jitter"
        )
    hold = path.with_name(base + ".csv.hold.json")
    if hold.exists():
        pause = json.loads(hold.read_text())
        conditions.append(f"One {pause['delay_ms']:.1f} ms hold on {pause['messages']} sends")
    rows = []
    with path.open(encoding="utf-8-sig") as f:
        for item in csv.DictReader(f):
            event = {
                k: (float(v) if v else None)
                for k, v in item.items()
                if k not in ("failure", "effect")
            }
            event.update(
                effect=item["effect"],
                failure=item.get("failure", ""),
                observed=pixels.get((item["index"], item["effect"])),
            )
            if not event["failure"]:
                if event.get("total") is None:
                    raise ValueError("Missing presentation time")
                # Before prediction support, all effects followed confirmation.
                if "confirmation" not in event:
                    event["confirmation"] = event["total"] - event["after_apply"]
                    event["applied_at"] = event["press_to_reply"] + event["apply"]
                    event["sampled_at"] = event["event_queue"] + event["input"]
                    event["sent_at"] = event["sampled_at"] + event["pacing"]
            rows.append(event)
    if not rows:
        raise ValueError("Empty capture")
    counts = Counter(r["effect"] for r in rows)
    seen = Counter()
    for row in rows:
        effect = row["effect"]
        seen[effect] += 1
        row["trial"] = seen[effect]
        if hold.exists() and effect in ("place", "crack", "gone"):
            row["phase"] = "before" if seen[effect] <= counts[effect] // 2 else "after"
    return {"label": label, "conditions": " · ".join(conditions), "rows": rows}


def render(runs):
    data = json.dumps(runs, ensure_ascii=True, allow_nan=False, separators=(",", ":"))
    # Labels and CSV cells are user input. Never interpolate them into markup.
    return PAGE.replace("__CAPTURES__", data.replace("<", "\\u003c"))


PAGE = r"""<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>RustCraft · Interaction timing</title>
<style>
:root {--ink:#172936;--sub:#526675;--bg:#f2f5f5;--edge:#d6e1e4;--teal:#007568;--navy:#37549e;--red:#af3726;--amber:#a45e00}
*{box-sizing:border-box}
body{margin:0;font:15px/1.5 system-ui,sans-serif;background:var(--bg);color:var(--ink);font-variant-numeric:tabular-nums}
main{max-width:1380px;margin:auto;padding:30px clamp(14px,4vw,60px) 60px}
header{margin-bottom:25px}
header b{letter-spacing:.13em;text-transform:uppercase;color:var(--teal);font-size:12px}
h1,h2,p{margin:0}
h1{font-size:clamp(30px,4vw,48px);letter-spacing:-.045em;font-weight:700}
h2{font-size:19px;letter-spacing:-.025em;margin-bottom:10px}
p{color:var(--sub);max-width:87ch}
section,aside{background:white;border:1px solid var(--edge);border-radius:11px;margin-top:14px;padding:18px}
.controls{display:flex;gap:14px;flex-wrap:wrap;margin:16px 0}
label,th,small{font-size:12px;color:var(--sub);font-weight:600}
select{display:block;max-width:100%;margin-top:4px;background:white;color:var(--ink);border:1px solid #a7bec4;border-radius:6px;padding:7px;font:14px system-ui}
label{max-width:100%}
.scroll{overflow:auto;max-height:350px}
table{border-collapse:separate;border-spacing:0;width:100%;font-size:14px}
td,th{text-align:right;white-space:nowrap;padding:8px;border-bottom:1px solid var(--edge)}
th{background:white;position:sticky;top:0;z-index:1}
th:first-child,td:first-child{text-align:left}
td:first-child{font-weight:600}
.layout{display:grid;gap:14px;grid-template-columns:1fr minmax(300px,36%)}
.layout section{min-width:0}
#chart{max-height:680px;overflow:auto;margin-top:12px}
button{display:grid;grid-template-columns:minmax(100px,27%) 1fr 72px;gap:12px;align-items:center;width:100%;background:white;border:0;border-top:1px solid var(--edge);text-align:left;color:inherit;font:inherit;font-size:13px;cursor:pointer;padding:9px}
button:hover,button[aria-pressed=true]{background:#e9f5f3}
button:focus-visible{outline:2px solid var(--navy);outline-offset:-2px}
button span:first-child{overflow-wrap:anywhere}
button span:last-child{text-align:right}
.track{position:relative;height:16px;background:linear-gradient(to right,#e0e9ec 1px,transparent 1px) 0/25%}
.track i{display:block;position:absolute;height:5px;left:0;top:1px;border-radius:2px;background:currentColor}
.track .ack{top:9px}
.track .dot{width:8px;height:8px;top:0;border-radius:100%;margin-left:-4px}
.visible{color:var(--teal)}
.ack{color:var(--navy)}
.dot{color:var(--amber)}
.bad{color:var(--red)}
#detail{font-size:13px;overflow-wrap:anywhere}
dl{display:grid;grid-template-columns:1fr auto;gap:3px 12px;margin:8px 0 16px}
dt{color:var(--sub)}
dd{margin:0;text-align:right;font-weight:600}
#notes{margin-top:12px;font-size:13px}
@media(max-width:860px){.layout{display:block}#chart{max-height:335px}section,aside{padding:12px}}
</style>
<main>
<header><b>RustCraft / Multiplayer</b><h1>Interaction timing</h1>
<p>Compare the first frame showing the intended result with the frame of authoritative state application. All timings are milliseconds. Unmeasured values appear as a dash.</p></header>
<div class="controls">
<label>Effect<select id="effect"><option value="crack">First crack</option><option value="place">Placement</option>
<option value="gone">Disappearance</option><option value="open">Open pack</option><option value="close">Close pack</option></select></label>
<label>Capture<select id="run"><option value="">All captures</option></select></label>
<label>Single hold<select id="phase"><option value="">All trials</option><option value="before">Before</option><option value="after">After</option></select></label>
<label>Summary metric<select id="metric"></select></label>
</div>
<section><h2 id="summary-title">Sample distribution</h2>
<div class="scroll"><table><thead><tr><th>Capture</th><th>Valid</th><th>Failed</th><th>Predicted¹</th><th>Corrected</th><th>n</th><th>p50</th><th>p95</th><th>Max</th><th>Δ p50²</th></tr></thead><tbody id="summary"></tbody></table></div>
<p id="notes">¹ Local paint before confirmation. ² Change from the first displayed capture. Only verified attempts enter the percentiles. Counts refer to the selected effect. A hold splits the terrain trials only.</p>
</section>
<div class="layout">
<section><h2>Individual trials</h2>
<p><strong class="visible">■ Presented</strong> &nbsp; <strong class="ack">■ Confirmed</strong> &nbsp; <strong class="dot">● Canvas pixels</strong></p>
<p id="scale"></p><div id="chart"></div></section>
<aside><h2>Selected trial</h2><div id="detail" aria-live="polite"></div></aside>
</div>
<section><h2>Reading the clocks</h2>
<p>Each timeline starts at the input event. Local rendering overlaps the network exchange. Server timestamps use a separate origin at the first request. The path residual combines both directions and protocol work. The observed residual subtracts measured artificial delay. QUIC RTT is a transport estimate. Server work is included in tick wait.</p>
<p>Disappearance includes intentional mining time. Frame counts start at the first presentation following the sampled press. Presentation means an application request to display the frame. Canvas sampling adds readback cost. Neither measures display scanout.</p>
<div id="conditions"></div></section>
</main>
<script id="captures" type="application/json">__CAPTURES__</script>
<script>
const $ = id => document.getElementById(id)
const runs = JSON.parse($('captures').textContent)
const metrics = {
  total:'Presentation', frames:'Rendered frames', prediction:'Local prediction', confirmation:'Confirmation',
  correction:'Correction', observed:'Canvas pixels', depth:'Requests outstanding', event_queue:'Event delivery',
  input:'Input sampling', pacing:'Wait to send', server_backlog:'Server queue', tick_wait:'Tick wait',
  tick_work:'Simulation work', view_write:'View and write', injected:'Artificial delay',
  path_residual:'Path residual', observed_residual:'Observed residual', transport_rtt:'QUIC RTT',
  apply:'State application', mesh:'Mesh wait', mesh_upload:'Upload work', replicated_upload_work:'Replicated mesh upload work', render:'Render'
}
const fmt = v => v == null ? '—' : Number(v.toFixed(3)).toString()
function el(parent, tag, text, cls=''){
  const e = document.createElement(tag)
  e.className = cls
  e.textContent = text
  parent.append(e)
  return e
}
for (const [id,name] of Object.entries(metrics)) $('metric').add(new Option(name,id))
runs.forEach((r,i) => {
  $('run').add(new Option(r.label,i))
  if (r.conditions) el($('conditions'),'p',r.label+' · '+r.conditions)
})
function details(row,run){
  const target = $('detail')
  target.replaceChildren()
  el(target,'strong',run.label+' · '+row.effect+' '+row.trial)
  if (row.failure) el(target,'p',row.failure,'bad')
  function group(title,pairs){
    el(target,'p',title)
    const list = el(target,'dl','')
    for (const [name,value] of pairs){
      el(list,'dt',name)
      el(list,'dd',fmt(value))
    }
  }
  group('Client timeline · ms from input',[
    ['Event (client clock)',row.event_at],['Sampled',row.sampled_at],['Sent',row.sent_at],
    ['Predicted',row.prediction],['Mesh upload',row.upload_at],['Presented',row.total],
    ['Canvas change',row.observed],['Reply received',row.press_to_reply],['First apply',row.applied_at],
    ['Confirmed',row.confirmation],['Replicated mesh uploaded',row.replicated_upload_at],
    [row.rollback?'Rolled back':'Corrected',row.correction]
  ])
  group('Host timeline · separate clock',[
    ['Decoded',row.server_arrival],['Read',row.server_read],['Write finished',row.server_write]
  ])
  group('Exchange', [['Request',row.request],['Server tick',row.tick],['Additional ticks',row.server_ticks],
    ['Outstanding',row.depth],['Acknowledged by reply',row.ack_count],['Frames to result',row.frames]])
  group('Durations · ms',Object.entries(metrics).slice(7).map(([k,name])=>[name,row[k]]))
}
function render(){
  const all = []
  let reference
  const metric = $('metric').value
  $('summary-title').textContent = metrics[metric] + (['frames','depth'].includes(metric)?' · count':' · ms')
  for (const id of ['summary','chart','detail']) $(id).replaceChildren()
  runs.forEach((r,i)=>{
    if ($('run').value && +$('run').value!==i) return
    const rows = r.rows.filter(x => x.effect===$('effect').value &&
      (!$('phase').value || x.phase===$('phase').value))
    if (!rows.length) return
    const valid = rows.filter(x=>!x.failure)
    const a = valid.map(x=>x[metric]).filter(x=>x!=null).sort((x,y)=>x-y)
    const n = a.length
    const median = n?(a[Math.floor(n/2)]+a[Math.floor((n-1)/2)])/2:null
    const delta = reference==null || median==null ? null : median-reference
    if (reference===undefined) reference = median
    const tr = el($('summary'),'tr','')
    const pred = valid.some(x=>x.predicted!=null)?valid.filter(x=>x.predicted).length:'—'
    const corrections = rows.some(x=>x.correction!==undefined)?rows.filter(x=>x.correction!=null).length:'—'
    for (const value of [r.label,valid.length,rows.length-valid.length,pred,corrections,n,fmt(median),
      fmt(a[Math.ceil(n*0.95)-1]),fmt(a.at(-1)),fmt(delta)]) el(tr,'td',value)
    for (const row of rows) all.push([row,r])
  })
  const scale = Math.max(1,...all.flatMap(([x])=>[x.total||0,x.confirmation||0,x.observed||0]))
  $('scale').textContent = all.length?'0 to '+fmt(scale)+' ms · Select a trial for details.':'No matching trials.'
  let selected
  for (const [row,run] of all){
    const button = el($('chart'),'button','')
    el(button,'span',run.label+' · '+row.trial)
    const track = el(button,'span','','track')
    for (const [k,cls] of [['total','visible'],['confirmation','ack'],['observed','dot']]){
      if (row[k]==null || row.failure) continue
      const bar = el(track,'i','',cls)
      bar.style[k==='observed'?'left':'width'] = 100*row[k]/scale+'%'
    }
    el(button,'span',row.failure?'Failed':fmt(row.total)+' ms',row.failure?'bad':'visible')
    button.title = row.failure || 'Confirmed '+fmt(row.confirmation)+' ms'
    button.setAttribute('aria-pressed','false')
    button.onclick = ()=>{
      selected?.setAttribute('aria-pressed','false')
      selected = button
      button.setAttribute('aria-pressed','true')
      details(row,run)
    }
    if (!selected) button.click()
  }
}
for (const select of document.querySelectorAll('select')) select.addEventListener('change',render)
render()
</script></html>
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--run", action="append", nargs=2, metavar=("LABEL", "CSV"), required=True)
    args = parser.parse_args()
    report = render([read_run(label, Path(path)) for label, path in args.run])
    with args.out.open("x", encoding="utf-8") as f:
        f.write(report)


if __name__ == "__main__":
    main()
