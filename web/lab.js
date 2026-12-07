"use strict";
const el = id => document.getElementById(id);

const tools = [
  ["Excavate", 0, "repeating-linear-gradient(135deg,#808d7b 0 1px,#303b33 1px 5px)", "Cut a channel through a pool floor and follow the water into the rock."],
  ["Stone", 1, "#8f837d", "Build a pillar beneath a ledge. Cut through its foot to drop the unsupported rock."],
  ["Water", 2, "#66c6c4", "Pour water onto lava to form a crust of basalt and release steam."],
  ["Sand", 3, "#e4bf78", "Build a slope and watch loose grains sink through water."],
  ["Lava", 4, "#fa7843", "Feed the chamber. Lava creeps through openings and hardens on contact with water."],
  ["Gravel",7,"#bab2a1","Drop gravel into the pool. It sinks through water and piles up in steep banks."],
  ["Clay",8,"#bb7257","Build a clay dam. Still water leaves it intact, but flowing water wears it into sand."],
  ["Ice",9,"#bce4f3","Float a strip of ice in the pool. Load one end with gravel to strain it, or warm it beside lava."],
  ["Glass",10,"#94c5ae","Heat sand against lava to make glass, or draw a wall with this brush."]
];

function dayPart(phase) {
  if (phase < 0.06) return "Dawn";
  if (phase < 0.25) return "Morning";
  if (phase < 0.46) return "Afternoon";
  if (phase < 0.55) return "Dusk";
  if (phase < 0.86) return "Night";
  return "Predawn";
}

