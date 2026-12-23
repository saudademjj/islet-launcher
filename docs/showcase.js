// Real launcher captures. All controls here belong to the viewer, never to the UI in the image.
const Showcase=(()=>{
  const $=id=>document.getElementById(id);
  const tiles=[
    // Grass block
    ['#16231e #ddff8e #a3de47 #71b444 #45883e #286042 #bd804a #99603c #603c2f #e3a25b',[
      '.......aa.......','.....aabbaa.....','...aabcccddaa...',
      '.aabccdbccccdaa.','abcccccccdceeeea','adddcccdceeeeeea',
      'addddddeeeefeeea','aedddeedfeefffea','ageedhdeaiffhfia',
      'aggeghgeaihfiiha','aghgihggaiaihhia','ahgghgggaihihiia',
      '.aahggihaiiihaa.','...aaghgaiiaa...','.....aahaia.....','.......aa.......'
    ]],
    // Timber cabin
    ['#261f2a #aa432e #fa7b36 #ffbb5d #7c3e31 #b36137 #e6a153 #ffe69d #fff8d6 #558861 #9ed169',[
      '..........aaa...','......aa..ada...','.....adda.afa...','....adccaaaaa...',
      '...adccbccca....','..adccbbbbcca...','.adccbdddbbcca..','adccbgfhgfbbccaa',
      'abbbggggghgebbba','..afeeeeeefea...','..agegaaaahga...',
      '..afafhahafga...','..agafhahafga...','aakfafefaafgaaa.',
      'ajkjggggggggkjka','.aaaaaaaaaaaaaa.'
    ]],
    // Copper and turquoise puzzle piece
    ['#192736 #28516a #408ca2 #51c3bd #84e8cf #d5ffdd',[
      '......aaa.......','.....affea......','.....afeda......','......ada.......',
      '.aaaaaadaaaa....','.afffffeeeea....','.afeeeedddda....','.afedddddddaaa..',
      '.afcbbdddddddea.','.ab...bddddddda.','.ab...bddddccba.',
      '.afccddddccaaa..','.afedcbbdcba....','.aeddbabdcba....',
      '.adcba.abcca....','..aaa...aaa.....'
    ]],
    // Signal
    ['#202038 #755735 #f39231 #ffd458 #fffcbe #fbd98e',[
      '................','....aaaaaaaa....','..aaeeeeeeeeaa..','.aeeddddddddeea.',
      'aedccbbbbbbccdea','adbaa......aabda','.aa..aaaaaa..aa.','...aaeeeeeeaa...',
      '..aeddddddddea..','..acbbaaaabbca..','...aa......aa...',
      '......aaaa......','.....aeeeda.....','.....adddca.....','......abba......','................'
    ]],
    // Warning lantern
    ['#2c1e2a #713244 #c33b3c #fa6053 #ffad55 #ffe68b #fff9cc #475158 #949386',[
      '......aaaa......','.....aiaaha.....','.....ah..ha.....','....aaaaaaaa....',
      '...aiihhhhhha...','..aaaaaaaaaaaa..','...acdeeeedca...','...adeceeecda...',
      '...acefggefca...','...acfggggfca...','...acffggffca...','...acdeffedca...',
      '...abccddccba...','..aaaaaaaaaaaa..','..aihhihhhhhha..','...aaaaaaaaaa...'
    ]]
  ];
  function tile(n){
    const [palette,rows]=tiles[n], paths=palette.split(' ').map(()=>[]);
    rows.forEach((row,y)=>Array.from(row,(k,x)=>{
      if(k!=='.')paths[k.charCodeAt(0)-97].push(`M${x} ${y}h1v1h-1z`);
    }));
    return `<svg width="36" height="36" viewBox="0 0 16 16" shape-rendering="crispEdges" aria-hidden="true">${palette.split(' ').map((c,i)=>paths[i].length?`<path d="${paths[i].join('')}" fill="${c}"/>`:'').join('')}</svg>`;
  }
  function create({t,icon,labelBtn,visual,preferences}){
    const shots=[
      ['worlds',t('Worlds','世界'),t('Each world has its own version, mods and saves.','每个世界都有独立的游戏版本、模组和存档。')],
      ['home',t('Home','首页'),t('Resume your last save from the home screen.','从首页直接回到上次游玩的存档。')],
      ['mods',t('Mods','模组'),t('Browse mods from Modrinth and CurseForge.','在草岛浏览 Modrinth 和 CurseForge 的模组。')],
      ['multiplayer',t('Multiplayer','联机'),t('Create a room and invite your friends.','创建联机房间，用房间码邀请朋友。')],
      ['crash',t('Crash reports','诊断'),t('See what went wrong and how to fix common crashes.','从日志中找到可能的崩溃原因，查看修复建议。')]
    ];
    const srcFor=i=>{
      const slug=shots[i][0];
      const {biome,night}=preferences();
      const scene=(slug==='worlds'||slug==='home')&&biome!=='plains'?'-'+biome:'';
      const light=slug==='home'?(night?'-dark':'-light'):slug==='worlds'&&night?'-dark':'';
      return `images/${t('en','zh')}/${slug}${scene}${light}.png`;
    };
    const altFor=i=>t('Islet launcher screenshot · ','草岛启动器截图 · ')+shots[i][1];
    const markup=`<section id="launcher" class="chapter forest" aria-label="${t('Islet screenshots','草岛界面截图')}">
      <span id="screenshots" class="anchor" aria-hidden="true"></span>
      ${visual('forest')}
      <div id="fireflies" aria-hidden="true"></div>
      <figure class="exhibit">
        <div class="window" id="preview" role="tabpanel" aria-labelledby="view-0">
          <button id="enlarge" type="button" aria-label="${t('Open full screenshot','查看完整截图')}" aria-haspopup="dialog" aria-controls="lightbox">
            <img id="capture" width="2560" height="1600" src="${srcFor(0)}" alt="${altFor(0)}" draggable="false">
            <span class="expand">${icon('expand',18)}</span>
          </button>
          <div id="trace" aria-hidden="true"></div>
        </div>
        <figcaption>
          <div id="tabs" class="hotbar" role="tablist" aria-label="${t('Launcher views','启动器界面')}">
            ${shots.map(([,label],i)=>`<button id="view-${i}" type="button" data-shot="${i}" aria-keyshortcuts="${i+1}" aria-controls="preview" role="tab" aria-label="${label}" aria-selected="${i===0}" tabindex="${i===0?0:-1}">
              <kbd aria-hidden="true">${i+1}</kbd>${tile(i)}<span aria-hidden="true">${label}</span>
            </button>`).join('')}
          </div>
          <div id="description" aria-live="polite" aria-atomic="true"></div>
        </figcaption>
      </figure>
    </section>
    <dialog id="lightbox" aria-label="${t('Screenshot viewer','截图查看器')}">
      <div class="toolbar">${labelBtn('back',t('Previous screenshot','上一张'),icon('left'))}<b id="shotName"></b>${labelBtn('forward',t('Next screenshot','下一张'),icon('next'))}${labelBtn('close',t('Close','关闭'),icon('close'))}</div>
      <div class="magnifier"><button id="lens" data-act="zoom" aria-pressed="false" aria-label="${t('Zoom screenshot','缩放截图')}"><img id="full" width="2560" height="1600" alt="" draggable="false"></button></div>
    </dialog>`;
    let index=0,lastScene,lastImage,lastBiome,scrollFrame=0,visited=false;
    let panel,box,tabs,canvas,lamp,screen,trace;
    function syncViewer(){
      if(!box.open)return;
      $('lens').setAttribute('aria-pressed','false');
      $('lens').parentElement.scrollTo(0,0);
      $('full').src=srcFor(index);
      $('full').alt=altFor(index);
      $('shotName').textContent=(index+1)+' / '+shots.length+'　'+shots[index][1];
    }
    function select(n,focus=false){
      index=(n+shots.length)%shots.length;
      const src=srcFor(index);
      if(src!==lastImage){
        trace.replaceChildren();
        const img=$('capture');
        img.src=src;img.alt=altFor(index);
        if(lastImage&&!preferences().still)img.animate([{opacity:.73},{opacity:1}],{duration:165,easing:'ease-out'});
        lastImage=src;
        tabs.forEach((tab,i)=>{
          tab.setAttribute('aria-selected',String(i===index));
          tab.tabIndex=i===index?0:-1;
        });
        screen.setAttribute('aria-labelledby',tabs[index].id);
        $('description').textContent=index===1&&preferences().biome==='taiga'
          ?t('Install Skyblock and start playing from Home.','在首页安装空岛整合包，直接开始游戏。')
          :shots[index][2];
        syncViewer();
      }
      if(focus&&!box.open)tabs[index].focus({preventScroll:true});
    }
    function zoom(e,rect=$('lens').getBoundingClientRect()){
      const lens=$('lens'),viewport=lens.parentElement;
      const large=lens.getAttribute('aria-pressed')==='true';
      const u=e.detail?(e.clientX-rect.x)/rect.width:.5, v=e.detail?(e.clientY-rect.y)/rect.height:.5;
      lens.setAttribute('aria-pressed',String(!large));
      viewport.scrollTo({left:lens.offsetWidth*u-viewport.clientWidth/2,top:lens.offsetHeight*v-viewport.clientHeight/2});
    }
    function onKey(e){
      if(e.ctrlKey||e.altKey||e.metaKey||e.shiftKey||e.defaultPrevented)return;
      if(!box.open){
        const rect=panel.getBoundingClientRect();
        if(rect.bottom<=0||rect.top>=innerHeight)return;
        if(!panel.contains(e.target)){
          if(rect.bottom<innerHeight*.35||rect.top>innerHeight*.42)return;
          // A control in the hero can retain focus after the visitor scrolled past it.
          const focus=e.target.getBoundingClientRect();
          if(e.target!==document.body&&e.target!==document.documentElement&&focus.bottom>0&&focus.top<innerHeight)return;
        }
      }
      let next;
      if(/^([1-5])$/.test(e.key))next=Number(e.key)-1;
      else if(e.key==='ArrowRight')next=index+1;
      else if(e.key==='ArrowLeft')next=index-1;
      else if(e.target.closest('#tabs')&&e.key==='Home')next=0;
      else if(e.target.closest('#tabs')&&e.key==='End')next=shots.length-1;
      else return;
      e.preventDefault();
      select(next,!!e.target.closest('#tabs'));
    }
    // Native vertical scrolling and pinch gestures always take priority.
    function swipe(el){
      let start;
      el.addEventListener('touchstart',e=>{
        start=e.touches.length===1&&(!box.open||$('lens').getAttribute('aria-pressed')!=='true')?e.touches[0]:null;
      },{passive:true});
      el.addEventListener('touchcancel',()=>{start=null});
      el.addEventListener('touchend',e=>{
        if(!start)return;
        const dx=e.changedTouches[0].clientX-start.clientX,dy=e.changedTouches[0].clientY-start.clientY;
        start=null;
        if(Math.abs(dx)<45||Math.abs(dy)*1.6>Math.abs(dx))return;
        if(e.cancelable)e.preventDefault();
        select(index+(dx<0?1:-1));
      },{passive:false});
    }
    function renderScroll(){
      const {still,biome}=preferences();
      const rect=panel.getBoundingClientRect();
      if(!still&&rect.top>0&&rect.top<innerHeight){
        const y=Math.min(1,Math.max(0,scrollY/$('home').clientHeight));
        $('sky').style.transform=`translateY(${y*5.3}%)`;
        $('banks').style.transform=`translateY(${y*2.3}%)`;
      }else{
        $('sky').style.transform='';$('banks').style.transform='';
      }
      const reveal=still?1:Math.min(1,Math.max(0,(1-rect.top/innerHeight)/.78));
      screen.style.transform=reveal===1?'':`translateY(${(1-reveal)*20}px) scale(${.96+.04*reveal})`;
      screen.style.opacity=reveal===1?'':String(.69+reveal*.31);
      const visible=rect.bottom>0&&rect.top<innerHeight;
      lamp.classList.toggle('in-view',visible&&!still);
      if(!visible||still){if(trace.firstChild)trace.replaceChildren();return}
      if(!visited&&index===0&&rect.top<innerHeight*.31&&rect.top>-rect.height*.28){
        visited=true;
        Forest.trail(trace,biome);
      }
    }
    function onScroll(){
      if(!scrollFrame)scrollFrame=requestAnimationFrame(()=>{
        scrollFrame=0;
        renderScroll();
      });
    }
    function update(){
      const {night,biome}=preferences();
      if(lastBiome!==biome){
        visited=false;
        lastBiome=biome;
        select(0);
      }
      const key=[night,biome,canvas.clientWidth,canvas.clientHeight].join('-');
      if(lastScene!==key){
        Forest.paint(canvas,biome,night);
        lastScene=key;
      }
      select(index);
      renderScroll();
    }
    function mount(){
      panel=$('launcher');canvas=$('forest');lamp=$('fireflies');
      screen=$('preview');box=$('lightbox');trace=$('trace');
      tabs=[...$('tabs').children];
      Forest.fireflies(lamp);
      tabs.forEach((tab,i)=>tab.addEventListener('click',()=>select(i)));
      $('enlarge').addEventListener('click',e=>{
        const rect=$('capture').getBoundingClientRect();
        box.showModal();
        syncViewer();
        if(rect.width<=700&&e.detail)zoom(e,rect);
      });
      box.addEventListener('click',e=>{
        const act=e.target.closest('button')?.dataset.act;
        if(e.target===box||act==='close')box.close();
        else if(act==='back'||act==='forward')select(index+(act==='back'?-1:1));
        else if(act==='zoom')zoom(e);
      });
      swipe($('enlarge'));swipe($('lens'));
      document.addEventListener('keydown',onKey,true);
      window.addEventListener('scroll',onScroll,{passive:true});
      new ResizeObserver(update).observe(panel);
    }
    return {markup,select,mount,update};
  }
  return {create};
})();
