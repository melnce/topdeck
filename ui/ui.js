// Topdeck: a private practice table. Serve this folder and open index.html; there is no build step.
// art.js paints the card pictures and reads the player's own. engine.js is a copy of ../engine/dist/engine.js.
// The table. Draws view(), shows the decision's options, calls act(). No rules here.
// Format: /mnt/project-files/mtg/ENGINE_FORMAT.md
{
const $=s=>document.querySelector(s),$$=s=>[...document.querySelectorAll(s)];
const esc=s=>String(s??'').replace(/[&<>"']/g,c=>'&#'+c.charCodeAt(0)+';');
const calm=matchMedia('(prefers-reduced-motion:reduce)').matches;
const ME=0,FOE=1;
const STEPS=[['upkeep','Upkeep'],['draw','Draw'],['main1','Main'],['combat_begin','Combat'],['attackers','Attack'],['blockers','Block'],['damage','Damage'],['main2','Main 2'],['end','End']];
const NORM={mulligan:'upkeep',untap:'upkeep',combat_end:'damage',cleanup:'end'};
let eng,CARDS={},TEXTS={},g,v,last={},back=[],cancel=null,blocker=null,timer=0,inspectT=0,drag=null,mouse=null,sig='';
let prefs={pace:'1',level:'normal',sound:true,full:false,smooth:true,stops:[['main1','main2'],[]]};
try{prefs={...prefs,...JSON.parse(localStorage.mtgTable2||'{}')}}catch{}
const save=()=>{try{localStorage.mtgTable2=JSON.stringify(prefs)}catch{}};
const step=()=>NORM[v.step]||v.step;

/* ---- cards ---- */
const info=c=>{const i=CARDS[c.name]||{},T=c.types||i.types||[],S=c.subtypes||i.subtypes||[];return{...i,...c,cost:c.cost??i.cost??'',text:c.text||i.text||TEXTS[c.name]||NOTES[c.name]||'',types:T.join(' ')+(S.length?' — '+S.join(' '):''),T}};
const cost=s=>`<span class="cost">${(s.match(/\{[^}]+\}/g)||[]).map(x=>{const k=x.slice(1,-1),H={W:'#fff3bd',U:'#a5d9ec',B:'#c3b2cb',R:'#f6a083',G:'#a9d596'};if(k.includes('/'))return`<i class="two" title="${esc(k)}" style="font-size:.86em;color:transparent;background:linear-gradient(135deg,${H[k[0]]||'#ddd6c8'} 50%,${H[k[2]]||'#ddd6c8'} 50%)">.</i>`;return`<i class="${esc(k[0])}">${sym(k)||esc(k)}</i>`}).join('')}</span>`;
const KW={flying:'M2 9Q8 2 10 8Q12 2 18 9Q13 8 10 14Q7 8 2 9Z',haste:'M11 1L4 11H9L8 19L16 8H11Z','first strike':'M10 1L13 12H11V19H9V12H7Z','double strike':'M6 1L8 12V19H4V12ZM14 1L16 12V19H12V12Z',trample:'M2 4H18L13 10H16L10 18L4 10H7Z',vigilance:'M1 10Q10 1 19 10Q10 19 1 10ZM10 7A3 3 0 1 0 10 13A3 3 0 1 0 10 7Z',lifelink:'M10 18Q-2 8 5 3Q9 2 10 6Q11 2 15 3Q22 8 10 18Z',deathtouch:'M10 1Q17 10 15 14A5 5 0 0 1 5 14Q3 10 10 1Z',reach:'M8 19V9L3 11L10 1L17 11L12 9V19Z',hexproof:'M10 1L18 5V10Q17 16 10 19Q3 16 2 10V5Z',ward:'M10 1L18 5V10Q17 16 10 19Q3 16 2 10V5Z',menace:'M2 3L8 8L10 4L12 8L18 3L15 17H5Z',defender:'M3 2H17V18H3Z',indestructible:'M10 1L19 10L10 19L1 10Z',prowess:'M10 1L12 8L19 10L12 12L10 19L8 12L1 10L8 8Z'};
const kws=a=>a.length?`<span class="kw">${a.filter(k=>KW[k.toLowerCase()]).slice(0,4).map(k=>`<svg viewBox="0 0 20 20"><title>${esc(k)}</title><path fill="#fbf1dc" fill-rule="evenodd" d="${KW[k.toLowerCase()]}"/></svg>`).join('')}</span>`:'';
const ptOf=c=>c.power==null?'':`<span class="pt ${c.damage?'hurt':c.power>c.basePower||c.toughness>c.baseToughness?'up':''}">${esc(c.power)}/${esc(c.toughness-(c.damage||0))}</span>`;
const cardHTML=(c0,cls='',st='',attr='')=>{if(c0.facedown)return`<div class="card down ${cls}" style="${st}" ${attr} aria-label="Face-down card">${BACK}</div>`;const c=info(c0),whole=cardPic(c);if(whole&&!c0.ability)return`<div class="card whole ${cls}" style="${st}" ${attr}><img src="${whole}" alt="${esc(c.name)}" draggable="false">${c0.basePower!=null&&(c0.power!==c0.basePower||c0.toughness!==c0.baseToughness||c0.damage)?ptOf(c):''}${c0.note?`<span class="note">${esc(c0.note)}</span>`:''}</div>`;return`<div class="card ${colourOf(c)} ${cls}" style="${st}" ${attr}><div class="in"><h3><span>${esc(c.name)}</span>${cost(c.cost)}</h3>${art(c)}<div class="ty">${esc(c.types)}</div><p class="tx">${rich(c.text)}</p></div>${ptOf(c)}${c0.note?`<span class="note">${esc(c0.note)}</span>`:''}</div>`};

const rich=s=>esc(s).replace(/&#123;([^&{}]+)&#125;|\{([^{}]+)\}/g,(_,a,b)=>{const k=a||b;return`<span class="pip ${/^[WUBRG]$/.test(k)?k:''}" title="${k}">${k==='T'?'↷':sym(k)||k}</span>`});
const say=l=>rich(l.replace(/^Player 1 goes/,'You go').replace(/^Player 1 (\w+?)s\b/,'You $1').replace(/Player 1/g,'you').replace(/Player 2/g,'Bot').replace(/^you/,'You'));
/* ---- scene: a painted ground per side, each in its land's material, split by a rift ---- */
const GROUND={R:[[34,14,13],[104,42,30],[168,82,48],[255,120,40]],W:[[92,66,38],[172,134,80],[214,180,120],[255,236,180]],U:[[8,38,54],[24,94,112],[74,152,158],[190,244,240]],G:[[18,42,24],[58,94,44],[112,140,66],[220,240,140]],B:[[18,14,24],[58,46,68],[98,82,108],[170,220,150]],C:[[40,42,48],[92,94,102],[140,142,148],[230,230,235]]};
function scene(mine,theirs){const W=880,H=560,c=document.createElement('canvas');c.width=W;c.height=H;const x=c.getContext('2d'),im=x.createImageData(W,H),px=im.data;
 const N=256,T=new Float32Array(N*N);let sd=9;for(let i=0;i<N*N;i++){sd=Math.imul(sd,1664525)+1013904223|0;T[i]=(sd>>>8)/16777216}
 const ns=(a,b)=>{const i=Math.floor(a),j=Math.floor(b);let u=a-i,w=b-j;u=u*u*(3-2*u);w=w*w*(3-2*w);const q=(m,n)=>T[((n&255)<<8)|(m&255)];return(q(i,j)*(1-u)+q(i+1,j)*u)*(1-w)+(q(i,j+1)*(1-u)+q(i+1,j+1)*u)*w};
 const fb=(a,b)=>ns(a,b)*.5+ns(a*2.1,b*2.1)*.25+ns(a*4.3,b*4.3)*.15+ns(a*9,b*9)*.1;
 const tile=(a,b)=>{let d=9,e=9;const i=Math.floor(a),j=Math.floor(b);for(let m=-1;m<2;m++)for(let n=-1;n<2;n++){const q=i+m,r=j+n,dx=q+T[((r&255)<<8)|(q&255)]-a,dy=r+T[(((r+91)&255)<<8)|((q+37)&255)]-b,t=dx*dx+dy*dy;if(t<d){e=d;d=t}else if(t<e)e=t}return Math.sqrt(e)-Math.sqrt(d)};
 const h=new Float32Array(W*H),vein=new Float32Array(W*H),sideY=new Float32Array(W);for(let i=0;i<W;i++)sideY[i]=H*.5+(ns(i/70,3)-.5)*26+(ns(i/14,8)-.5)*9;
 for(let j=0;j<H;j++)for(let i=0;i<W;i++){const k=j<sideY[i]?theirs:mine,f=fb(i/62,j/52),o=j*W+i;let z=f,g=0;
  if(k==='W'||k==='C'){const t=tile(i/74+f*.5,j/58);z=f*.45+Math.min(1,t*6)*.42}
  else if(k==='R'){const t=tile(i/96+f*1.1,j/74+f);z=f*.6+Math.min(1,t*5)*.35;g=Math.max(0,1-t*16)*Math.max(0,ns(i/90,j/90+40)*2-.75)}
  else if(k==='U'){const t=Math.abs(fb(i/46+4,j/30)-.5);z=f*.5+.25;g=Math.max(0,1-t*26)*.4}
  else{const t=fb(i/22+9,j/18);z=f*.6+t*.35;g=k==='B'?Math.max(0,f*1.6-1.02):0}
  h[o]=z;vein[o]=g}
 for(let j=0;j<H;j++)for(let i=0;i<W;i++){const o=j*W+i,d=j-sideY[i],P=GROUND[d<0?theirs:mine]||GROUND.C,z=h[o],l=(h[o]-(h[o-1-W]??z))*5.5,v=Math.max(0,Math.min(1,z*1.15-.1)),a=v<.5?P[0]:P[1],b=v<.5?P[1]:P[2],t=v<.5?v*2:v*2-1,g=vein[o],dx=(i/W-.5)*2,dy=(j/H-.5)*2,vg=1-.5*Math.min(1,(dx*dx*.75+dy*dy*.5)),rf=Math.max(0,1-Math.abs(d)/9),lip=d>0&&d<14?(1-d/14)*.35:0;
  for(let q=0;q<3;q++){let y=(a[q]+(b[q]-a[q])*t)*(.86+l)*vg;y+=(P[3][q]-y)*g*.85;y*=1+lip;y*=1-rf*.85;px[o*4+q]=y+(T[(i*7+j*131+q)&65535]-.5)*9}px[o*4+3]=255}
 x.putImageData(im,0,0);const S=$('#scene');S.innerHTML='<div id="lightF"></div><div id="lightN"></div>';S.style.backgroundImage=`url(${c.toDataURL('image/jpeg',.9)})`;ember.col=(GROUND[mine]||GROUND.C)[3]}
// The half of the player whose turn it is stands in the light.
function sky(){document.body.classList.toggle('mine',v.active===ME)}

/* ---- decision helpers ---- */
const D=()=>v?.winner===null&&v.decision?.player===ME&&v.decision.options?v.decision:null;
const optsFor=id=>(D()?.options||[]).filter(o=>v.decision.kind==='blockers'&&blocker!=null?o.type==='block'&&o.card===blocker&&o.target===id:v.decision.kind==='target'?(o.target??o.card)===id:o.card===id);
const glow=id=>{const o=optsFor(id);return o.some(x=>x.type!=='mana')};
const find=t=>D()?.options.find(o=>o.type===t);
const onTable=()=>new Set([...v.battlefield.map(c=>c.id),...(v.players[ME].hand||[]).map(c=>c.id)]);

/* ---- draw ---- */
function rects(){const m={};$$('[data-id]').forEach(e=>m[e.dataset.id]??=e.getBoundingClientRect());return m}
function pile(p,k,n,c,top){if(top)return`<div class="pile lib top ${glow(top.id)?'can':''}" data-id="${top.id}" ${glow(top.id)?'':`data-lib="${p}"`} tabindex="0" role="button" aria-label="Top of your library: ${esc(top.name)}, ${n} cards"><span style="--d:${Math.min(6,Math.ceil(n/8))}px">${art(info(top))}</span><b>${n}</b></div>`;return`<button class="pile ${k}" data-${k==='lib'?'lib':'gy'}="${p}" aria-label="${k==='lib'?'Library':'Graveyard'}, ${n} cards" title="${k==='lib'?'Library':'Graveyard and exile'}"><span style="--d:${Math.min(6,Math.ceil(n/8))}px">${c?art(info(c)):k==='lib'?BACK:''}</span><b>${n}</b></button>`}
const BACK='<svg viewBox="0 0 50 70" preserveAspectRatio="none"><path fill="#15443f" d="M0 0H50V70H0Z"/><path fill="none" stroke="#e7b26a" stroke-width="1.6" d="M4 4H46V66H4ZM25 9L41 35L25 61L9 35ZM25 20L34 35L25 50L16 35Z"/><circle cx="25" cy="35" r="4" fill="#e7b26a"/></svg>';
function plate(p){const P=v.players[p],can=optsFor('p'+p).length,c=v.combat,inc=v.active!==p&&/attackers|blockers/.test(v.step)?c.filter(x=>x.defending==='player'&&!x.blockers.length).reduce((n,x)=>n+(v.battlefield.find(b=>b.id===x.attacker)?.power||0),0):0;
 const e=$(p===ME?'#me':'#foe');e.className='plate'+(v.winner===null&&v.decision?.player===p?' prio':'')+(can?' can':'')+(P.life<=5?' low':'')+(inc||P.poison||Object.values(P.mana).some(Boolean)?' talk':'');e.dataset.id='p'+p;can?e.tabIndex=0:e.removeAttribute('tabindex');
 const mana=Object.entries(P.mana).filter(([,n])=>n).map(([k,n])=>cost(`{${k}}`.repeat(Math.min(n,8)))).join('');
 e.innerHTML=`<div class="face">${deckOf[p]?art(hero(deckOf[p])):''}</div><span class="life">${esc(P.life)}</span><div class="who"><b>${p===ME?'You':'Bot'}</b>${inc?`<span class="to">${P.life-inc} ${v.step==='blockers'?'after combat':'if unblocked'}</span>`:`<small>${P.poison?P.poison+' poison':''}</small>`}${mana?`<span class="float">${mana}</span>`:''}</div>`;
 $(p===ME?'#mypiles':'#foepiles').innerHTML=pile(p,'lib',P.library,null,P.libraryTop)+pile(p,'gyard',P.graveyard.length,P.graveyard.at(-1))}
const hero=d=>{const L=d.cards.map(c=>info({name:c.name})),mv=c=>(c.cost.match(/\{/g)||[]).length;return L.filter(c=>/Creature/.test(c.types)).sort((a,b)=>/Legend/.test(b.types)-/Legend/.test(a.types)||mv(b)-mv(a))[0]||L[0]};
const isLand=c=>c.types.includes('Land')&&!c.types.includes('Creature');
function perm(c0,n,k,ids){const c=info(c0),ct=Object.entries(c0.counters||{}).filter(([t,x])=>x&&t!=='loyalty'&&t!=='lore').map(([t,x])=>t==='+1/+1'?'+'+x:/^[+-]/.test(t)?x+'×'+t:x+' '+t);if(c0.loyalty!=null)ct.unshift((innerWidth<561?'':'Loyalty ')+c0.loyalty);const lore=(c0.subtypes||[]).includes('Saga')?c0.counters?.lore||0:-1;const at=v.battlefield.filter(b=>b.attachedTo===c0.id).length;
 const land=isLand(c0);return`<div class="perm ${land?'land':''} ${colourOf(c)} ${c0.tapped?'tap':''} ${c0.sick?'sick':''} ${c0.attacking?'att':''} ${glow(c0.id)?'can':''} ${blocker===c0.id||(c0.attacking&&c0.controller===ME&&D()?.kind==='attackers')?'sel':''}" data-id="${c0.id}" data-all="${(ids||[c0.id]).join(' ')}" style="--n:${n};--k:${Math.min(k,4)-1}" ${glow(c0.id)?'tabindex="0" role="button"':''} aria-label="${esc(c.name+(c0.power!=null?', '+c0.power+'/'+c0.toughness:'')+(c0.tapped?', tapped':''))}"><div class="in">${art(c)}<span class="nm">${esc(c.name)}</span>${land?sym(colourOf(c)):kws(c0.keywords||[])}</div>${c0.tapped&&!land?'<span class="tp" title="Tapped">↷</span>':''}${ptOf(c)}${ct.length||at?`<span class="ct">${esc(ct.join(', ')+(at?' +'+at+' attached':''))}</span>`:''}${k>1?`<span class="cnt">${k}</span>`:''}${lore>=0?`<span class="saga" aria-label="Chapter ${lore}">${['I','II','III'].map((x,i)=>`<i class="${i+1===lore?'now':i<lore?'past':''}">${x}</i>`).join('')}</span>`:''}</div>`}
function row(el,list){const gr=[],by={};const many=1;for(const c of list){const k=many&&isLand(c)?c.name+c.tapped+glow(c.id):null;if(k&&by[k]){by[k].k++;by[k].ids.push(c.id)}else{const e={c,k:1,ids:[c.id]};gr.push(e);if(k)by[k]=e}}el.innerHTML=gr.map(e=>perm(e.c,Math.max(gr.length,el.classList.contains('tall')?1:el.classList.contains('small')?4:3),e.k,e.ids)).join('')}
function landMin(){return innerWidth<=560?30:innerWidth<=900?40:56}
function fitLands(el,p){if(!el)return;const face=$(p===ME?'#me':'#foe')?.querySelector('.face');el.classList.remove('tight');el.style.setProperty('--land-pack','1');if(!face||!el.children.length)return;const limit=face.getBoundingClientRect().left-6,minW=landMin();for(let n=0;n<28;n++){const last=el.lastElementChild;if(!last)break;if(last.getBoundingClientRect().right<=limit)return;const pack=parseFloat(getComputedStyle(el).getPropertyValue('--land-pack'))||1;if(pack*92>minW){el.style.setProperty('--land-pack',String(pack*.94));continue}el.classList.add('tight');if(last.getBoundingClientRect().right<=limit)return}}
function fitRest(el,p,half){if(!el)return;const face=$(p===ME?'#me':'#foe')?.querySelector('.face');el.style.marginLeft='';el.style.removeProperty('--rest-max');if(!face)return;const left=face.getBoundingClientRect().right+6,rowL=el.getBoundingClientRect().left;el.style.marginLeft=Math.max(0,left-rowL)+'px';let maxW=innerWidth-left-14;const edge=half.querySelector('.edge:not(:empty)');if(edge?.children.length){const er=edge.getBoundingClientRect(),rr=el.getBoundingClientRect();if(rr.top<er.bottom-4&&rr.bottom>er.top+4)maxW=Math.min(maxW,er.left-left-6)}el.style.setProperty('--rest-max',maxW+'px')}
function fitEdge(half,edge,front,c){if(!edge)return;if(!c){half.style.removeProperty('--z3-w');half.style.removeProperty('--z3-h');half.style.removeProperty('--edge-gap');edge.classList.remove('tight');return}const W=innerWidth;let zw,creW=front?.querySelector('.perm')?.getBoundingClientRect().width||90;if(W>900){zw=c<=2?creW:Math.min(creW,half.clientWidth*.44);half.style.setProperty('--edge-gap','14px');edge.classList.toggle('tight',c>1&&c*zw+(c-1)*14>half.clientWidth*.92)}else if(W>560){zw=Math.min(90,creW||90);if(c>1){edge.classList.add('tight');half.style.setProperty('--edge-gap',zw*.6+'px')}else{edge.classList.remove('tight');half.style.setProperty('--edge-gap','14px')}}else{zw=48;half.style.setProperty('--edge-gap','14px');edge.classList.toggle('tight',false)}half.style.setProperty('--z3-w',zw+'px');half.style.setProperty('--z3-h',Math.max(zw,zw*1.16)+'px')}
function fitHalf(half,p,P,c){fitLands($(`[data-r="${P}1"]`),p);fitEdge(half,$(`[data-r="${P}3"]`),$(`[data-r="${P}0"]`),c);fitRest($(`[data-r="${P}2"]`),p,half);if(innerWidth>560&&innerWidth<=900&&c>1)fitEdge(half,$(`[data-r="${P}3"]`),$(`[data-r="${P}0"]`),c)}
function rowFitSig(P){return[0,1,2,3].map(k=>$(`[data-r="${P}${k}"]`)?.querySelectorAll('.perm').length||0).join('.')+'-'+(innerWidth|0)}
function draw(events=[]){
 const old=rects(),was=snap(),foc=document.activeElement?.dataset?.id;v=g.view(ME);hideInspect();$('#menu').hidden=true;
 if(D()?.kind!=='blockers')blocker=null;
 plate(ME);plate(FOE);{const n=Math.min(v.players[FOE].handCount,10);$('#backs').dataset.n=v.players[FOE].handCount;$('#backs').innerHTML=[...Array(n)].map((_,i)=>`<i style="--r:${(i-(n-1)/2)*-4}deg;--y:${-Math.abs(i-(n-1)/2)*2}px">${BACK}</i>`).join('')}
 // Back row: lands left, portrait middle, artifacts and enchantments right. Front row: creatures, with Sagas and planeswalkers at the right end.
 let z3=0,z3m=0;for(const p of[ME,FOE]){const Z=[[],[],[],[]],P=p===ME?1:0;for(const c of v.battlefield)if(c.controller===p){const t=c.types;Z[t.includes('Creature')?0:t.includes('Land')?1:t.includes('Planeswalker')||c.subtypes.includes('Saga')?3:2].push(c)}
  Z[3].sort((a,b)=>((a.subtypes||[]).includes('Saga')?1:0)-((b.subtypes||[]).includes('Saga')?1:0));
  if(Z[3].length)z3=1;z3m=Math.max(z3m,Z[3].length);const half=$(`#${p===ME?'near':'far'}`);half.style.setProperty('--c',Z[3].length);Z.forEach((L,k)=>{const e=$(`[data-r="${P}${k}"]`);if(k===3)e.style.setProperty('--c',L.length);else if(k===1)e.style.setProperty('--c',L.length);else e.style.setProperty('--c',Math.min(L.length,3));row(e,L)})
  const fitSig=`${P}-${rowFitSig(P)}`;if(half.dataset.fitSig!==fitSig){half.dataset.fitSig=fitSig;const z3n=$(`[data-r="${P}3"]`)?.querySelectorAll('.perm').length||0;fitHalf(half,p,P,z3n)}}
 $('#board').style.setProperty('--c-max',z3m);$('#board').classList.toggle('has-z3',!!z3);
 const H=[...(v.players[ME].hand||[]),...v.players.flatMap(P=>[...P.exile.map(c=>({...c,note:c.note||'from exile'})),...P.graveyard.map(c=>({...c,note:c.note||'from graveyard'}))]).filter(c=>D()?.kind==='priority'&&D().options.some(o=>o.card===c.id))];if(D()?.kind==='priority'){const seen=new Set([v.players[ME].libraryTop,...H,...v.battlefield,...v.stack].filter(Boolean).map(c=>c.id));for(const o of D().options)if(o.card!=null&&o.type!=='mana'&&!seen.has(o.card)){seen.add(o.card);H.push({id:o.card,name:o.name||o.label,note:'from elsewhere'})}}v.shown=H;
 $('#hand').innerHTML=H.map((c,i)=>{const d=i-(H.length-1)/2;return cardHTML(c,glow(c.id)?'can':'',`--n:${H.length};--r:${d*Math.min(3,18/H.length)}deg;--y:${d*d*Math.min(2.2,11/H.length)}px`,`data-id="${c.id}" tabindex="0" role="button" aria-label="${esc(c.name)}"`)}).join('');
 $('#stack').innerHTML=(v.stack.length?`<h3>${v.stack.length>1?'Top resolves first':v.stack[0].controller===ME?'You cast':'Bot casts'}</h3>`:'')+v.stack.map((x,i)=>{const c=info({name:x.name}),ab=x.kind==='ability';return`<div class="item ${x.controller===ME?'ours':'theirs'} ${ab?'ab':''} ${glow(x.id)?'can':''}" data-id="${x.id}" data-card="${esc(x.name)}" style="z-index:${i}" ${glow(x.id)?'tabindex="0" role="button"':''}>${cardHTML(ab?{name:x.name,text:x.text,cost:'',power:null,ability:1}:{name:x.name})}</div>`}).reverse().join('');$('#board').classList.toggle('combat',/attackers|blockers|damage|combat/.test(v.step));sky(); $('#steps').innerHTML=STEPS.map(([k,n])=>`<span data-k="${k}" class="${k===step()?'now':''} ${prefs.full||prefs.stops[v.active].includes(k)?'stop':''}">${k===step()&&innerWidth<=560?(v.active===ME?'Your turn: ':"Bot's turn: ")+n.toLowerCase():n}</span>`).join('');
 $('#hand').className=D()?.kind==='priority'?'mine':'';buttons();fly(old,events,was);arrows();setTimeout(arrows,300);outcome();if(v.decision?.player===ME||v.winner!==null)keep();
 $('#undo').disabled=!back.length;
 if(foc)$(`[data-id="${CSS.escape(foc)}"]`)?.focus({preventScroll:true});
 drive()}
let AC;function snd(k){if(!prefs.sound)return;try{AC??=new AudioContext;if(AC.state==='suspended'){AC.resume();}const t=AC.currentTime,S={land:[[150,90,.16,'triangle']],cast:[[330,520,.14,'sine'],[495,780,.2,'sine']],hit:[[170,45,.18,'sawtooth']],draw:[[700,900,.05,'triangle']],turn:[[392,392,.16,'sine'],[587,587,.3,'sine']],win:[[392,392,.2,'sine'],[494,494,.3,'sine'],[587,587,.5,'sine']],lose:[[300,220,.3,'sine'],[220,140,.6,'sine']]}[k];S.forEach(([a,b,d,w],i)=>{const o=AC.createOscillator(),v=AC.createGain(),s=t+i*.09;o.type=w;o.frequency.setValueAtTime(a,s);o.frequency.exponentialRampToValueAtTime(b,s+d);v.gain.setValueAtTime(.0001,s);v.gain.exponentialRampToValueAtTime(.07,s+.012);v.gain.exponentialRampToValueAtTime(.0001,s+d);o.connect(v).connect(AC.destination);o.start(s);o.stop(s+d+.02)})}catch{}}
function outcome(){const o=$('#over');if(v.winner===null){o.hidden=true;o.dataset.seen='';return}if(o.dataset.seen)return;o.dataset.seen=1;const won=v.winner===ME;o.className=won?'':'lost';snd(won?'win':'lose');
 o.innerHTML=`<h2>${v.winner==='draw'?'Draw':won?'Victory':'Defeat'}</h2><p>Turn ${esc(v.turn)}. You ${esc(v.players[ME].life)} life, bot ${esc(v.players[FOE].life)}.</p><div><button class="main">Play again</button><button>Take back my last choice</button><button>Look at the table</button></div>`;
 const b=o.querySelectorAll('button');b[0].onclick=()=>{o.hidden=true;dialogNew()};b[1].onclick=()=>{o.hidden=true;undo()};b[1].hidden=!back.length;b[2].onclick=()=>o.hidden=true;o.hidden=false;b[0].focus()}
// What stood on the table before the change, so cards that leave can still be seen leaving.
function snap(){const m={};if(!calm)$$('.perm').forEach(e=>{const r=e.getBoundingClientRect();m[e.dataset.id]={html:e.outerHTML,x:e.offsetWidth?r.x+(r.width-e.offsetWidth)/2:r.x,y:r.y+(r.height-e.offsetHeight)/2,w:e.offsetWidth,h:e.offsetHeight}});return m}
const ctr=r=>[r.x+r.width/2,r.y+r.height/2];
function fly(old,events,was={}){const ts=new Set(events.map(e=>e.t)),el=id=>$(`[data-id="${id}"]`),at=id=>{const e=el(id),r=e?.getBoundingClientRect();return r?.width?ctr(r):old[id]?ctr(old[id]):null};
 if(ts.has('cast'))snd('cast');else if(events.some(e=>e.t==='move'&&e.to==='battlefield'))snd('land');else if(events.some(e=>e.t==='move'&&e.from==='library'))snd('draw');
 if(events.some(e=>e.t==='step'&&e.step==='upkeep'))snd('turn');
 if(!calm)$$('[data-id]').forEach(e=>{const id=e.dataset.id;if(id[0]==='p'||e.classList.contains('pile'))return;let o=old[id];const r=e.getBoundingClientRect(),c=v.battlefield.find(b=>b.id==id)||v.stack.find(b=>b.id==id);
  if(!o){if(!Object.keys(old).length)return;o=(c?.controller===FOE?$('#backs'):c?$('#me'):$('#mypiles')).getBoundingClientRect();if(!o.width)o=$('#foe').getBoundingClientRect()}
  const dx=o.x+o.width/2-r.x-r.width/2,dy=o.y+o.height/2-r.y-r.height/2;if(Math.abs(dx)+Math.abs(dy)<3)return;const landing=!was[id]&&e.classList.contains('perm'),sc=String(Math.max(.3,Math.min(2,o.width/r.width)));
  e.animate(landing?[{translate:`${dx}px ${dy}px`,scale:sc,zIndex:9},{translate:'0 -26px',scale:'1.22',offset:.7,zIndex:9},{translate:'0 0',scale:'1',zIndex:9}]:[{translate:`${dx}px ${dy}px`,scale:sc},{translate:'0 0',scale:'1'}],{duration:landing?420:300,easing:'cubic-bezier(.2,.8,.3,1)'});
  if(landing)setTimeout(()=>{const q=e.isConnected&&e.getBoundingClientRect();if(q)FX.burst(q.x+q.width/2,q.bottom-6,[235,215,180],12,1.6)},330)});
 // damage: creatures lunge at what they hit, everything else throws a bolt
 const D=events.filter(e=>e.t==='damage'),n={},hitAt=calm?0:230;let big=0;
 D.forEach((e,i)=>{const to=at(e.target),from=at(e.source)||at('stack')||to;if(!to)return;const k=n[e.target]=(n[e.target]||0)+1,wait=Math.min(i,6)*70;if(e.target==='p0'||e.target==='p1')big+=e.amount;
  const s=el(e.source),beast=s?.classList.contains('perm')||was[e.source],show=()=>{snd('hit');pop('hit','-'+e.amount,to[0]+(k-1)*34,to[1]);FX.burst(...to,[255,190,110],16+e.amount*5,3);const t=el(e.target);t&&!calm&&t.animate([{filter:'brightness(2.4)'},{filter:'none'}],240)};
  if(calm)return show();
  if(beast&&v.step!=='main1'&&v.step!=='main2'){const dx=(to[0]-from[0])*.62,dy=(to[1]-from[1])*.62,key=[{translate:'0 0',zIndex:30},{translate:`${-dx*.08}px ${-dy*.08}px`,offset:.25,zIndex:30},{translate:`${dx}px ${dy}px`,offset:.5,zIndex:30,easing:'ease-out'},{translate:'0 0',zIndex:30}];s?.animate(key,{duration:460,delay:wait,easing:'ease-in'})}
  else FX.bolt(from,to,hitAt,wait);
  setTimeout(show,hitAt+wait)});
 if(big>=3&&!calm)setTimeout(()=>$('#table').animate([{translate:'0 0'},{translate:'7px -5px'},{translate:'-6px 4px'},{translate:'4px 3px'},{translate:'0 0'}],{duration:260}),hitAt);
 if(D.length)spotT=Math.max(spotT,Date.now()+(hitAt+380)*prefs.pace);
 // leaving the battlefield
 for(const e of events){if(e.t==='move'&&e.from==='battlefield'&&was[e.id]&&!el(e.id)?.classList.contains('perm')){const w=was[e.id],g=document.createElement('div');g.innerHTML=w.html;const q=g.firstChild;q.removeAttribute('data-id');q.removeAttribute('tabindex');q.classList.add('gone');q.style.cssText+=`;left:${w.x}px;top:${w.y}px;width:${w.w}px;height:${w.h}px`;document.body.append(q);
   q.animate([{opacity:1,filter:'brightness(1)',scale:'1'},{opacity:1,filter:'brightness(2.2) saturate(.3)',scale:'1.05',offset:.45},{opacity:0,filter:'brightness(3) saturate(0)',scale:'.86'}],{duration:620,delay:D.length?hitAt:0,fill:'both'}).onfinish=()=>q.remove();setTimeout(()=>FX.burst(w.x+w.w/2,w.y+w.h/2,[200,190,210],22,2),D.length?hitAt+260:200)}
  if(e.t==='life'&&e.amount>0){const a=at('p'+e.player);if(a){pop('hit up','+'+e.amount,a[0]+30,a[1]-10);if(!calm)FX.burst(...a,[150,255,180],14,1.4)}}
  if(e.t==='counters'&&e.amount>0){const a=at(e.id);if(a&&!calm)FX.burst(...a,[255,230,140],12,1.3)}
  if(e.t==='resolve'&&old[e.id]&&!calm)FX.burst(...ctr(old[e.id]),[170,240,255],18,2);
  if(e.t==='step'&&e.step==='upkeep')pop('say'+(e.active===ME?'':' bot'),e.active===ME?'Your turn':"Bot's turn")}}
// Light effects on one canvas that only runs while something is in the air.
const ember={col:[255,200,120]};
const FX=(()=>{let c,x,L=[],on=0;const go=()=>{if(on)return;on=1;let t0=performance.now();requestAnimationFrame(function f(t){const dt=Math.min(40,t-t0)/16;t0=t;x.clearRect(0,0,c.width,c.height);x.globalCompositeOperation='lighter';
   L=L.filter(p=>{if(p.wait>0){p.wait-=dt*16;return 1}p.a-=dt*p.f;if(p.to){p.t+=dt*16/p.ms;const q=Math.min(1,p.t),X=p.x+(p.to[0]-p.x)*q,Y=p.y+(p.to[1]-p.y)*q-Math.sin(q*Math.PI)*40;for(let i=0;i<4;i++)L.length<500&&p.add.push({x:X,y:Y,vx:(Math.random()-.5)*1.6,vy:(Math.random()-.5)*1.6,a:1,f:.05,r:7-i,c:[255,170,80]});dot(X,Y,22,[255,240,200],1);return p.t<1}
    p.x+=p.vx*dt;p.y+=p.vy*dt;p.vx*=.96;p.vy=p.vy*.96+.03*dt;if(p.a<=0)return 0;dot(p.x,p.y,p.r*(.4+p.a*.6),p.c,p.a);return 1}).concat(add.splice(0));
   if(L.length)requestAnimationFrame(f);else{on=0;x.clearRect(0,0,c.width,c.height)}})};const add=[];
  const dot=(X,Y,r,k,a)=>{const g=x.createRadialGradient(X,Y,0,X,Y,r);g.addColorStop(0,`rgba(${k},${a})`);g.addColorStop(1,`rgba(${k},0)`);x.fillStyle=g;x.fillRect(X-r,Y-r,r*2,r*2)};
  const size=()=>{c??=$('#fx');x??=c.getContext('2d');if(c.width!==innerWidth||c.height!==innerHeight){c.width=innerWidth;c.height=innerHeight}};
  return{burst(X,Y,k,n,s){if(calm)return;size();for(let i=0;i<n;i++){const a=Math.random()*6.3,w=(.4+Math.random())*s;L.push({x:X,y:Y,vx:Math.cos(a)*w*1.7,vy:Math.sin(a)*w*1.7-.4,a:1,f:.02+Math.random()*.02,r:5+Math.random()*6,c:k})}go()},
   bolt(a,b,ms,wait){if(calm||!a)return;size();L.push({x:a[0],y:a[1],to:b,t:0,ms,wait,a:1,f:0,add});go()}}})();
function pop(cls,t,x,y){const e=document.createElement('div');e.className=cls;e.textContent=t;if(x!=null)e.style.cssText=`left:${x}px;top:${y}px`;document.body.append(e);e.animate([{opacity:0,scale:calm?'1':'.6'},{opacity:1,scale:'1',offset:.2},{opacity:1,offset:.7},{opacity:0}],{duration:cls[0]==='s'?1150:950}).onfinish=()=>e.remove()}
const mid=s=>{const e=$(`[data-id="${s}"]`);if(!e)return null;const r=e.getBoundingClientRect();return[r.x+r.width/2,r.y+r.height/2]};
function arrows(){const L=[];const add=(a,b,c)=>{if(a&&b){const mx=(a[0]+b[0])/2,my=(a[1]+b[1])/2-Math.min(70,Math.hypot(b[0]-a[0],b[1]-a[1])*.18);L.push(`<path class="a" d="M${a}Q${mx} ${my} ${b}" stroke="#2a1310" style="stroke-width:9"/><path class="a" d="M${a}Q${mx} ${my} ${b}" stroke="${c}" marker-end="url(#tip)"/>`)}};
 for(const x of v.stack)for(const t of x.targets||[])add(mid(x.id),mid(t),'#8fd4ff');
 for(const c of v.battlefield)if(c.blocking)add(mid(c.id),mid(c.blocking),'#ff7d68');
 if(D()?.kind==='target'&&mouse)add(mid(v.decision.source),mouse,'#fffdf0');
 if(blocker!=null&&mouse)add(mid(blocker),mouse,'#fffdf0');
 $('#arrows g').innerHTML=L.join('')}

/* ---- prompt and buttons ---- */
const toggleAll=t=>{let o,n=0;while((o=find(t))&&n++<99){g.act(o.i);v=g.view(ME)}draw()};
// Arena's pass turn: 'turn' skips to the next turn, 'resp' also stops when the bot casts something you can answer.
let passing=null,fc=0;
function passTurn(how){passing=passing?null:{how,turn:v.turn};draw()}
// The engine plays many quick games from here and scores each option.
function hint(){const d=D();if(!d)return;const b=$('#hint');if(!b.hidden){b.hidden=true;$$('.best').forEach(e=>e.classList.remove('best'));return}
 b.hidden=false;b.innerHTML='<p>Playing it out…</p>';setTimeout(()=>{let R;try{R=g.analyze({sims:400})}catch(e){b.innerHTML='<p>No hint for this choice.</p>';return}
  R=R.filter(r=>d.options.find(o=>o.i===r.i)?.type!=='mana').sort((a,b)=>b.score-a.score).slice(0,3);
  b.innerHTML='<p>Rough win chance, from quick games that guess the bot\'s hidden cards</p>'+R.map(r=>`<div><span>${rich(r.label)}</span><b>${Math.round(r.score*100)}%</b><i style="width:${Math.round(r.score*100)}%"></i></div>`).join('');
  const o=d.options.find(o=>o.i===R[0]?.i),id=o?.type==='target'?o.target:o?.card;if(id!=null)$(`[data-id="${id}"]`)?.classList.add('best')},30)}
$('#hintb').onclick=hint;
function buttons(){$('#hint').hidden=true;$('#hintb').disabled=!D()||v.winner!==null;if(passing&&passing.turn!==v.turn)passing=null;if(fc&&fc!==v.turn)fc=0;
 $('#mode').textContent=passing?'Passing this turn':prefs.full?'Full control, locked':fc?'Full control this turn':'';
const d=D(),B=[];let p='';
 if(v.winner!==null){p=v.winner==='draw'?'The game is a draw.':v.winner===ME?'You won.':'The bot won.';B.push(['Play again',()=>dialogNew(),1])}
 else if(!d)p=v.decision?.kind==='priority'&&v.active===ME?'The bot may respond.':'The bot is playing.';
 else if(d.kind==='priority'){const ps=find('pass'),top=v.stack.at(-1),mine=v.active===ME;p=top?`${top.controller===ME?'Your':"The bot's"} ${top.name} is on the stack.`:'';
  if(ps)B.push([top?'Resolve':mine?{main1:'To combat',main2:'End turn'}[v.step]||'Next':'Pass',()=>act(ps),1]);if(ps&&!top&&!(mine&&v.step==='main2'))B.push([mine?'End turn':'Pass turn',()=>passTurn('turn')])}
 else if(d.kind==='attackers'){const on=v.battlefield.filter(c=>c.controller===ME&&c.attacking).length,dn=find('done');
  if(on){B.push([on===1?'1 attacker':on+' attackers',()=>act(dn),1],['Cancel attacks',()=>toggleAll('unattack')])}else B.push(['All attack',()=>toggleAll('attack'),1],['No attacks',()=>act(dn)])}
 else if(d.kind==='blockers'){const n=v.battlefield.filter(c=>c.controller===ME&&c.blocking).length,dn=find('done');p=blocker!=null?'Choose the attacker to block.':'';
  if(dn)B.push([n?n===1?'1 blocker':n+' blockers':'No blocks',()=>act(dn),1]);if(blocker!=null)B.push(['Cancel',()=>{blocker=null;draw()}]);else if(n)B.push(['Cancel blocks',()=>toggleAll('unblock')])}
 else if(long(d)){p=d.prompt;B.push(['Choose',()=>longList(d),1])}
 else{p=d.prompt;const T=onTable();for(const o of d.options){const shown=(d.kind==='target'&&(typeof o.target==='string'||T.has(o.target)||v.stack.some(x=>x.id===o.target)))||(d.kind==='choose_card'&&T.has(o.card));if(!shown&&!(d.kind==='choose_card'&&o.card!=null))B.push([o.label,()=>act(o),o.type==='done'||o.type==='keep'])}
  if(d.kind==='choose_card'&&d.options.some(o=>o.card!=null&&!T.has(o.card)))B.push(['Choose cards',()=>picker(),1])}
 if(cancel!=null&&d&&d.kind!=='priority')B.push(['Cancel',doCancel]);
 $('#prompt').textContent=p;const b=$('#btns');b.replaceChildren(...B.map(([t,f,m])=>{const e=document.createElement('button');e.textContent=t;e.onclick=f;if(!m)return e;e.className='main';return e}));
 const f=$('#feed');f.innerHTML=v.log.slice(-40).map(l=>`<p class="${/^Turn \d/.test(l)?'t':''}">${say(l)}</p>`).join('');f.scrollTop=f.scrollHeight}

/* ---- acting ---- */
const remember=()=>{back.push(g.snapshot());if(back.length>120)back.shift()};
function act(o){const k=v.decision.kind;
 if(k==='priority'&&o.type!=='pass'){const t=g.snapshot();cancel=o.type==='cast'||o.type==='activate'?t:null;back.push(t)}else if(!/^(un)?(attack|block)$/.test(o.type)&&cancel==null)remember();
 let ev=g.act(o.i);if(g.events)ev=g.events(ME);blocker=null;if(g.view(ME).decision?.kind==='priority'||g.view(ME).decision?.player!==ME)cancel=null;draw(ev||[])}
function doCancel(){g.restore(cancel);cancel=null;back.pop();draw()}
function undo(){if(!back.length)return;passing=null;clearTimeout(timer);g.restore(back.pop());cancel=null;held=true;draw()}
let deckOf=[],held=false; // after an undo, wait for the player even where the table would pass for them
function drive(){clearTimeout(timer);if(v.winner!==null||!v.decision)return;
 const now=JSON.stringify([v.step,v.active,v.stack.length,v.battlefield.length]),moved=now!==sig;sig=now;
 if(v.decision.player!==ME){const wait=(spotT>Date.now()?spotT-Date.now():0)+(v.stack.length?850:moved?420:140)*prefs.pace;timer=setTimeout(()=>{const had=new Set([...v.battlefield,...v.stack].map(c=>c.id)),ev=g.act(g.bot({level:prefs.level})),n=g.view(ME),c=n.stack.find(x=>!had.has(x.id)&&x.controller===FOE&&x.kind==='spell')||n.battlefield.find(x=>!had.has(x.id)&&x.controller===FOE&&!x.token);if(c)spot(c,n.stack.includes(c));draw((g.events?g.events(ME):ev)||[])},wait);return}
 const d=D();if(d?.kind==='choose_card'&&!$('#dlg').open&&d.options.some(o=>o.card!=null&&!onTable().has(o.card)))return picker();
 if(passing&&d?.kind==='attackers'&&!held){timer=setTimeout(()=>{g.act(find('done').i);draw()},120);return}
 if(d&&long(d)&&!dlg.open)return longList(d);
 if(d?.kind==='mode'&&d.options.some(o=>o.card!=null)&&!dlg.open)return ask(d);
 if(d?.kind!=='priority'||held){held=false;passing=null;return}
 const can=d.options.some(o=>o.type!=='pass'&&o.type!=='mana'),top=v.stack.at(-1),st=step(),theirs=top&&top.controller!==ME;
 const want=passing?passing.how==='resp'&&theirs&&can:prefs.full||fc||(top?theirs&&can:prefs.stops[v.active].includes(st)&&(can||(v.active===ME&&st==='main1')));
 if(!want)timer=setTimeout(()=>{const ev=g.act(find('pass').i);draw((g.events?g.events(ME):ev)||[])},top?800:moved?220:30)}
let spotT=0,spotH=0;function spot(c,cast){const e=$('#spot'),ms=(cast?1400:900)*prefs.pace;spotT=Date.now()+ms*.7;e.innerHTML=`<p>Bot ${cast?'casts':'plays'}</p>`+cardHTML(c);if(!calm)e.animate([{opacity:0,translate:'0 -30px'},{opacity:1,translate:'0 0'}],{duration:180});clearTimeout(spotH);spotH=setTimeout(()=>e.innerHTML='',ms)}
function choose(id,el){const d=D();if(!d)return;
 if(d.kind==='blockers'){const un=d.options.find(o=>o.card===id&&o.undo);if(un)return act(un);if(blocker!=null){const o=optsFor(id)[0];if(o)return act(o);if(blocker===id){blocker=null;return draw()}}
  const o=d.options.filter(o=>o.type==='block'&&o.card===id);if(o.length===1)return act(o[0]);if(o.length){blocker=null;const keep=id;blocker=keep;draw()}return}
 const o=optsFor(id);if(!o.length){if(d.kind==='priority'&&el?.closest('#hand')){const w=why(v.shown.find(c=>c.id===id));if(w.length){hideInspect();tip(w,el)}}return}if(o.length===1)return act(o[0]);
 const m=$('#menu'),r=el.getBoundingClientRect();m.replaceChildren(...o.map(x=>{const b=document.createElement('button');b.innerHTML=rich(x.label);b.onclick=()=>act(x);b.onpointerenter=b.onfocus=()=>willTap(x);return b}));m.hidden=false;const q=m.getBoundingClientRect();m.style.left=Math.max(8,Math.min(innerWidth-q.width-8,r.x))+'px';m.style.top=Math.max(8,r.y-q.height-8)+'px';m.firstChild.focus()}
// Says why a card can't be used now, in the engine's words.
function why(c){if(!c||v.winner!==null||!g.why)return[];try{return g.why(c.id,ME)||[]}catch{return[]}}
let tipT=0;function tip(t,el){const e=$('#tip1'),r=el.getBoundingClientRect();e.innerHTML=t.map(x=>`<p>${rich(x[0].toUpperCase()+x.slice(1))}</p>`).join('');e.hidden=false;const q=e.getBoundingClientRect();e.style.left=Math.max(8,Math.min(innerWidth-q.width-8,r.x+r.width/2-q.width/2))+'px';e.style.top=Math.max(8,r.y-q.height-12)+'px';clearTimeout(tipT);tipT=setTimeout(()=>e.hidden=true,3200)}
const num=x=>/^\d+$/.test(x)?+x:x;

/* ---- pointer: tap, drag from hand, hold or hover to read ---- */
const hit=e=>e.target.closest?.('[data-id]');
document.addEventListener('pointerdown',e=>{if(!e.target.closest('#menu'))$('#menu').hidden=true;const el=hit(e);hideInspect();if(!el||e.button||e.target.closest('button'))return;const r=el.getBoundingClientRect();drag={el,id:num(el.dataset.id),x:e.clientX,y:e.clientY,ox:e.clientX-r.x,oy:e.clientY-r.y,hand:!!el.closest('#hand')};if(e.pointerType!=='mouse')inspectT=setTimeout(()=>{if(drag&&!drag.on){showInspect(el);drag.read=true}},380)});
document.addEventListener('pointermove',e=>{mouse=[e.clientX,e.clientY];if(D()?.kind==='target'||blocker!=null)arrows();
 if(drag){if(!drag.on&&Math.hypot(e.clientX-drag.x,e.clientY-drag.y)>9){clearTimeout(inspectT);if(drag.hand&&!drag.read){drag.on=true;willTap(drag.id);hideInspect();drag.el.classList.add('drag')}}if(drag.on){drag.el.style.left=e.clientX-drag.ox+'px';drag.el.style.top=e.clientY-drag.oy+'px'}return}
 if(e.pointerType==='mouse'){const el=hit(e);if(el!==showInspect.el){hideInspect();showInspect.el=el;willTap(el?.closest('#hand')?num(el.dataset.id):null);if(el&&el.dataset.id[0]!=='p')inspectT=setTimeout(()=>showInspect(el),el.closest('#hand')?160:320)}}});
document.addEventListener('pointerup',e=>{clearTimeout(inspectT);const d=drag;drag=null;if(!d)return;if(d.read)return hideInspect();
 if(d.on){const up=e.clientY<$('footer').getBoundingClientRect().top+10;if(!up||!glow(d.id))return draw();d.el.classList.remove('drag');
  const under=document.elementsFromPoint(e.clientX,e.clientY).find(x=>x.closest('[data-id]')&&!d.el.contains(x))?.closest('[data-id]');choose(d.id,d.el);
  if(under&&D()?.kind==='target'&&(under.id==='foe'||under.closest('#far')||under.closest('#stack'))){const t=optsFor(num(under.dataset.id))[0];if(t)act(t)}return}
 if(hit(e)===d.el)choose(d.id,d.el)});
document.addEventListener('pointercancel',()=>{clearTimeout(inspectT);if(drag?.on){drag=null;draw()}drag=null;hideInspect()});
document.addEventListener('contextmenu',e=>{const el=hit(e);if(!el)return;e.preventDefault();const c=cardOf(el);if(c&&!drag)full(c)});
const cardOf=el=>{const id=num(el.dataset.id);return v.battlefield.find(x=>x.id===id)||v.shown.find(x=>x.id===id)||(v.players[ME].libraryTop?.id===id&&v.players[ME].libraryTop)||(el.dataset.card&&{name:el.dataset.card})};
const full=c=>open(`<div class="full1">${cardHTML(c,'big')}<div><h2>${esc(c.name)}</h2><p>${rich(info(c).text)}</p><p><a href="https://scryfall.com/search?q=${encodeURIComponent('!"'+c.name+'"')}" target="_blank" rel="noopener">See the printed card on Scryfall</a></p>${CARDS[c.name]?.back?`<h2>${esc(CARDS[c.name].back)}</h2>${cardHTML({name:CARDS[c.name].back})}`:''}</div></div>${END}`);
function showInspect(el){if(!el.isConnected)return;const c=cardOf(el);if(!c)return;
 const st=[c.tapped&&'Tapped',c.sick&&'Cannot attack yet (arrived this turn)',c.damage&&c.damage+' damage marked',c.attachedTo&&'Attached to '+v.battlefield.find(b=>b.id===c.attachedTo)?.name,c.note,...(c.effects||[]).map(e=>e.from+': '+e.text)].filter(Boolean);if(el.closest('#hand')&&!glow(c.id)&&D()?.kind==='priority')st.push(...why(c).map(x=>x[0].toUpperCase()+x.slice(1)));
 const b=$('#inspect');b.innerHTML=cardHTML(c,'big')+(st.length?`<p class="state">${esc(st.join('. '))}</p>`:'');b.hidden=false;const r=el.getBoundingClientRect(),q=b.getBoundingClientRect(),inHand=el.closest('#hand'),aim=D()?.kind==='target'||blocker!=null;
 let x=inHand?r.x+r.width/2-q.width/2:r.right+14+q.width<innerWidth?r.right+14:r.x-q.width-14,y=inHand?r.y-q.height-22:r.y+r.height/2-q.height/2;
 if(aim){x=8;y=innerWidth>820?90:innerHeight}b.style.left=Math.max(8,Math.min(innerWidth-q.width-8,x))+'px';b.style.top=Math.max(8,Math.min(innerHeight-q.height-8,y))+'px'}
function hideInspect(){clearTimeout(inspectT);$('#inspect').hidden=true;showInspect.el=null}
document.addEventListener('keydown',e=>{if($('#dlg').open)return;const el=e.target.closest?.('[data-id]');
 if(e.key==='Enter'&&el&&e.target===el&&el.matches(':focus-visible')){e.preventDefault();choose(num(el.dataset.id),el)}
 else if(e.key==='Enter'&&e.target.tagName!=='BUTTON'){e.preventDefault();passTurn(e.shiftKey?'turn':'resp')}
 else if(e.key===' '&&e.target.tagName!=='BUTTON'){e.preventDefault();$('#btns .main')?.click()}
 else if(e.key==='Control'&&!e.repeat)ctrl=true;
 else if(e.key==='Escape'){if(cancel!=null)doCancel();else if(blocker!=null){blocker=null;draw()}$('#menu').hidden=true}
 else if(/^z$/i.test(e.key))undo();
 else if(/^h$/i.test(e.key))hint();
 else if(/^l$/i.test(e.key)&&!e.ctrlKey)stopsDlg();
 else if(/^q$/i.test(e.key)&&!e.repeat){if(Date.now()-lastQ<500)floatAll();lastQ=Date.now()}
 if(e.key!=='Control'&&e.key!=='Shift')ctrl=false});
let ctrl=false,lastQ=0;
document.addEventListener('keyup',e=>{if(e.key!=='Control'||!ctrl)return;ctrl=false;if(e.shiftKey){prefs.full=!prefs.full;save()}else if(prefs.full){prefs.full=false;save()}else fc=fc?0:v.turn;draw()});
function floatAll(){if(!D()?.options.some(o=>o.type==='mana'))return;remember();let o,n=0;while((o=D()?.options.find(o=>o.type==='mana'))&&n++<40){g.act(o.i);v=g.view(ME)}draw()}
// The lands the auto tapper would use, when the engine says.
function willTap(x){$$('.will').forEach(e=>e.classList.remove('will'));const o=x?.taps?x:x!=null&&(D()?.options||[]).find(o=>o.card===x&&o.taps);o&&o.taps.forEach(t=>$(`[data-all~="${t}"]`)?.classList.add('will'))}

// After a mouse click the keys belong to the game again, not to the button.
document.addEventListener('click',e=>{if(e.detail&&!dlg.open)e.target.closest('button')?.blur()});
/* ---- dialogs ---- */
const dlg=$('#dlg'),open=(h)=>{dlg.innerHTML=h;if(!dlg.open)dlg.showModal()};
dlg.addEventListener('click',e=>{if(e.target===dlg&&!dlg.dataset.must||e.target.closest('[data-close]'))dlg.close()});
const END='<div class="end"><button data-close>Close</button></div>';
$('#undo').onclick=undo;
$('#logb').onclick=()=>{open(`<h2>Game log</h2><ol>${v.log.map(l=>`<li class="${/^Turn \d/.test(l)?'t':''}">${say(l)}</li>`).join('')}</ol>${END}`);const o=$('#dlg ol');o.scrollTop=o.scrollHeight};
document.addEventListener('click',e=>{const b=e.target.closest('[data-gy]');if(!b)return;const p=+b.dataset.gy,P=v.players[p];open(`<h2>${p===ME?'Your':"The bot's"} graveyard</h2><div class="cards">${P.graveyard.map(c=>cardHTML(c)).join('')||'<p>Empty.</p>'}</div>${P.exile.length?`<h2>Exile</h2><div class="cards">${P.exile.map(c=>cardHTML(c)).join('')}</div>`:''}${END}`)});
document.addEventListener('click',e=>{const b=e.target.closest('[data-lib]');if(!b)return;const p=+b.dataset.lib,d=deckOf[p];open(`<h2>${esc(d.name)}</h2><p>The full list ${p===ME?'you':'the bot'} started with.</p><ul>${d.cards.map(c=>`<li>${c.count} ${esc(c.name)}</li>`).join('')}</ul>${END}`)});
$('#steps').onclick=e=>{const k=e.target.closest('[data-k]')?.dataset.k;if(k&&innerWidth>560){const a=prefs.stops[v.active],i=a.indexOf(k);i<0?a.push(k):a.splice(i,1);save();return draw()}stopsDlg()};
function stopsDlg(){open(`<h2>Where to stop</h2><p>As on Arena, the table passes for you everywhere else. It always asks when the bot casts something you can respond to.</p><div class="stops"><span></span><b>Your turn</b><b>Bot's turn</b>${STEPS.map(([k,n])=>`<span>${n}</span>`+[0,1].map(p=>`<label><input type="checkbox" id="s${p}${k}" aria-label="${n}, ${p?"bot's":'your'} turn" ${prefs.stops[p].includes(k)?'checked':''}></label>`).join('')).join('')}</div><label class="full"><input type="checkbox" id="full" ${prefs.full?'checked':''}>Full control: stop every time I get priority</label>${END}`);
 dlg.onchange=()=>{prefs={...prefs,full:$('#full').checked,stops:[0,1].map(p=>STEPS.map(s=>s[0]).filter(k=>$('#s'+p+k).checked))};save();draw()};dlg.onclose=()=>{dlg.onchange=dlg.onclose=null}}
function picker(){const d=D();dlg.dataset.must=1;open(`<h2>${esc(d.prompt)}</h2><div class="cards">${d.options.filter(o=>o.card!=null).map(o=>{const c=[...v.players.flatMap(P=>[...P.graveyard,...P.exile,...(P.hand||[])]),...v.battlefield].find(x=>x.id===o.card)||{name:o.name||o.label};return cardHTML(c,'can','',`data-o="${o.i}" tabindex="0" role="button" aria-label="${esc(o.label)}"`)}).join('')}</div><div class="end">${d.options.filter(o=>o.card==null).map(o=>`<button data-o="${o.i}">${esc(o.label)}</button>`).join('')}</div>`)}
const long=d=>d.kind==='mode'&&d.options.length>8;
function longList(d){dlg.dataset.must=1;open(`<h2>${esc(d.prompt)}</h2><input id="seek" type="search" placeholder="Search" aria-label="Search"><div class="long">${d.options.map(o=>`<button data-o="${o.i}">${rich(o.label)}</button>`).join('')}</div>`);const s=$('#seek');s.oninput=()=>$$('.long button').forEach(b=>b.hidden=!b.textContent.toLowerCase().includes(s.value.trim().toLowerCase()));s.onkeydown=e=>{if(e.key==='Enter')$$('.long button').find(b=>!b.hidden)?.click()}}
function ask(d){const o=d.options.find(o=>o.card!=null);dlg.dataset.must=1;open(`<h2>${esc(d.prompt)}</h2><div class="ask">${cardHTML(v.battlefield.find(c=>c.id===o.card)||{name:o.name})}<div class="go">${d.options.map(o=>`<button data-o="${o.i}">${rich(o.label)}</button>`).join('')}</div></div>`)}
const pickIt=e=>{const b=e.target.closest('[data-o]');if(!b)return;const o=D().options.find(x=>x.i===+b.dataset.o);delete dlg.dataset.must;dlg.close();act(o)};
dlg.addEventListener('click',pickIt);dlg.addEventListener('keydown',e=>{if(e.key==='Enter'&&e.target.matches('.card'))pickIt(e)});dlg.addEventListener('cancel',e=>{if(dlg.dataset.must)e.preventDefault()});
let picked=null;
function dialogNew(){const ds=eng.decks();picked=(picked||[0,1]).map(i=>Math.min(i,ds.length-1));
 const side=(i,n)=>{const d=ds[picked[i]],L=d.cards.map(c=>({...info({name:c.name}),count:c.count})),sp=L.filter(c=>!/Land/.test(c.types)),mv=c=>(c.cost.match(/\{([^}]+)\}/g)||[]).reduce((a,x)=>a+(x==='{X}'?0:+x.slice(1,-1)||(x==='{0}'?0:1)),0);
  const q=[1,2,3,4,5,6].map(k=>sp.filter(c=>Math.max(1,Math.min(6,mv(c)))===k).reduce((a,c)=>a+c.count,0)),m=Math.max(...q,1),top=hero(d);
  return`<div><label>${n}<select id="d${i}">${ds.map((x,j)=>`<option value="${j}" ${j===picked[i]?'selected':''}>${esc(x.name)}</option>`).join('')}</select></label><div class="deck ${esc(d.colors.length>1?'M':d.colors[0]||'C')}"><div class="hero">${art(top)}</div><div class="in"><div class="curve" aria-label="Mana curve">${q.map((x,k)=>`<span>${x||''}<i style="height:${x/m*38}px"></i>${k+1}${k===5?'+':''}</span>`).join('')}</div><ul>${[...sp.sort((a,b)=>mv(a)-mv(b)),...L.filter(c=>/Land/.test(c.types))].map(c=>`<li>${c.count} ${esc(c.name)}</li>`).join('')}</ul></div></div></div>`};
 dlg.className='wide';open(`<h2>New game</h2><div class="decks">${side(0,'Your deck')}${side(1,"Bot's deck")}</div><label class="full" for="lvl">Bot<select id="lvl" style="width:auto">${['easy','normal','hard'].map(x=>`<option value="${x}" ${x===prefs.level?'selected':''}>${x[0].toUpperCase()+x.slice(1)}</option>`).join('')}</select></label><label class="full"><input type="checkbox" id="smooth" ${prefs.smooth?'checked':''}>Smoother opening hands, as in Arena best of one</label><div class="end"><button data-close>Keep playing</button><button id="swap">Swap decks</button><button id="go" style="background:#a81c10">Start game</button></div>`);
 for(const i of[0,1])$('#d'+i).onchange=e=>{picked[i]=+e.target.value;dialogNew()};$('#lvl').onchange=e=>{prefs.level=e.target.value;save()};$('#smooth').onchange=e=>{prefs.smooth=e.target.checked;save()};$('#swap').onclick=()=>{picked.reverse();dialogNew()};
 $('#go').onclick=()=>{start(picked.map(i=>ds[i].id));dlg.close()}}
$('#opt').onclick=()=>{open(`<h2>Options</h2><label class="full"><input type="checkbox" id="snd" ${prefs.sound?'checked':''}>Sound</label><label class="pace" for="pace">Bot's pace<select id="pace">${[['1.7','Slow'],['1','Normal'],['.45','Fast']].map(([k,n])=>`<option value="${k}" ${k===prefs.pace?'selected':''}>${n}</option>`).join('')}</select></label><p>Tap or drag a card to play it. ${printed.on?'Card pictures come from Scryfall. Cards and art are © Wizards of the Coast; the artist is named on each card, which you see whole when you hover or hold':"The pictures are this table's own"}; Ctrl-click or right-click a card for a link to the printed one. Hold or hover to read it. The keys are Arena's: Space passes or resolves, Enter passes until you can respond, Shift+Enter passes the turn, Ctrl is full control, Z takes back, L shows the stops, H asks for a hint, Q twice taps all your mana.</p><p>Topdeck is an unofficial fan-made practice tool, not made or endorsed by Wizards of the Coast.</p><div class="end"><button id="lg">Game log</button><button id="pics">Card pictures</button><button id="where">Where to stop</button><button data-close>Close</button></div>`);$('#pace').onchange=e=>{prefs.pace=e.target.value;save()};$('#snd').onchange=e=>{prefs.sound=e.target.checked;save();snd('cast')};$('#lg').onclick=()=>$('#logb').click();$('#where').onclick=stopsDlg;$('#pics').onclick=()=>picsDlg()};
dlg.addEventListener('close',()=>dlg.className='');
$('#newb').onclick=dialogNew;
// Card pictures from the player's own computer.
function picsDlg(msg=''){const names=Object.keys(CARDS),have=new Set(ownPics()),miss=names.filter(n=>!have.has(n));
 open(`<h2>Card pictures</h2>${printed.here?`<label class="full"><input type="checkbox" id="prn" ${printed.on?'checked':''}>Show the printed cards, loaded from Scryfall</label>`:''}<p>Pick a folder of card pictures on this device. Name each file after its card, such as <b>Hired Claw.jpg</b>. Whole cards and plain pictures both work. They stay in this browser and are never uploaded.</p>${msg?`<p role="status"><b>${msg}</b></p>`:''}<p>${names.length-miss.length} of ${names.length} cards use your pictures.</p><div class="end" style="justify-content:flex-start"><label class="filebtn">Choose a folder<input type="file" id="picdir" webkitdirectory multiple></label><label class="filebtn">Choose files<input type="file" id="picfiles" accept="image/*" multiple></label></div>${miss.length?`<details><summary>Cards without one (${miss.length})</summary><ul>${miss.map(n=>`<li>${esc(n)}</li>`).join('')}</ul></details>`:''}<div class="end">${have.size?'<button id="picclear">Remove my pictures</button>':''}<button data-close>Close</button></div>`);
 if(printed.here)$('#prn').onchange=async e=>{e.target.disabled=true;await printed.set(e.target.checked);$('#inspect').innerHTML='';draw();picsDlg()};
 for(const i of['#picdir','#picfiles'])$(i).onchange=async e=>{const F=[...e.target.files];if(!F.length)return;const r=await addPics(F,names,(a,b)=>{const t=$('#dlg h2');if(t)t.textContent=`Reading ${a} of ${b}`}),k=r.unknown.length;draw();
  picsDlg(`${r.used.size} ${r.used.size===1?'card':'cards'} matched.`+(k?` ${k} ${k===1?'file has':'files have'} no matching card: ${esc(r.unknown.slice(0,4).join(', '))}${k>4?' and more':''}.`:'')+(r.bad.length?` ${r.bad.length} could not be read.`:'')+(r.saved?'':' This browser could not save them, so they last until you close the page.'))};
 if(have.size)$('#picclear').onclick=async()=>{await clearPics();$('#inspect').innerHTML='';draw();picsDlg('Your pictures were removed.')}}
const SAMPLE={turn:7,active:0,step:'main1',players:[
 {life:14,battlefield:['Mountain','Mountain','Mountain','Hired Claw','Master of Barbs','Stingcaster Mage'],hand:['Mountain','Burst Lightning','Boltwave','Lightning Strike','Slickshot Show-Off'],graveyard:['Plasma Bolt']},
 {life:11,battlefield:['Plains','Plains','Plains','Plains',"Ajani's Pridemate","Healer's Hawk",'Leonin Vanguard'],hand:['Banishing Light','Essence Channeler','Plains'],graveyard:['Hinterland Sanctifier']}]};
function begin(game,decks){const ds=eng.decks();if(g?.free)g.free();g=game;g.fullControl?.(ME,true);deckOf=decks.map(x=>ds.find(d=>d.id===x));back=[];cancel=null;blocker=null;passing=null;spotT=0;sig='';scene(...deckOf.map(d=>d.colors[0]||'C'));draw();
 window.table={choose:id=>choose(id,$(`[data-id="${id}"]`)),get g(){return g},get v(){return v},draw}}
function start(decks,sample){const ds=eng.decks();decks??=[ds[0].id,(ds[1]||ds[0]).id];begin(eng.newGame({decks,seed:Math.floor(Math.random()*2**31),smoothHands:prefs.smooth,...(sample&&{seed:7,scenario:SAMPLE})}),decks)}
const keep=()=>{try{v.winner===null?localStorage.mtgGame2=JSON.stringify({decks:deckOf.map(d=>d.id),game:g.save()}):localStorage.removeItem('mtgGame2')}catch{}};
function resume(){try{const n=localStorage.mtgGame2;if(n){const s=JSON.parse(n);begin(eng.newGame(s.game),s.decks);return true}
 const s=JSON.parse(localStorage.mtgGame);localStorage.removeItem('mtgGame'); // saved before the engine stored full control
 const{actions,op,...base}=s.game,G=eng.newGame(base);G.fullControl(ME,true);for(const i of actions)G.act(i);begin(G,s.decks);return true}catch{return false}}
addEventListener('resize',()=>{if(v)draw()});
(async()=>{eng=await MtgEngine.load();CARDS=eng.cards();// Paint the cards of the two decks first, then the rest while the game is already running.
 const all=Object.keys(CARDS).map(name=>info({name})),ds=eng.decks();let ids=[];try{ids=JSON.parse(localStorage.mtgGame2).decks}catch{}
 const need=new Set((ids.length?ds.filter(d=>ids.includes(d.id)):ds.slice(0,2)).flatMap(d=>d.cards.map(c=>c.name)));
 // notes.js says what each card does in our own words. A local file ({"Card name": "text"}) may replace it.
 for(const u of['../local/card-texts.json','local/card-texts.json'])try{const r=await fetch(u);if(r.ok){const j=await r.json();if(j&&typeof j==='object'){TEXTS=j;break}}}catch{}
 await loadPics();await Promise.all([paintArt(all.filter(c=>need.has(c.name))),printed.start(CARDS,[...need])]);$('#load').remove();if(!resume())start(null,true);
 for(const c of all.filter(c=>!need.has(c.name)))await paintArt([c]);document.fonts?.ready.then(arrows)})();
}
