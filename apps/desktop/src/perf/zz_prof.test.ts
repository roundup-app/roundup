import { chromium } from "playwright";
import { preview } from "vite";
import { it } from "vitest";
import { writeFileSync } from "node:fs";
it("prof", async () => {
const server = await preview({ root: process.cwd(), configFile: false, logLevel: "silent", build: { outDir: "/tmp/hh" }, preview: { port: 0, host: "127.0.0.1" } });
const port = new URL(server.resolvedUrls?.local[0] ?? "").port;
const out: string[] = [];
const log = (...a: unknown[]) => out.push(a.join(" "));
for (const surface of ["pad","todo","changes"]) {

const OPEN: any={todo:['.todo-row[data-todo="1"]',"dblclick","todos"],pad:["[data-shelf-row][data-pad]","dblclick","pads"],changes:[".changes-icon","click","changes"]};
const R: any={'.todo-row[data-todo="1"]':'.todo-detail','[data-shelf-row][data-pad]':'[data-walk], .ProseMirror','.changes-icon':'.changes-side .changes-tree [data-row]'};
log("launching");const b=await chromium.launch({executablePath:"/opt/google/chrome/chrome"});
const ctx=await b.newContext({viewport:{width:1512,height:950}});
log("launched");for(let i=0;i<2;i++){
const page=await ctx.newPage();
page.setDefaultTimeout(15000);await page.goto(`http://127.0.0.1:${port}/harness.html?seed=tree-40&view=workstreams&items=1&tabs=1`);
await page.waitForSelector(".rail-row");await page.waitForLoadState("networkidle");await page.waitForSelector("#shelf-tab-pads");
const [t,ev,prep]=OPEN[surface];
if(prep!=="changes")await page.evaluate(x=>document.querySelector(`#shelf-tab-${x}`)?.click(),prep);
else await page.evaluate(()=>{window.__fake.app.handlers["agent.ownedChanges"]=()=>({groups:[{repo:"/p",checkout:"/p",branch:"main",base:"main",files:[{path:"a.ts",status:"modified",line:1,counts:{added:3,removed:1},blob:null}]}]});window.__fake.setStatus("agent-1","idle","idle");});
await page.waitForSelector(t,{state:"attached"});
let cdp;if(i==1)cdp=await ctx.newCDPSession(page);
if(i==1){await cdp.send("Profiler.enable");await cdp.send("Profiler.setSamplingInterval",{interval:200});await cdp.send("Profiler.start");}
const ms=await page.evaluate(({t,ev,R})=>new Promise(res=>{const e=document.querySelector(t);const s=performance.now();const w=new MutationObserver(()=>{if(document.querySelector((window.__ready))){w.disconnect();res(performance.now()-s)}});w.observe(document,{childList:true,subtree:true,attributes:true});e.dispatchEvent(new MouseEvent(ev,{bubbles:true,cancelable:true,detail:ev==="dblclick"?2:1}));}),{t,ev,R}).catch(e=>e.message);
log(surface,ms);
if(i==1){const {profile}=await cdp.send("Profiler.stop");
const self=new Map();const nodes=new Map(profile.nodes.map(n=>[n.id,n]));
const dt=profile.timeDeltas;profile.samples.forEach((id,k)=>{const n=nodes.get(id);const key=n.callFrame.functionName+" "+n.callFrame.url.split("/").pop()+":"+n.callFrame.lineNumber;self.set(key,(self.get(key)??0)+dt[k]/1000)});
log([...self].sort((a,b)=>b[1]-a[1]).slice(0,25).map(([k,v])=>v.toFixed(1)+" "+k).join("\n"));}
await page.close();}
await b.close();
}
writeFileSync("/tmp/prof-out.txt", out.join("\n"));
await server.close();
}, 300000);
