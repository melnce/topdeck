// Printed card pictures, for the login-protected site only. Nothing is stored here: the browser asks Scryfall
// where each picture is (at most once a week) and shows it straight from Scryfall's image server.
// Anywhere else, or when a picture can't be loaded, the painted picture stays. The player's own pictures come first.
// Scryfall's rules: show cards whole with artist and copyright line uncovered, never recolour or stretch them.
// The battlefield uses the art crop; hovering or holding a card shows the whole card with its artist.
{
const HERE=location.hostname==='topdeck-tau.vercel.app',KEY='topdeckPrinted',OFF='topdeckPrintedOff',WEEK=6048e5;
const ready={},tried={},artOf=window.artURL,wholeOf=window.cardPic;let urls={},on=HERE;
try{on=HERE&&!localStorage[OFF]}catch{}
const mark=()=>document.documentElement.classList.toggle('printed',on);
const wait=ms=>new Promise(r=>setTimeout(r,ms));
const ask=async identifiers=>{const r=await fetch('https://api.scryfall.com/cards/collection',{method:'POST',headers:{Accept:'application/json','Content-Type':'application/json'},body:JSON.stringify({identifiers}),referrerPolicy:'no-referrer'});if(!r.ok)throw Error('Scryfall '+r.status);return(await r.json()).data};
const askAll=async ids=>{const out=[];for(let i=0;i<ids.length;i+=75){if(i)await wait(600);out.push(...await ask(ids.slice(i,i+75)))}return out};
const pics=u=>({art:u.art||u.art_crop,card:u.grid||u.normal});
async function find(cards){const names=Object.keys(cards);
 try{const c=JSON.parse(localStorage[KEY]);urls=c.urls;if(Date.now()-c.at<WEEK&&names.every(n=>c.names.includes(n)))return}catch{}
 try{const got={},tokens={},real=names.filter(n=>!cards[n].token);
  for(const c of await askAll(real.map(name=>({name})))){for(const f of[c,...(c.card_faces||[])]){const u=f.image_uris||c.image_uris;if(u&&cards[f.name]&&!cards[f.name].token)got[f.name]??=pics(u)}
   // A token's name alone can mean another card, so take the token that one of our cards makes.
   for(const p of c.all_parts||[])if(p.component==='token'&&cards[p.name]?.token)tokens[p.name]??=p.id}
  const ids=Object.values(tokens).map(id=>({id}));if(ids.length){await wait(600);for(const c of await askAll(ids))if(c.image_uris&&tokens[c.name])got[c.name]??=pics(c.image_uris)}
  urls=got;try{localStorage[KEY]=JSON.stringify({at:Date.now(),names,urls})}catch{}
 }catch{}}
const get=(n,k)=>new Promise(ok=>{const u=urls[n]?.[k],id=n+k;if(!u||tried[id])return ok();tried[id]=1;const i=new Image;i.referrerPolicy='no-referrer';i.onload=()=>{(ready[n]??={})[k]=u;ready[n]['_'+k]=i;swap(n,k);ok()};i.onerror=ok;i.src=u});
const load=async names=>{const q=names.flatMap(n=>[[n,'card'],[n,'art']]);await Promise.all([...Array(6)].map(async()=>{while(q.length&&on)await get(...q.shift())}))};
window.artURL=c=>on&&!ownPics().includes(c.name)&&ready[c.name]?.art||artOf(c);
window.cardPic=c=>wholeOf(c)||(on&&!ownPics().includes(c.name)&&ready[c.name]?.card)||undefined;
let CARDS={};
// A card drawn before its picture arrived is marked, so the picture can take its place without redrawing the table.
const plainArt=window.art,waiting=c=>on&&CARDS[c.name]&&!ownPics().includes(c.name)&&!ready[c.name]?.art,attr=n=>n.replace(/[&<>"]/g,x=>'&#'+x.charCodeAt(0)+';');
window.art=c=>waiting(c)?`<span data-pic="${attr(c.name)}" style="display:contents">${plainArt(c)}</span>`:plainArt(c);
function swap(n,k){if(!on)return;for(const e of document.querySelectorAll(`[data-pic="${CSS.escape(n)}"]`)){const card=e.closest('.card');
 if(card&&!card.closest('.ab')){if(k!=='card')continue;const keep=[...card.children].filter(x=>x.matches('.note,.pt.up,.pt.hurt')),i=new Image;i.src=ready[n].card;i.alt=n;i.draggable=false;card.classList.add('whole');card.replaceChildren(i,...keep)}
 else if(k==='art')e.outerHTML=plainArt({name:n})}}
window.printed={here:HERE,get on(){return on},
 // Cards in the two decks first, for at most a few seconds; the rest follow during the game.
 async start(cards,first){if(!HERE)return;CARDS=cards;const m=document.createElement('meta');m.name='referrer';m.content='no-referrer';document.head.append(m);mark();if(!on)return;
  const all=(async()=>{await find(cards);await load(first);load(Object.keys(cards))})();await Promise.race([all,wait(6000)])},
 async set(v){on=HERE&&v;try{v?localStorage.removeItem(OFF):localStorage[OFF]='1'}catch{}mark();if(on){await find(CARDS);await Promise.race([load(Object.keys(CARDS)),wait(8000)])}}};
}
