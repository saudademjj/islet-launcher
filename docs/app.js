(() => {
'use strict';
const $ = id=>document.getElementById(id);
const {repo,tag,files}=Release;
const q=new URLSearchParams(location.search);
// Only explicit choices persist. The lighthouse easter egg is temporary.
function remember(param,value){
  const key=param==='time'?'theme':param;
  try{localStorage.setItem('islet-site-'+key,param==='time'?(value==='night'?'dark':'light'):value)}catch{}
  if(param==='lang'||!q.has(param))return;
  const url=new URL(location.href);
  url.searchParams.set(param,value);
  try{history.replaceState(null,'',url)}catch{}
}
const root=document.documentElement, media=matchMedia('(prefers-reduced-motion: reduce)');
const zh=root.lang==='zh-CN';
const t=(en,cn)=>zh?cn:en;
const biomes=['plains','cherry','taiga','mushroom'];
let world=Math.max(0,biomes.indexOf(root.dataset.biome));
let night=root.dataset.theme==='night', still=media.matches;
const worlds=()=>[
  [t('Plains','平原'),'26.3','Vanilla',0,3],
  [t('Cherry Grove','樱花林'),'1.21.4','Fabric',6,3],
  [t('Taiga','针叶林'),'1.20.1','Fabric',0,0],
  [t('Mushroom Island','蘑菇岛'),'1.20.1','Forge',6,3],
];
const icons={
  download:'M7 1h2v7h2V6h2v3h-2v2H9v2H7v-2H5V9H3V6h2v2h2zM1 12h2v2h10v-2h2v4H1z',
  left:'M8 2h4v2h-2v2H8v4h2v2h2v2H8v-2H6v-2H4V6h2V4h2z',
  next:'M8 2H4v2h2v2h2v4H6v2H4v2h4v-2h2v-2h2V6h-2V4H8z',
  down:'M2 5h3v2h2v2h2V7h2V5h3v2h-2v2h-2v2H9v1H7v-1H6V9H4V7H2z',
  arrow:'M3 2h11v11h-2V6h-2v2H8v2H6v2H4v2H2v-3h2V9h2V7h2V5h2V4H3z',
  moon:'M7 1h3V3H8v5h2v2h4V8h1v3h-2v2h-2v2H5v-1H3v-2H1V6h1V4h2V2h3z',
  sun:'M7 0h2v3H7zM7 13h2v3H7zM0 7h3v2H0zM13 7h3v2h-3zM2 2h2v2H2zM12 2h2v2h-2zM12 12h2v2h-2zM2 12h2v2H2zM6 4h4v1h1v1h1v4h-1v1h-1v1H6v-1H5v-1H4V6h1V5h1z',
  play:'M3 2h2v1h2v1h2v1h2v1h2v1h2v2h-2v1h-2v1H9v1H7v1H5v1H3z',
  pause:'M3 2h4v12H3zM9 2h4v12H9z',
  close:'M2 2h3v2h2v2h2V4h2V2h3v3h-2v2h-2v2h2v2h2v3h-3v-2H9v-2H7v2H5v2H2v-3h2V9h2V7H4V5H2z',
  menu:'M1 2h14v2H1zm0 5h14v2H1zm0 5h14v2H1z',
  expand:'M1 1h6v2H3v4H1zM9 1h6v6h-2V3H9zM1 9h2v4h4v2H1zM9 13h4V9h2v6H9z',
  check:'M1 7h3v2h2v2h1V9h2V7h2V5h2V3h2v4h-2v2h-2v2H9v2H7v1H5v-2H3v-2H1z',
  explore:'M1 2h14v12H1zM3 4v8h10V4zM4 5h2v6H4zM7 5h5v2H7zM7 8h2v3H7zM10 8h2v3h-2z'
};
const icon=(id,s=18)=>`<svg width="${s}" height="${s}" viewBox="0 0 16 16" aria-hidden="true" shape-rendering="crispEdges" fill="currentColor"><path d="${icons[id]}"/></svg>`;
const github=`<svg width="21" height="21" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true"><path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.28.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.01 8.01 0 0 0 16 8Z"/></svg>`;
const globe=`<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.95" aria-hidden="true"><circle cx="12" cy="12" r="10"/><ellipse cx="12" cy="12" rx="4.3" ry="10"/><path d="M2 12h20"/></svg>`;
const picture=[
['....aa......','..aaabba....','.abbbaaab...','.abcabbaba..','abbbcbbbbb..','cbbbcbbccc..','.cccddbcc...','...cddc.....','....dd....f.','....dd...gg.','.ggggggggggg','..ddddddddd.'],
['....aa......','..aabbbaa...','.abbbaabba..','abbabbbbaab.','aabacbbbaab.','.bcccbbbbcc.','..cbddccc...','..c.dd..c...','...dd.......','...dd....aa.','.ggggggggggg','..ddddddddd.'],
['.....a......','....aab.....','...aabcb....','..abbbbcc...','....abc.....','..abbbbcc...','.aabbbcccc..','...abcbb....','..abbbbcc...','.abbcccccc..','....dd......','.aaaaaaaaaaa'],
['...bbbb.....','..baabbb....','.bbaabbab...','.bbbbbaab...','baaabbbbbb..','baabbbbbaab.','bbbbcbbbaab.','.ccccccccc..','....fa......','....fa...bb.','...ffaabbab.','.ggggggggggg']
];
function sprite(i,size=26){
  const p=['#a6db48 #63a331 #357444','#ffe3e5 #fa97ae #c95281','#ecfbff #389678 #20555b','#fff9dd #ea5040 #973538'][i].split(' ');
  const c={a:p[0],b:p[1],c:p[2],d:'#734737',f:'#eabb65',g:i===3?'#9870ae':'#669a36'};
  return `<svg width="${size}" height="${size}" aria-hidden="true" viewBox="0 0 12 12" shape-rendering="crispEdges">${picture[i].map((row,y)=>[...row].map((key,x)=>c[key]?`<path fill="${c[key]}" d="M${x} ${y}h1v1h-1z"/>`:'').join('')).join('')}</svg>`;
}
const block=`<svg width="25" height="25" viewBox="0 0 16 16" aria-hidden="true" shape-rendering="crispEdges"><path fill="#573b2d" d="M1 4h14v9h-2v1h-3v1H6v-1H3v-1H1z"/><path fill="#a36636" d="M1 6h3v1h4v8H6v-1H3v-1H1z"/><path fill="#744023" d="M2 9h2v2H2zM5 11h2v2H5zM11 9h2v3h-2z"/><path fill="#3a762c" d="M1 4h14v3h-2v2h-2v-1H9v2H6V8H4V7H1z"/><path fill="#79ad28" d="M1 4h7v5H6V7H3v1H1z"/><path fill="#b5e746" d="M1 4V3h2V2h3V1h4v1h3v1h2v1h-2v1h-3v1H6V5H3V4z"/><path fill="#8fce35" d="M3 3h3v1H3zM7 2h2v1H7zM9 4h2v1H9z"/></svg>`;
const link=(href,label,cls='')=>`<a href="${href}" class="${cls}" target="_blank" rel="noopener noreferrer">${label}</a>`;
const labelBtn=(act,label,content,cls='')=>`<button type="button" data-act="${act}" class="${cls}" aria-label="${label}" title="${label}">${content}</button>`;
let platform=/iPhone|iPad|Android/i.test(navigator.userAgent)||(/Mac/.test(navigator.platform)&&navigator.maxTouchPoints>1)?'':/Mac/.test(navigator.platform)?'mac':/Win/.test(navigator.platform)?'win':/Linux/.test(navigator.platform)?'linux':'';
const platforms={win:'Windows',mac:'macOS',linux:'Linux'};
// Intel-looking Mac user agents are also sent by Apple silicon browsers.
// Prefer the actual architecture from Client Hints when it is available.
let arch=platform==='mac'||/arm|aarch/i.test(navigator.userAgent)?'arm':'x64', os=platform||'win';
const packs=()=>({
  mac:[['arm64.dmg',t('Apple silicon','Apple 芯片'),'.dmg'],['x86_64.dmg','Intel','.dmg']],
  win:[['x64-setup.exe','x64',t('Installer','安装版')],['x64-portable.exe','x64',t('Portable','便携版')],['arm64-setup.exe','ARM64',t('Installer','安装版')],['arm64-portable.exe','ARM64',t('Portable','便携版')]],
  linux:[['x86_64.AppImage','x64','AppImage'],['amd64.deb','x64','.deb'],['aarch64.AppImage','ARM64','AppImage'],['arm64.deb','ARM64','.deb']]
});
function preferred(){
  return packs()[platform]?.find(a=>/^(arm|aarch)/.test(a[0])===(arch==='arm'));
}
// Compact, stepped wordmark. Keep its outline independent of installed fonts.
function brand(){
  const letters=[
    ['11111','11111','01110','01110','01110','01110','01110','11111','11111'],
    ['000000','000000','011111','111111','110000','011110','000011','111111','111110'],
    ['111','111','011','011','011','011','011','011','011'],
    ['000000','000000','011110','111111','110011','111111','110000','111111','011111'],
    ['00000','01100','11111','11111','01100','01100','01100','01111','00111']
  ];
  let offset=0,path='';
  for(const letter of letters){
    letter.forEach((row,y)=>[...row].forEach((bit,x)=>{if(bit==='1')path+=`M${x+offset} ${y}h1v1h-1z`}));
    offset+=letter[0].length+1;
  }
  return `<a href="#home" class="brand" aria-label="Islet"><img src="assets/islet.svg" alt="" width="48" height="48"><svg viewBox="0 0 29 9" fill="currentColor" shape-rendering="crispEdges" aria-hidden="true"><path d="${path}"/></svg></a>`;
}
const volume=on=>`<svg viewBox="0 0 18 18" width="20" height="20" fill="currentColor" aria-hidden="true"><path d="M1 6h4V4h2V2h2v14H7v-2H5v-2H1z"/><path d="${on?'M11 6h2v6h-2zM13 3h2v2h-2zM15 5h2v8h-2zM13 13h2v2h-2z':'M11 6h2v2h2V6h2v2h-2v2h2v2h-2v-2h-2v2h-2v-2h2V8h-2z'}"/></svg>`;
function heroDownload(){
  const pack=preferred(), file=pack&&files[pack[0]];
  return `<div class="actions">
    <a class="button primary" id="downloadNow" href="${file?.url||'#download'}">${icon('download',21)}${pack?t('Download for '+platforms[platform],'下载 '+platforms[platform]+' 版'):t('Download Islet','下载草岛')}</a>
    <a class="button" href="#launcher">${icon('explore',19)}${t('Explore Islet','看看草岛')}</a>
  </div>
  <div class="version">
    <span>${link(repo+'/releases/tag/'+tag,tag)}<i></i>${pack?pack[1]+' · '+file.size:'Windows · macOS · Linux'}
    ${pack?`<i></i><a href="#download">${t('All platforms','所有平台')} ${icon('down',14)}</a>`:''}</span>
    <span class="trust">${t('Open source · No telemetry','开源 · 无遥测')}</span>
  </div>`;
}
function hero(){
  const nav=[['launcher',t('Launcher','启动器')],['features',t('Performance','性能')],['move',t('Import','导入')],['download',t('Download','下载')]];
  return `<section class="sky" id="home">
    <span id="top" class="anchor" aria-hidden="true"></span>
    <canvas id="sky" class="art" aria-hidden="true"></canvas>
    <canvas class="art" id="banks" aria-hidden="true"></canvas>
    <canvas class="art" id="grass" aria-hidden="true"></canvas>
    <canvas class="art" id="wind" aria-hidden="true"></canvas>
    <header class="wrap">
      ${brand()}
      <nav id="nav">${nav.map(([id,label])=>`<a href="#${id}">${label}</a>`).join('')}</nav>
      <div class="tools">
        ${link(repo,github+'<span>GitHub</span>'+icon('arrow',13),'gh')}
        ${labelBtn('lang',t('切换至简体中文','Switch to English'),globe+t('中文','EN'),'language')}
        <span id="daylight"></span>
        <button class="hamburger" data-act="menu" aria-expanded="false" aria-controls="nav" aria-label="${t('Menu','菜单')}">${icon('menu',22)}</button>
      </div>
    </header>
    <div class="wrap hero">
      <div class="intro">
        <div class="edition">${block}${t('Minecraft: Java Edition launcher','Minecraft Java 版启动器')}</div>
        <h1>${t('Every world is its<br>own little <em>island.</em>','每个世界都是<br>一座<em>小岛。</em>')}</h1>
        <p>${t('Switch from vanilla to a full modpack. Islet keeps each world’s mods, settings, and saves separate.','原版和整合包，随时切换，随时接着玩。<br>草岛为每个世界单独管理模组、设置和存档。')}</p>
        <div id="quick">${heroDownload()}</div>
      </div>
      <div class="floating">
        <div class="model"><canvas id="isle" role="img"></canvas>
          <button id="beacon" data-act="beacon" aria-label="${t('Light the beacon','点亮灯塔')}" title="${t('Light the beacon','点亮灯塔')}"></button>
        </div>
        <div id="picker" role="group" aria-label="${t('Switch worlds','切换世界')}">
          ${labelBtn('prev',t('Previous world','上一个世界'),icon('left',16))}
          <a id="current" href="#launcher" aria-live="polite"></a>
          ${labelBtn('next',t('Next world','下一个世界'),icon('next',16))}
        </div>
        <div id="dots">${worlds().map(([key],i)=>`<button data-world="${i}" aria-label="${key}" title="${key}"></button>`).join('')}</div>
      </div>
    </div>
    <a class="descend" href="#launcher" aria-label="${t('Explore the launcher','探索启动器')}">${icon('down',25)}${icon('down',25)}</a>
    <div class="ambience"><span id="audioSwitch"></span><span id="motion"></span></div>
    <span id="audioMessage" class="visually-hidden" role="status"></span>
  </section>`;
}
let island,stopBirds;
function soundUI(on){
  const caption=on?t('Mute island sounds','关闭环境音'):t('Listen to the island','聆听环境音');
  $('audioSwitch').innerHTML=labelBtn('sound',caption,volume(on));
  $('audioSwitch').firstChild.setAttribute('aria-pressed',String(on));
}
function worldInfo(){
  const [name,v,loader,mods,saves]=worlds()[world];
  const detail=[t(saves+' saves',saves+' 个存档'),t(mods+' mods',mods+' 个模组'),t('First install','首次安装'),t(mods+' mods',mods+' 个模组')][world];
  $('current').innerHTML=`${sprite(world,32)}<span><b>${name}</b><small>${loader} ${v} · ${detail}</small></span>`;
  $('isle').setAttribute('aria-label',name+t(' floating island','浮岛'));
  $('dots').querySelectorAll('button').forEach((el,i)=>el.setAttribute('aria-pressed',String(i===world)));
}
function environment(){
  const b=biomes[world];
  root.dataset.theme=night?'night':'day';root.dataset.biome=b;root.dataset.still=String(still);
  document.querySelector('meta[name=theme-color]').content=night?'#0e2340':['#79cbff','#ffb79d','#aed5ec','#bcbdef'][world];
  worldInfo();
  $('daylight').innerHTML=labelBtn('theme',night?t('Day mode','白天'):t('Night mode','夜晚'),icon(night?'sun':'moon',21));
  $('motion').innerHTML=labelBtn('motion',still?t('Animate landscape','播放动画'):t('Pause animation','暂停动画'),icon(still?'play':'pause',16));
  IsletAudio.setScene(b,night);
  island.show(b,night,still);
  if(!still) island.warm(biomes,night);
  const lamp=island.light();
  $('beacon').style.left=lamp[0]+'%';$('beacon').style.top=lamp[1]+'%';
  repaint();
}
function repaint(){
  const b=biomes[world];
  stopBirds?.();
  Landscape.scene($('sky'),b,night,'sky',[$('banks'),$('grass')]);
  stopBirds=Landscape.birds($('wind'),night,b,still);
  drawBelow();
}
let resizing;
window.addEventListener('resize',()=>{clearTimeout(resizing);resizing=setTimeout(repaint,110)});
media.onchange=e=>{still=e.matches;environment()};
function selectWorld(i){
  world=(i+4)%4;
  remember('biome',biomes[world]);
  environment();
}
function render(){
  document.title=t('Islet · Minecraft: Java Edition launcher','草岛 Islet · Minecraft Java 版启动器');
  $('site').innerHTML=`<a class="skip" href="#launcher">${t('Skip to launcher','跳到启动器')}</a><main>${hero()}${sections()}</main>`;
  island=Island.mount($('isle'));setup();environment();
}
document.addEventListener('click',async e=>{
  const btn=e.target.closest('a,button');
  if(!btn)return;
  const act=btn.dataset.act;
  if(act==='menu'){
    const opened=$('nav').classList.toggle('open');
    btn.setAttribute('aria-expanded',String(opened));btn.innerHTML=icon(opened?'close':'menu',22);return;
  }
  if($('nav').classList.contains('open'))document.querySelector('.hamburger').click();
  if(act==='sound'){
    try{soundUI(await IsletAudio.toggle());$('audioSwitch').firstChild.focus({preventScroll:true})}
    catch{$('audioMessage').textContent=t('Audio unavailable in this browser.','此浏览器暂时无法播放声音。');$('audioSwitch').hidden=true}
    return;
  }
  if(act==='beacon'){
    night=true;
    environment();
    if(!still)island.signal();
    return;
  }
  if(btn.hasAttribute('data-world'))selectWorld(+btn.dataset.world);
  if(act==='next'||act==='prev')selectWorld(world+(act==='next'?1:-1));
  if(act==='lang'){
    remember('lang',t('zh','en'));
    const url=new URL(location.href);
    url.hash='';
    url.searchParams.set('lang',t('zh','en'));url.searchParams.set('biome',biomes[world]);url.searchParams.set('time',night?'night':'day');
    location.assign(url.href);
  }
  if(act==='theme'||act==='motion'){
    if(act==='theme'){night=!night;remember('time',night?'night':'day')}else still=!still;
    environment();document.querySelector('[data-act="'+act+'"]').focus({preventScroll:true});
  }
  if(btn.id==='current')showcase.select(0);
  handleControls(btn,act);
});
document.addEventListener('keydown',e=>{
  if(e.key==='Escape'&&$('nav').classList.contains('open'))document.querySelector('.hamburger').click();
  if(e.defaultPrevented)return;
  if(e.target.closest('#picker,#dots')&&/^Arrow(Left|Right)$/.test(e.key)){
    e.preventDefault();selectWorld(world+(e.key==='ArrowLeft'?-1:1));
    if(e.target.closest('#dots'))$('dots').children[world].focus({preventScroll:true})
  }
});

// The screenshot gallery is also the second stop on the page.
const visual=(id,cls='art')=>`<canvas aria-hidden="true" id="${id}" class="${cls}"></canvas>`;
const go=(act,label,cls='primary')=>`<button type="button" data-act="${act}" class="button ${cls}">${label}</button>`;
const docs=repo+'/blob/main/docs/',install=docs+t('INSTALL.en.md','INSTALL.md');
const launchers=[t('Official','官方启动器'),'HMCL','PCL','Prism Launcher','MultiMC'];
const showcase=Showcase.create({t,icon,labelBtn,visual,preferences:()=>({night,still,biome:biomes[world]})});
const boat=`<svg class="boat" viewBox="0 0 46 38" shape-rendering="crispEdges" aria-hidden="true">
  <g fill="var(--depth)">
    <path opacity=".58" d="M9 34h25v2h-7v1H15v-1H9zM34 35h3v1h-3z"/>
    <path opacity=".34" d="M12 37h10v1H12zM25 38h7v1h-7zM16 40h5v1h-5zM23 42h4v1h-4z"/>
  </g>
  <g class="glints" fill="var(--gleam)">
    <path opacity=".53" d="M24 37h4v1h-4zM17 39h2v1h-2zM22 40h6v1h-6zM25 43h2v1h-2z"/>
    <path opacity=".31" d="M13 41h3v1h-3zM20 44h4v1h-4zM30 39h2v1h-2z"/>
  </g>
  <g class="vessel">
    <path fill="var(--timber)" d="M4 27h36v-1h3v3h-2v2h-3v2h-4v2H10v-2H7v-3H4zM20 2h2v26h-2z"/>
    <path fill="#b7633b" d="M6 28h34v2H6zM11 31h25v1H11z"/>
    <path fill="#f3a649" d="M22 28h17v1H22zM9 25h6v2H9zM29 25h5v2h-5z"/>
    <path fill="#e55336" d="M12 2h5V1h4v4h-5v1h-6V4h2z"/>
    <path fill="var(--sail)" d="M23 6h2v3h2v3h2v3h2v2h2v3h2v2h2v2H23zM18 10v14H6v-2h2v-2h2v-2h2v-3h2v-2h2v-3z"/>
    <path fill="var(--fold)" d="M6 24v-2h9v-9h1v-3h2v14zM23 8h1v12h2v2h11v2H23z"/>
  </g>
  <g class="wake" fill="var(--gleam)">
    <path d="M3 33h5v1H3zM-5 35h7v1h-7zM-11 37h4v1h-4zM7 36h4v1H7z"/>
    <path d="M-1 34h3v1h-3zM-7 36h4v1h-4zM-15 34h3v1h-3zM0 38h4v1H0z"/>
  </g>
</svg>`;

// Each chapter uses its own composition, from the forest floor to the harbor.
const stages = [
  [300,t('Window & WebView','窗口和 WebView')],
  [60,t('Interface code','界面代码')],
  [15,t('First render','首次渲染')],
  [120,t('Window display','显示窗口')]
];
const sources=[
  ['1.21.4','Vanilla',3,0,t('Lantern Bay','灯湾')],
  ['1.20.1','Fabric 0.15.11',2,37,t('My Survival','我的生存')],
  ['1.20.1','Forge 47.2.0',5,48,t('Old Mill','老磨坊')],
  ['1.21.4','Fabric 0.16.9',4,18,t('Forest Trails','林间小径')],
  ['1.20.1','Forge 47.2.0',1,24,t('Workshop','机械工坊')]
];
function chapters(){
  const cart=`<svg viewBox="0 0 32 23" width="76" shape-rendering="crispEdges" aria-hidden="true">
    <path fill="#101e29" d="M0 8h32v6h-3v5h-2v4h-6v-3H11v3H5v-4H3v-5H0z"/>
    <path fill="#4cb698" d="M4 5h3V3h6v6H4zM17 6h2V2h5v3h4v4H17z"/>
    <path fill="#9bf5c7" d="M6 5h5v2H6zm14-2h3v4h-3z"/>
    <path fill="#df862c" d="M9 8h3V5h4V2h3v4h3v3H9z"/>
    <path fill="#ffd169" d="M12 5h4v2h-4zM21 7h3v2h-3z"/>
    <path fill="#778e9d" d="M2 9h28v4H2zM5 13h22v5H5zM6 19h4v3H6zm16 0h4v3h-4z"/>
    <path fill="#cddee0" d="M2 9h27v2H2zm3 5h8v2H5zm11 0h10v2H16z"/>
  </svg>`;
  return showcase.markup+`
  <div class="earth">${visual('earth')}</div>
  <section class="chapter mine" id="features">
    ${visual('mine')}
    <div class="wrap lab">
      <h2>${t('Half a second to open.','约半秒，<wbr>启动器就绪。')}</h2>
      <p>${t('From launch command to the first visible window. Measured on an Apple M4 with the app already in the system cache.','从发出启动命令到窗口出现。<br>在 Apple M4 上实测，程序文件已缓存。')}</p>
      <div class="times"><strong>0.52–0.56 <span>s</span></strong>${go('race',icon('play',16)+t('Replay 0.54 s','重播 0.54 秒'),'small')}</div>
      <div class="track"><div id="cart">${cart}<output aria-hidden="true"></output></div></div>
      <div class="metrics">
        <div>9.7 MB <small>${t('App size','应用体积')}</small></div>
        <div>~136 MB <small>${t('Idle memory','首页空闲内存')}</small></div>
        <div>0% <small>${t('CPU after 30 s idle','空闲 30 秒后 CPU')}</small></div>
      </div>
      <details id="method"><summary>${t('Timing breakdown & test conditions','耗时分解与测试条件')} ${icon('down',18)}</summary>
        <div class="phaseList">${stages.map(([ms,label])=>`<div><span>${label}</span><i style="--ms:${ms}"></i><b>~${ms} ms</b></div>`).join('')}</div>
        <small>${t('Islet 0.5.0 · macOS 27 · October 27, 2026 · 2–3 runs per measurement. Phase timing starts at the first log line, slightly after the launch command. Results vary by device.','草岛 0.5.0 · macOS 27 · 2026 年 10 月 27 日。各测量 2 至 3 次。分段计时从第一行日志开始，略晚于启动命令。不同电脑的结果会有差异。')} ${link(repo+'/blob/main/PERFORMANCE.md',t('Full report (Chinese)','完整测试记录')+' ↗')}</small>
      </details>
    </div>
  </section>
  <div class="passage">${visual('exit')}</div>
  <section class="chapter landing" id="move">
    <div class="wrap">
      <h2>${t('Your saves come with you.','带上你的旧存档。')}</h2>
      <p>${t('Islet copies your worlds, leaving the originals where they are. Pick your old launcher to preview the move.','草岛会复制世界，原文件留在原处。<br>选择你用过的启动器，看看导入过程。')}</p>
      <div id="origins" role="group" aria-label="${t('Source launcher','来源启动器')}">${launchers.map((name,i)=>`<button data-source="${i}">${name}</button>`).join('')}</div>
      <div class="import-board">
        <div id="before"></div>
        <div class="journey"><div class="crossing">${visual('harbor')}${boat}</div></div>
        <div id="after" role="status"></div>
      </div>
      <div class="pathline" id="where"></div>
      <div class="what">
        <div><img src="assets/packed.svg" alt="" width="40" height="40"><b>${t('Copied into Islet','复制到草岛')}</b><span>${t('Saves, mods, resource packs and settings.','存档、模组、资源包与设置。')}</span></div>
        <div><img src="assets/kept.svg" alt="" width="40" height="40"><b>${t('Left in your old launcher','留在原启动器')}</b><span>${t('Accounts, logs, and caches. Sign in again with Microsoft.','账号、日志与缓存。需要重新登录微软账号。')}</span></div>
      </div>
      <div class="supporting"><details><summary>${t('Which mod loaders work?','支持哪些模组加载器？')}</summary>Fabric, Quilt, Forge, NeoForge, Legacy Fabric, LiteLoader, Cleanroom ${t('and local OptiFine JARs.','以及本地导入的 OptiFine JAR。')}</details>
        <details><summary>${t('Where do downloads come from?','游戏和 Java 从哪里下载？')}</summary>${t('Islet downloads game files and the appropriate Java runtime from Mojang. It supports resumable downloads, hash checks and an optional BMCLAPI mirror.','草岛从 Mojang 获取游戏文件与对应版本的 Java，支持断点续传、哈希校验和可选的 BMCLAPI 镜像。')}</details>
        <details><summary>${t('How do backups work?','怎么备份存档？')}</summary>${t('Islet can back up your saves after each session. You can also create a backup yourself, restore it later or export a copy.','草岛支持在每次游玩后自动备份，也可以手动创建备份、恢复或导出副本。')}</details>
      </div>
    </div>
  </section>`;
}
function sections(){
  return chapters()+`
  <section id="download" class="chapter">
    <div class="wrap split">
      <div>
        <div class="badge"><img src="assets/islet.svg" alt="" width="38"> Islet ${tag}</div>
        <h2>${t('Download Islet.','下载草岛。')}</h2>
        <p>${t('Free and open source. No telemetry. You’ll need a Microsoft account that owns Minecraft: Java Edition.','免费开源，无遥测。请使用拥有 Minecraft&nbsp;Java&nbsp;版的微软账号登录，不支持离线账号。')}</p>
        <div class="extra">${link(repo+'/releases',t('All releases','发行记录')+icon('arrow',14))} ${link(install,t('Installation guide','安装指南')+icon('arrow',14))}</div>
      </div>
      <div id="packages" class="packages"></div>
    </div>
    <div class="coast">${visual('sunset')}${boat}</div>
  </section>
  <footer><div class="wrap">
    <div class="footlinks">${brand()}${link(repo,github+' GitHub')}${link(repo+'/issues',t('Issues','问题反馈'))}${link(repo+'/blob/main/LICENSE','GPL-3.0')}${link(docs+'THIRD-PARTY.md',t('Third-party licenses','第三方许可'))}${link(docs+t('azure-setup.en.md','azure-setup.md'),t('Build setup','构建配置'))}<a href="#home">${t('Back to top','回到顶部')} ↑</a></div>
    <small>${t('','非 Minecraft 官方产品，未经 Mojang 或 Microsoft 批准，亦无关联。')}NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.</small>
  </div></footer>`;
}
let source=1,transferTimer,ride;
function drawBelow(){
  const b=biomes[world];
  Landscape.scene($('harbor'),b,night,'harbor');
  Landscape.scene($('sunset'),'plains',night,'port');
  showcase.update();
  for(const name of ['earth','mine','exit'])Cavern.paint($(name),name,{night,biome:b,still});
}
function showTransfer(stage=0){
  clearTimeout(transferTimer);
  const [version,loader,saves,mods,title]=sources[source], name=launchers[source];
  const paths={
    mac:['~/Library/Application Support/minecraft','~/Library/Application Support/hmcl/.minecraft','','~/Library/Application Support/PrismLauncher/instances'],
    win:['%APPDATA%\\.minecraft','%APPDATA%\\.hmcl\\.minecraft','','%APPDATA%\\PrismLauncher\\instances'],
    linux:['~/.minecraft','','','~/.local/share/PrismLauncher/instances']
  };
  const path=paths[platform]?.[source];
  const folder=source>2?'instances':'.minecraft';
  $('where').innerHTML=path?`${t('Default folder','默认查找目录')} <code>${path}</code>`:`${t('In Islet, select your game folder','在草岛中，手动选择游戏目录')} <code>${folder}</code>`;
  for(const el of $('origins').children)el.setAttribute('aria-pressed',String(+el.dataset.source===source));
  const info=`<b>${title}</b><span>${version} · ${loader}</span><span>${saves+t(' saves',' 个存档')} · ${mods+t(' mods',' 个模组')}</span>`;
  $('before').innerHTML=`<small>${name} · ${t('Original','原件')}</small>${info}`;
  const active=$('after').contains(document.activeElement);
  $('after').innerHTML=stage===2?
    `<small>${icon('check',14)} ${t('Copied to Islet','已复制到草岛')}</small>${info}<button class="reset-copy" data-act="reset">${t('Reset demo','重置演示')} ↻</button>`:
    `<small>${t('Islet · Import demo','草岛 · 导入演示')}</small>${go('copy',stage?t('Copying…','复制中…'):t('Try import','试试导入'),'primary small')}<span>${t('Sample files only','仅使用示例文件')}</span>`;
  if(active&&stage!==1)$('after').querySelector('button').focus({preventScroll:true});
  const crossing=document.querySelector('.crossing');
  crossing.classList.toggle('arrived',stage>0);
  crossing.classList.toggle('underway',stage===1);
  if(stage===1){
    $('after').querySelector('button').disabled=true;
    transferTimer=setTimeout(()=>showTransfer(2),still?0:1560);
  }
}
function showPackages(){ Packages.mount({root:$('packages'),zh,os,arch}) }
function handleControls(btn,act){
  if(btn.hasAttribute('data-source')){source=+btn.dataset.source;showTransfer()}
  if(act==='copy'||act==='reset')showTransfer(act==='copy'?1:0);
  if(act==='race'){
    ride?.cancel();
    const cart=$('cart'),start=cart.parentElement.clientWidth-cart.offsetWidth;
    const readout=cart.querySelector('output');
    const showTime=(ms)=>{readout.textContent=(ms/1000).toFixed(2)+' s'};
    ride=cart.animate([{transform:'translateX(-'+start+'px)'},{transform:'translateX(0)'}],{duration:still?0:540});
    btn.disabled=true;
    const run=ride;
    cart.classList.add('timed');
    const tick=()=>{
      if(ride!==run||run.playState==='finished')return;
      showTime(Math.min(540,run.currentTime||0));requestAnimationFrame(tick);
    };
    if(!still)tick();
    run.onfinish=()=>{
      showTime(540);btn.disabled=false;
      setTimeout(()=>{if(ride===run)cart.classList.remove('timed')},2000);
    };
  }
}
function setup(){
  const model=document.querySelector('.model');
  $('home').onpointermove=e=>{
    if(e.pointerType!=='mouse'||still)return;
    model.style.setProperty('--shiftX',Math.round(13*(e.clientX/innerWidth-.5))+'px');
    model.style.setProperty('--shiftY',Math.round(11*(e.clientY/innerHeight-.5))+'px');
  };
  $('home').onpointerleave=()=>{model.style.removeProperty('--shiftX');model.style.removeProperty('--shiftY')};
  soundUI(false);
  showcase.mount();
  showTransfer();showPackages();
  if(platform)navigator.userAgentData?.getHighEntropyValues?.(['architecture']).then(({architecture})=>{
    if(!['arm','x86'].includes(architecture))return;
    const nextArch=architecture==='arm'?'arm':'x64';
    if(nextArch!==arch){
      arch=nextArch;
      $('quick').innerHTML=heroDownload();
      if(!$('packages').matches(':focus-within'))showPackages();
    }
  }).catch(()=>{});
  const redraw=new ResizeObserver(()=>Cavern.paint($('mine'),'mine',{night,biome:biomes[world],still}));
  redraw.observe($('mine'));
}
render();
})();