function landscape(sim, W, H) {
  const N = W*H;
  const pack = (r,g,b) => (255<<24) | (Math.min(255,Math.max(0,b))<<16) | (Math.min(255,Math.max(0,g))<<8) | Math.min(255,Math.max(0,r));
  const rgb = (c, light=0) => pack(c[0]+light,c[1]+light,c[2]+light);
  const mix = (a,b,t) => a.map((v,k)=>v+(b[k]-v)*Math.min(1,Math.max(0,t)));
  function noise(x,y) {
    let v = Math.imul(x+371,1597334677) ^ Math.imul(y+73,3812015801);
    v = Math.imul(v ^ (v>>>16),2246822507);
    return ((v ^ (v>>>13)) >>> 0) / 4294967296;
  }
  const bg=new Uint32Array(N), rock=new Uint32Array(N), grain=new Float32Array(N);
  const flow=new Float32Array(N), backdrop=new Uint8Array(N);
  const strata=[[87,103,89],[95,102,89],[72,83,76],[123,106,91],[102,84,79],[112,83,78],[69,66,72],[90,75,81],[109,83,77],[69,63,69],[74,63,69],[87,68,68],[58,55,62]];
  function ridge(x, period, base, height, seed) {
    const col = Math.floor(x/period), f=x/period-col;
    return base+height*(noise(col,seed)*(1-f)+noise(col+1,seed)*f);
  }
  for(let x=0;x<W;x++){
    const ground=sim.ground(x);
    const far=ridge(x,22,26,21,14)+ridge(x,8,0,4,5);
    const near=ridge(x,31,35,27,43)+ridge(x,7,0,6,13);
    for(let y=0;y<H;y++){
      const i=y*W+x, n=noise(x,y), fine=(n-.5)*8;
      const depth=y-ground;
      // Only the open-sky layer shows celestial bodies. Both distant ridges
      // share the sky palette but occlude the sun and moon.
      backdrop[i]=depth>=0 ? 0 : y>=near ? 3 : y>=far ? 2 : 1;
      bg[i]=rgb(mix([49,48,54],[34,31,39],Math.max(0,depth)/150),fine*.4);
      // Folded sediment beds cross the excavated face independently of the skyline.
      const fold=y+7*Math.sin(x*.028)+3*Math.sin(x*.046+y*.039)+.11*(x-160)+2*Math.sin(x*.12+y*.07);
      const bed=Math.floor(fold/5.4), seam=fold/5.4-bed;
      let layer=strata[((bed%strata.length)+strata.length)%strata.length];
      if(depth>=0 && depth<2) layer=[151,158,116];
      else if(depth>=2 && depth<5) layer=[106,114,89];
      const grit= fine + (noise(x>>2,y>>1)-.5)*6;
      const vein=seam<.13?10:seam>.84?-9:0;
      rock[i]=rgb(layer,grit+vein-Math.max(0,y-80)*.16);
      grain[i]=n;
      flow[i]=Math.sin(x*.19+y*.29)*2.6+Math.cos(y*.33-x*.06)*2;
    }
  }
  const canvas=el("view"), ctx=canvas.getContext("2d",{alpha:false});
  const frame=ctx.createImageData(W,H), pixels=new Uint32Array(frame.data.buffer);
  // Sky gradients and terrain lighting vary with time, but are shared by
  // every pixel in each row. Terrain and star positions stay fixed on rewind.
  const skyRows=Array.from({length:4},()=>new Uint32Array(H));
  const red=new Uint32Array(256), green=new Uint32Array(256), blue=new Uint32Array(256);
  function skyLighting(phase) {
    const altitude=Math.sin(phase*Math.PI*2);
    const daylight=Math.min(1,Math.max(0,altitude*3.5));
    const darkness=Math.min(1,Math.max(0,-altitude*3.5));
    const palette=(twilight,day,night)=>mix(mix(twilight,day,daylight),night,darkness);
    const zenith=palette([83,83,115],[64,132,169],[12,21,45]);
    const horizon=palette([250,163,111],[205,222,206],[47,60,88]);
    const distant=palette([152,119,132],[137,166,167],[44,54,78]);
    const ridge=palette([101,95,112],[101,133,133],[32,45,64]);
    for(let y=0;y<H;y++){
      skyRows[1][y]=rgb(mix(zenith,horizon,y/58));
      skyRows[2][y]=rgb(distant,(y-40)*.16);
      skyRows[3][y]=rgb(ridge,(y-44)*.13);
    }
    const tint=palette([1.05,.89,.83],[1.1,1.08,1],[.53,.65,.86]);
    for(let c=0;c<256;c++){
      red[c]=Math.min(255,c*tint[0]);
      green[c]=Math.min(255,c*tint[1])<<8;
      blue[c]=Math.min(255,c*tint[2])<<16;
    }
    const moon=phase>=.5;
    const transit=(phase%0.5)*2;
    return {
      x:W*(.04+.92*transit), y:45-34*Math.sin(Math.PI*transit),
      moon, stars:1-daylight
    };
  }
  function skyPixel(x,y,n,sky){
    const dx=x-sky.x, dy=y-sky.y, distance=dx*dx+dy*dy;
    if(sky.moon && distance<44){
      const crater=(dx+2)**2+(dy-1)**2<4 || (dx-2)**2+(dy+2)**2<2;
      return crater?pack(168,184,202):pack(214,222,224);
    }
    if(!sky.moon && distance<67) return pack(255,224-dy*.65,159-dy*.85);
    const base=skyRows[1][y], r=base&255,g=(base>>>8)&255,b=(base>>>16)&255;
    if(distance<420){
      const glow=(1-distance/420)**2;
      return pack(r+glow*41,g+glow*27,b+glow*9);
    }
    if(n>.991 && sky.stars>0){
      const light=sky.stars*(1-Math.min(1,y/52))*(65+110*(n-.991)/.009);
      return pack(r+light,g+light,b+light);
    }
    return base;
  }
  return function render(){
    const sky=skyLighting(sim.day_phase());
    const ptr=sim.cells(), cells=new Uint8Array(sim.memory.buffer,ptr,N), t=sim.tick();
    const bonds=new Uint8Array(sim.memory.buffer,sim.bonds(),N);
    const heat=new Uint8Array(sim.memory.buffer,sim.heat(),N);
    for(let i=0;i<N;i++){
      const m=cells[i], noiseValue=grain[i], top=i<W || cells[i-W]!==m;
      switch(m){
        case 0: {
          const layer=backdrop[i], y=Math.floor(i/W);
          pixels[i]=layer===1 ? skyPixel(i%W,y,noiseValue,sky) :
                    layer===0 ? bg[i] : skyRows[layer][y];
          break;
        }
        case 1: pixels[i]=rock[i]; break;
        case 2: {
          const shimmer=Math.sin(flow[i]+t*.07)*3+noiseValue*5;
          pixels[i]=top?pack(158,222,202):pack(48+shimmer,139+shimmer,149+shimmer); break;
        }
        case 3: pixels[i]=pack(192+noiseValue*39,151+noiseValue*33,91+noiseValue*24); break;
        case 4: {
          const f=.5+.5*Math.sin(flow[i]+Math.floor(i/W)*.45+t*.09);
          pixels[i]=top?pack(255,201,91):pack(220+34*f,67+87*f,36+20*f); break;
        }
        case 5: pixels[i]=pack(187+noiseValue*35,195+noiseValue*35,189+noiseValue*35); break;
        case 7: pixels[i]=pack(123+noiseValue*60,116+noiseValue*57,106+noiseValue*47); break;
        case 8: pixels[i]=pack(166+flow[i]*3+noiseValue*9,92+flow[i]*2,73+flow[i]*2); break;
        case 9: {
          const glint=((i%W+2*Math.floor(i/W))%17<2)?20:0;
          const warmth=heat[i]/65;
          pixels[i]=top?pack(223,243,243):pack(146+glint+noiseValue*11-35*warmth,196+glint-15*warmth,215+glint); break;
        }
        case 10: {
          const line=(i%W+Math.floor(i/W))%11<2;
          pixels[i]=top||line?pack(175,217,192):pack(93+noiseValue*8,151,141); break;
        }
        case 6: pixels[i]=top?pack(95,86,82):pack(47+noiseValue*13,47+noiseValue*12,54+noiseValue*12); break;
      }
      if(m!==4 && (m!==0 || backdrop[i]===0)){
        const c=pixels[i];
        pixels[i]=0xff000000|red[c&255]|green[(c>>>8)&255]|blue[(c>>>16)&255];
      }
      // Darken one edge of fresh fractures that are still pressed together.
      const structuralMask=0b11101000010; // stone, basalt, clay, ice, glass
      if ((structuralMask & (1<<m)) && (
        (i%W && !(bonds[i]&1) && (structuralMask & (1<<cells[i-1]))) ||
        (i>=W && !(bonds[i]&4) && (structuralMask & (1<<cells[i-W]))))) {
        const color=pixels[i];
        pixels[i]=0xff000000|((color>>>1)&0x007f7f7f);
      }
    }
    ctx.putImageData(frame,0,0);
  };
}

