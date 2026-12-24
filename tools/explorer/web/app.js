'use strict';
const $ = id => document.getElementById(id);
const ar = n => Number(n).toLocaleString('ar-LY');
const esc = s => String(s).replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const NS = 'http://www.w3.org/2000/svg';
function svg(tag, attributes, parent, text) {
  const el = document.createElementNS(NS, tag);
  for (const [k,v] of Object.entries(attributes)) el.setAttribute(k, v);
  if (text !== undefined) el.textContent = text;
  parent.append(el); return el;
}
function interactive(el, label, action) {
  el.setAttribute('role','button'); el.setAttribute('tabindex','0'); el.setAttribute('aria-label',label);
  el.addEventListener('click',action);
  el.addEventListener('keydown', e => { if(e.key==='Enter'||e.key===' ') { e.preventDefault(); action(); } });
}
let DATA, current = null, groupIndex = 0, left = null, right = null, showAll = false;
function contextOf(c) {
  const found=DATA.contexts.find(x=>x.value===c);
  if(!found) throw new Error(`context ${c} is missing from the snapshot`);
  return found;
}
const contextName = c => contextOf(c).name;
const BINDING = {fixed_darb_class:'تثبت فئة الضرب عند التحقق من القصيدة؛ لا تجمع فئات هذه القائمة في قصيدة واحدة.', unconstrained:'لا تثبت فئة الضرب: يجوز أن تجمع فئات هذه القائمة في قصيدة واحدة.'};
function bindingRule(b){if(!Object.hasOwn(BINDING,b))throw new Error(`binding ${b}`);return BINDING[b];}
const KIND = {sound:'سالم', zihaf:'زحاف', illa:'علة', nonbinding_illa:'علة غير لازمة'};
function shape(m,g) {
  if(g.single) return g.feet===m.feet.length?'مشطور':'منهوك';
  return g.feet===m.feet.length?'تام':'مجزوء';
}
function overview() {
  const host=$('overview'); host.replaceChildren();
  const showUnused=$('unused').checked;
  const height=showUnused?760:590;
  const root=svg('svg',{viewBox:`0 0 1220 ${height}`,role:'img','aria-label':'الدوائر الخمس والبحور المتولدة منها'},host);
  for(const c of DATA.circles) {
    const x=1090-c.id*240;
    const children=DATA.meters.filter(m=>m.circle===c.id&&(m.used||showUnused));
    for(const [i,m] of children.entries()) {
      const y=225+i*59;
      svg('path',{d:`M ${x} 138 C ${x} 170,${x+100} 170,${x+100} ${y+20} L ${x+92} ${y+20}`,class:'link'},root);
      const node=svg('g',{class:`node ${m.used?'':'inactive'} ${current?.id===m.id?'selected':''}`},root);
      svg('rect',{x:x-94,y,width:188,height:46,rx:10,class:'meter-box'},node);
      svg('text',{x,y:y+20,'font-size':19},node,m.name);
      svg('text',{x,y:y+37,class:'muted'},node,m.used?`${ar(new Set(m.groups.map(g=>g.class)).size)} فئات · ${ar(m.count)} صف`:'مهمل · بنية دائرية فقط');
      interactive(node,m.name,()=>selectMeter(m.id));
    }
    const node=svg('g',{class:'node'},root);
    svg('circle',{cx:x,cy:91,r:47,class:'circle-ring'},node);
    svg('text',{x,y:86,'font-size':13},node,'دائرة');
    svg('text',{x,y:112,'font-size':23},node,c.name);
    interactive(node,`دائرة ${c.name}`,()=>selectCircle(c.id));
  }
  $('summary').textContent=`${ar(DATA.circles.length)} دوائر · ${ar(DATA.meters.filter(m=>m.used).length)} بحرًا مستعملًا`;
}
function selectCircle(id) {
  current=null; overview();
  const c=DATA.circles.find(c=>c.id===id);
  const meters=DATA.meters.filter(m=>m.circle===id);
  $('detail').classList.remove('hidden');
  $('detail').innerHTML=`<div class="detail-head"><div><div class="breadcrumbs">الدوائر الخمس</div><h2>دائرة ${esc(c.name)}</h2><p class="description">اختر بحرًا للانتقال من بنيته الدائرية إلى الصور التي يجيزها الفهرس.</p></div></div><div class="panel diagram"><div class="flow">${meters.map(m=>`<button data-meter="${m.id}">${esc(m.name)}${m.used?'':' · مهمل'}</button>`).join('')}</div>${meters.map(m=>`<p>${esc(m.name)}: ${m.feet.map(esc).join(' ← ')}${m.used?'':' — لا ملف استعمال معلن'}</p>`).join('')}</div>`;
  for(const b of $('detail').querySelectorAll('[data-meter]')) b.onclick=()=>selectMeter(Number(b.dataset.meter));
  $('detail').scrollIntoView({behavior:'smooth',block:'start'});
  history.replaceState(null,'',`#circle=${id}`);
}
function selectMeter(id) {
  current=DATA.meters.find(m=>m.id===id); groupIndex=0; left=null; right=null; showAll=false;
  overview(); renderDetail();
  $('detail').scrollIntoView({behavior:'smooth',block:'start'});
  history.replaceState(null,'',`#meter=${id}`);
}
function options(ids,selected) { return ids.map(id=>`<option value="${id}" ${id===selected?'selected':''}>المسار ${ar(id+1)}</option>`).join(''); }
function unique(xs) { return [...new Set(xs)]; }
function renderDetail() {
  if(!current)return;
  const m=current, c=DATA.circles.find(c=>c.id===m.circle), host=$('detail');
  host.classList.remove('hidden');
  const heading=`<div class="detail-head"><div><div class="breadcrumbs">الدوائر الخمس ← دائرة ${esc(c.name)}</div><h2>${esc(m.name)}</h2><p class="description">${m.feet.map(esc).join(' ← ')}</p></div><button id="circle-back">عرض الدائرة</button></div>`;
  if(!m.used) {
    host.innerHTML=heading+'<div class="panel empty">هذا دوران مولّد من الدائرة، وليس له ملف استعمال في الفهرس. لا نولّد له زحافات أو علل بوصفها استعمالًا مجازًا.</div>';
    $('circle-back').onclick=()=>selectCircle(c.id);return;
  }
  // Pairs, their Cartesian flag and their witness flag all come from Rust.
  const g=m.groups[groupIndex], pairs=g.pairs, product=g.cartesian;
  const sIds=unique(pairs.map(p=>p.sadr));
  if(!sIds.includes(left))left=sIds[0];
  const aIds=unique(pairs.filter(p=>p.sadr===left).map(p=>p.ajuz));
  if(!aIds.includes(right))right=aIds[0];
  const allAIds=unique(pairs.map(p=>p.ajuz));
  const pair=pairs.find(p=>p.sadr===left&&p.ajuz===right);
  host.innerHTML=heading+`<div class="stats"><span class="pill"><b>${ar(new Set(m.groups.map(g=>g.class)).size)}</b> فئات طرفية</span><span class="pill"><b>${ar(m.count)}</b> صف في الفهرس</span><span class="pill">ملف <b>${m.profile.join(':')}</b></span></div>
  <div class="panel"><div class="filters"><label>الصورة والسياق<select id="group">${m.groups.map((x,i)=>`<option value="${i}" ${i===groupIndex?'selected':''}>${shape(m,x)} · ${contextName(x.context)} · الفئة ${ar(x.class+1)}</option>`).join('')}</select></label><label>عدد التفعيلات في الشطر<span>${ar(g.feet)}${g.initial?' · للبيت الأول فقط':''}</span></label></div>
  <div class="diagram"><div class="flow"><span class="stage">${esc(m.name)}</span><span class="arrow">←</span><span class="stage">${shape(m,g)}</span><span class="arrow">←</span><span class="stage">${contextName(g.context)}</span><span class="arrow">←</span><span class="stage">الفئة ${ar(g.class+1)}</span></div>
  <div class="section-head"><h3>مسارات التفعيلات المسموحة</h3><button id="all-paths" class="${showAll?'active':''}">${showAll?'عرض مسار واحد':'عرض جميع المسارات'}</button></div>
  <p class="help">${product?`يجوز وصل أي مسار من الصدر بأي مسار من العجز ضمن هذه الصورة والسياق (${ar(pairs.length)} زوجًا من المسارات).`:'اختر مسار الصدر؛ يتغير العجز ليعرض الأزواج المسموحة معه فقط.'} داخل المسار: اتبع الأسهم المتصلة واختر بديلًا واحدًا من كل تفعيلة. لا تُرسم الأسهم الممنوعة، ووجود البديل لا يعني جوازه. القالب المضغوط يعرض البدائل المعلنة، والأسهم المتصلة تحدد ما يجوز منها، ولا يكتمل الإيقاع المختار إلا بمسار متصل. لا تُخلط تفعيلات مسارين مختلفين.</p>
  <div class="halves"><section class="half"><div class="half-label"><h3>${g.single?'السطر':'الصدر'}</h3><select id="left" aria-label="مسار الصدر">${options(sIds,left)}</select></div><div id="sadr" class="half-graph"></div></section><section class="half"><div class="half-label"><h3>${g.single?'العجز غير موجود':'العجز'}</h3>${g.single?'':`<select id="right" aria-label="مسار العجز">${options(aIds,right)}</select>`}</div><div id="ajuz" class="half-graph"></div></section></div>
  </div><div class="rules"><h3>شروط المسار والقصيدة</h3><ul><li>${bindingRule(m.binding)}</li>${g.initial?'<li>هذا السياق خاص بالبيت الأول. لا تكفي مطابقة الوزن لإثبات التصريع أو اتحاد القافية.</li>':''}${contextOf(g.context).ridf?'<li>يشترط ردف يقدمه المستعمل؛ الحركات والسكنات وحدها لا تثبته.</li>':''}${halfRules(m,g,left,right)}${m.requirements.length?`<li><strong>شرط وجود على مستوى القصيدة:</strong> يجب أن يظهر صف واحد على الأقل من كل مجموعة شواهد يحددها الفهرس، في موضع ما من القصيدة. ${pair.witness?'<span class="witness">الزوج المختار يحقق مجموعة الشاهد في الفهرس.</span>':'الزوج المختار لا يحقق مجموعة الشاهد بمفرده.'} حكم الشاهد هنا يتبع الفهرس، ولا يحسم قراءة التصريع تاريخيًا.</li>`:''}</ul>
  <details><summary>صفوف الفهرس التي يمثلها الزوج المختار</summary><p>${pair.rows.map(ar).join('، ')} (الترقيم يبدأ من الصفر)</p><p>عدد الصفوف قبل دمج النسخ المطابقة في هذا العرض: ${ar(g.rows.length)}. الدمج بصري فقط؛ تحتفظ البيانات بكل فهرس وشروطه.</p></details></div>
  <div class="source">مصدر الملف في الفهرس: <bdi dir="ltr">${esc(m.source)}</bdi>. العرض يقرأ الوصفات والأوزان من وتد؛ إثبات المحرك الرياضي منفصل عن تحقيق نسبة كل رخصة إلى مصادرها.</div></div>`;
  $('circle-back').onclick=()=>selectCircle(c.id);
  $('group').onchange=e=>{groupIndex=Number(e.target.value);left=null;right=null;renderDetail();};
  $('left').onchange=e=>{left=Number(e.target.value);right=null;renderDetail();};
  if($('right'))$('right').onchange=e=>{right=Number(e.target.value);renderDetail();};
  $('all-paths').onclick=()=>{showAll=!showAll;renderDetail();};
  // A non-Cartesian relation must stay filtered even in the all-paths view.
  drawHalf($('sadr'),showAll?sIds:[left],m,false,g);
  drawHalf($('ajuz'),showAll&&product?allAIds:[right],m,true,g);
}
function halfRules(m,g,left,right) {
  const items=[];
  for(const [id,label] of [[left,g.single?'السطر':'الصدر'],...(g.single?[]:[[right,'العجز']])]) {
    for(const r of m.halves[id].rules) items.push(`<li>المعاقبة في ${label}: لا يجتمع حذف الحرف ${ar(r.left_letter+1)} من التفعيلة ${ar(r.left+1)} وحذف الحرف ${ar(r.right_letter+1)} من التفعيلة ${ar(r.right+1)}. الأسهم المتصلة فقط تحقق هذا الشرط؛ اتبع مسارًا متصلًا كاملًا.</li>`);
  }
  return items.join('');
}
function drawHalf(host,ids,m,isAjuz,g) {
  if(!m.halves[ids[0]].slots.length) {host.innerHTML='<p class="empty">لا شطر ثانٍ في هذه الصورة</p>';return;}
  const n=m.halves[ids[0]].slots.length, w=220*n+60;
  let y=16; const root=svg('svg',{viewBox:`0 0 ${w} 400`,role:'img','aria-label':isAjuz?'رسم مسارات العجز':'رسم مسارات الصدر'},host);
  for(const id of ids) {
    const half=m.halves[id], slots=half.slots, max=Math.max(...slots.map(s=>s.choices.length));
    const rowHeight=58+max*65;
    svg('text',{x:w/2,y:y+18,class:'muted'},root,`المسار ${ar(id+1)}${ids.length===1?' المختار':''}`);
    for(const [i,slot] of slots.entries()) {
      const x=w-140-i*220, terminal=i===n-1;
      const node=svg('g',{class:terminal?'terminal':''},root);
      svg('text',{x,y:y+46,class:'base'},node,`${slot.base} · ${terminal?(isAjuz?'الضرب':'العروض'):'الحشو'}`);
      for(const [j,choice] of slot.choices.entries()) {
        const cy=y+60+j*65;
        if(i<n-1) {
          // Edges come from the verified expansion; nothing is decided here.
          for(const [a,k] of half.edges[i]) {
            if(a!==j) continue;
            const ny=y+60+k*65+25;
            svg('path',{d:`M ${x-96} ${cy+25} C ${x-111} ${cy+25},${x-109} ${ny},${x-124} ${ny}`,class:'choice-edge'},root);
          }
        }
        svg('rect',{x:x-96,y:cy,width:192,height:54,rx:9,class:'foot-box'},node);
        const ops=choice.operations.length?choice.operations.map(o=>o.name).join(' + '):'سالم';
        const op=svg('text',{x,y:cy+21,class:`operation ${choice.operations.some(o=>o.kind!=='zihaf'&&o.kind!=='sound')?'illa':''}`},node,ops);
        if(ops.length>22) {op.setAttribute('textLength','178');op.setAttribute('lengthAdjust','spacingAndGlyphs');}
        svg('text',{x,y:cy+42,class:'beat'},node,choice.word);
        const deleted=choice.deleted.length?` · يحذف الحرف ${choice.deleted.map(d=>ar(d+1)).join(' و')}`:'';
        svg('title',{},node,(choice.operations.map(o=>`${o.name}: ${KIND[o.kind]??o.kind}`).join('، ')||'بلا تغيير')+deleted);
      }
    }
    y+=rowHeight+16;
  }
  root.setAttribute('viewBox',`0 0 ${w} ${y+12}`);
}
async function start() {
  try {
    const response=await fetch('/api/catalog'); if(!response.ok)throw new Error(`HTTP ${response.status}`);
    DATA=await response.json();
    if(DATA.schema!==3)throw new Error(`schema ${DATA.schema}`);
    for(const m of DATA.meters) for(const g of m.groups??[]) contextOf(g.context);
    overview();
    $('status').textContent='كل البدائل المعروضة مشتقة من فهرس وتد عند تشغيل الخادم. / متحرك، 0 ساكن.';
    const route=new URLSearchParams(location.hash.slice(1));
    const mid=route.get('meter'),cid=route.get('circle');
    if(mid!==null&&DATA.meters.some(m=>m.id===Number(mid)))selectMeter(Number(mid));
    else if(cid!==null&&DATA.circles.some(c=>c.id===Number(cid)))selectCircle(Number(cid));
  } catch(error) {$('status').textContent=`تعذر تحميل الفهرس: ${error.message}`;}
}
$('unused').onchange=()=>{if(DATA)overview();};
$('reset').onclick=()=>{if(!DATA)return;current=null;$('detail').classList.add('hidden');overview();history.replaceState(null,'',location.pathname);window.scrollTo({top:0,behavior:'smooth'});};
start();