async function start(){
  const bytes=Uint8Array.from(atob(el("wasm").textContent.trim()),c=>c.charCodeAt(0));
  const {instance}=await WebAssembly.instantiate(bytes);
  const sim=instance.exports;
  const W=sim.width(), H=sim.height();
  el("view").width=W; el("view").height=H;
  let render=()=>{}, active=false, beforeMenu=true;
  let selected=0,radius=4,paused=true,rewinding=false,drag=null,point={x:0,y:0};
  const canvas=el("view"), cursor=el("cursor");
  const stage=el("stage"), camera={x:0,y:0,scale:1,fit:false};
  const clamp=(n,lo,hi)=>Math.min(hi,Math.max(lo,n));
  let mode="draw", lastTouch=null;
  const minimumScale=()=>Math.min(stage.clientWidth/W,stage.clientHeight/H);
  function updateCamera(){
    if(camera.fit){camera.scale=minimumScale();camera.x=W/2;camera.y=H/2;}
    const {scale,x,y}=camera;
    canvas.style.width=W*scale+"px";canvas.style.height=H*scale+"px";
    canvas.style.left=stage.clientWidth/2-x*scale+"px";
    canvas.style.top=stage.clientHeight/2-y*scale+"px";
    pointer();
  }
  function home(){
    camera.fit=false;camera.x=sim.spawn_x()+34;camera.y=sim.spawn_y()+17;
    const narrow=stage.clientWidth<490;
    camera.scale=Math.min(stage.clientWidth/(narrow?132:282),stage.clientHeight/155);
    updateCamera();
  }
  function zoom(factor){
    camera.fit=false;
    camera.scale=clamp(camera.scale*factor,minimumScale(),Math.max(12,minimumScale()*6));
    updateCamera();
  }
  function changeMode(next){
    mode=next;
    el("draw").setAttribute("aria-pressed",String(mode==="draw"));
    el("pan").setAttribute("aria-pressed",String(mode==="pan"));
    canvas.classList.toggle("pan",mode==="pan");cursor.style.display="none";
  }
  el("draw").onclick=()=>changeMode("draw");
  el("pan").onclick=()=>changeMode("pan");
  el("fit").onclick=()=>{camera.fit=true;updateCamera();};
  el("basin").onclick=home;
  el("zoomIn").onclick=()=>zoom(1.5);el("zoomOut").onclick=()=>zoom(1/1.5);
  new ResizeObserver(updateCamera).observe(stage);
  el("picker").onclick=()=>{
    const picker=el("picker");
    picker.setAttribute("aria-expanded",String(picker.getAttribute("aria-expanded")!=="true"));
  };
  function select(i){
    selected=i;
    const picker=el("picker");
    if(picker.contains(document.activeElement)||el("materials").contains(document.activeElement)){
      if(picker.offsetWidth)picker.focus();
    }
    picker.setAttribute("aria-expanded","false");
    el("brushName").textContent=tools[i][0];el("swatch").style.setProperty("--sample",tools[i][2]);
    changeMode("draw");
    [...el("materials").children].forEach((b,j)=>b.setAttribute("aria-pressed",String(i===j)));
    el("note").textContent=tools[i][3];
  }
  tools.forEach(([name,,fill],i)=>{
    const b=document.createElement("button");
    b.className="tool"; b.title=name+" ("+(i+1)+")";
    const sample=document.createElement("i"); sample.className="sample"; sample.style.setProperty("--sample",fill);
    const key=document.createElement("small"); key.textContent=i+1;
    b.append(sample,document.createTextNode(name),key); b.onclick=()=>select(i);
    el("materials").append(b);
  });
  function sync(){
    const t=sim.tick();
    const part=dayPart(sim.day_phase());
    if(el("phase").textContent!==part) el("phase").textContent=part;
    el("time").min=sim.oldest(); el("time").max=sim.latest(); el("time").value=t;
    el("clock").textContent=(t/30).toFixed(1)+" s";
    el("state").textContent=rewinding?"Rewinding":paused?"Paused":"Running";
    el("state").parentElement.classList.toggle("halted",paused||rewinding);
    el("play").textContent=paused?"▶":"Ⅱ"; el("play").setAttribute("aria-label",paused?"Resume":"Pause");
    render();
  }
  function pointer(){
    const {scale,x,y}=camera;
    cursor.style.left=stage.clientWidth/2+(point.x+.5-x)*scale+"px";
    cursor.style.top=stage.clientHeight/2+(point.y+.5-y)*scale+"px";
    cursor.style.width=cursor.style.height=(radius*2+1)*scale+"px";
  }
  function setRadius(n){radius=Math.min(16,Math.max(1,n));el("size").value=radius; el("radius").textContent=radius+(radius===1?" cell":" cells");pointer();}
  function position(e){
    const r=canvas.getBoundingClientRect();
    const x=Math.floor((e.clientX-r.left)/r.width*W), y=Math.floor((e.clientY-r.top)/r.height*H);
    return x>=0 && x<W && y>=0 && y<H ? {x,y} : null;
  }
  function apply(a,b){
    sessions.changed();
    const dx=b.x-a.x, dy=b.y-a.y, steps=Math.max(1,Math.ceil(Math.hypot(dx,dy)/radius));
    for(let i=1;i<=steps;i++) sim.paint(Math.round(a.x+dx*i/steps),Math.round(a.y+dy*i/steps),radius,tools[selected][1]);
    sync();
  }
  stage.onpointerdown=e=>{
    if(e.button!==0 || drag!==null || rewinding)return;
    const hit=position(e);
    if(mode==="draw"&&!hit)return;
    canvas.focus({preventScroll:true});stage.setPointerCapture(e.pointerId);drag=e.pointerId;
    lastTouch={x:e.clientX,y:e.clientY};
    if(mode==="draw"){point=hit;cursor.style.display="block";pointer();apply(point,point);}
  };
  stage.onpointermove=e=>{
    if(drag!==null && drag!==e.pointerId)return;
    if(mode==="pan"){
      if(drag===e.pointerId && !camera.fit){
        const halfX=Math.min(W/2,stage.clientWidth/(2*camera.scale));
        const halfY=Math.min(H/2,stage.clientHeight/(2*camera.scale));
        camera.x=clamp(camera.x+(lastTouch.x-e.clientX)/camera.scale,halfX,W-halfX);
        camera.y=clamp(camera.y+(lastTouch.y-e.clientY)/camera.scale,halfY,H-halfY);
        updateCamera();
      }
      lastTouch={x:e.clientX,y:e.clientY};return;
    }
    const hit=position(e);
    if(!hit){cursor.style.display="none";return;}
    const previous=cursor.style.display==="none"?hit:point;
    point=hit;cursor.style.display="block";pointer();
    if(drag===e.pointerId)apply(previous,point);
  };
  stage.onlostpointercapture=e=>{drag=null;lastTouch=null;if(e.pointerType==="touch")cursor.style.display="none";};
  stage.onpointerleave=()=>{if(drag===null)cursor.style.display="none";};
  stage.onwheel=e=>{e.preventDefault();setRadius(radius-Math.sign(e.deltaY));};
  el("size").oninput=e=>setRadius(Number(e.target.value));
  el("play").onclick=()=>{paused=!paused;rewinding=false;sync();};
  el("step").onclick=()=>{paused=true;sim.advance();sync();};
  el("time").oninput=e=>{paused=true;rewinding=false;sim.seek(Number(e.target.value));sync();};
  function rewind(){paused=true;rewinding=true;sim.seek(Math.max(sim.oldest(),sim.tick()-1));sync();}
  function stopRewind(){if(rewinding){rewinding=false;sync();}}
  el("rew").onpointerdown=e=>{el("rew").setPointerCapture(e.pointerId);rewind();};
  el("rew").onlostpointercapture=stopRewind;
  el("rew").onclick=e=>{if(e.detail===0){rewind();stopRewind();}};
  el("reset").onclick=()=>{sim.reset();sessions.changed();paused=false;rewinding=false;home();sync();};
  el("guideButton").onclick=()=>{paused=true;sync();el("guide").showModal();};
  el("close").onclick=()=>el("guide").close();
  window.addEventListener("blur",stopRewind);
  document.addEventListener("keydown",e=>{
    if(!active || el("guide").open || el("pauseMenu").open || e.ctrlKey || e.metaKey || e.altKey)return;
    if(e.key==="Escape"){e.preventDefault();sessions.openMenu();return;}
    if(e.code==="Space" && e.target.tagName!=="BUTTON"){e.preventDefault();if(!e.repeat)el("play").click();}
    else if(e.key==="."){e.preventDefault();el("step").click();}
    else if(e.key.toLowerCase()==="r"&&!e.repeat)rewind();
    else if(/^[1-9]$/.test(e.key))select(Number(e.key)-1);
    else if(e.target===canvas){
      const offsets={ArrowUp:[0,-1],ArrowDown:[0,1],ArrowLeft:[-1,0],ArrowRight:[1,0]};
      if(e.key in offsets && mode==="pan"){e.preventDefault();const [dx,dy]=offsets[e.key];camera.fit=false;camera.x=clamp(camera.x+dx*8,0,W);camera.y=clamp(camera.y+dy*8,0,H);updateCamera();}
      else if(e.key in offsets){e.preventDefault();const [dx,dy]=offsets[e.key];point={x:Math.max(0,Math.min(W-1,point.x+dx)),y:Math.max(0,Math.min(H-1,point.y+dy))};cursor.style.display="block";pointer();}
      if(e.key==="Enter" && mode==="draw"){e.preventDefault();apply(point,point);}
    }
  });
  document.addEventListener("keyup",e=>{if(e.key.toLowerCase()==="r")stopRewind();});
  const sessions=manageSessions(sim,{
    enter(fromSave){
      active=true;paused=fromSave;rewinding=false;
      point={x:sim.spawn_x(),y:sim.spawn_y()};cursor.style.display="none";
      select(0);setRadius(4);home();render=landscape(sim,W,H);sync();
      last=performance.now();acc=0;
    },
    leave(){active=false;paused=true;rewinding=false;},
    pause(){beforeMenu=paused;paused=true;rewinding=false;sync();},
    resume(){paused=beforeMenu;last=performance.now();acc=0;sync();}
  });
  let last=performance.now(),acc=0;
  function frame(now){
    acc+=Math.min(100,now-last);last=now;
    if(acc>=1000/30){
      while(acc>=1000/30){
        acc-=1000/30;
        if(rewinding)sim.seek(Math.max(sim.oldest(),sim.tick()-3));
        else if(!paused)sim.advance();
      }
      if(rewinding||!paused)sync();
    }
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
}
drawTitle();
start().catch(err=>{el("titleError").textContent="Could not start the simulation. "+err.message;console.error(err);});
