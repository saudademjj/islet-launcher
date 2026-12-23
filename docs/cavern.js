// Pixel scenery for the descent, mine and sea cave. Each canvas is a static,
// deterministic slice of the landscape. No sources, animation loops or DPR buffers.
const Cavern = (() => {
  const cave = '#152932';
  const grasses = {
    plains: ['#327360', '#255744', '#409351'],
    cherry: ['#55485e', '#413943', '#b36b7c'],
    taiga: ['#294d65', '#1d3546', '#427986'],
    mushroom: ['#563a69', '#412e4d', '#774679'],
    night: ['#0b2133', '#081a25', '#174454']
  };
  const floor = Math.floor, round = Math.round;
  const clamp = (x, a, b) => Math.min(b, Math.max(a, x));
  function surface(canvas, size, palette) {
    const w = canvas.width = Math.ceil(canvas.clientWidth / size);
    const h = canvas.height = Math.ceil(canvas.clientHeight / size);
    const ctx = canvas.getContext('2d');
    const { night, biome } = palette;
    let state = 584729;
    const rand = () => (state = (Math.imul(state, 1664525) + 1013904223) >>> 0) / 4294967296;
    const n = limit => floor(rand() * limit);
    const pick = colors => colors[n(colors.length)];
    function px(x,y,color,dx=1,dy=1) {
      if (dx <= 0 || dy <= 0) return;
      ctx.fillStyle = color;
      ctx.fillRect(floor(x),floor(y),Math.ceil(dx),Math.ceil(dy));
    }
    function fill(y, end, ...colors) {
      const grad = ctx.createLinearGradient(0, y, 0, end);
      colors.forEach((color,i) => grad.addColorStop(i/(colors.length-1),color));
      px(0, y, grad, w, end-y);
    }
    function glow(x, y, radius, color) {
      const g = ctx.createRadialGradient(x,y,0,x,y,radius);
      g.addColorStop(0,color);
      g.addColorStop(1,color.slice(0,7)+'00');
      px(x-radius,y-radius,g,2*radius,2*radius);
    }
    function sprite(x, y, rows, colors) {
      rows.forEach((row,j) => {
        for (let i=0;i<row.length;i++) {
          if (colors[row[i]]) px(x+i,y+j,colors[row[i]]);
        }
      });
    }
    return { w,h,rand,n,pick,px,fill,glow,sprite,night,biome };
  }

  // Little stone slabs are inset from the wall at different depths.
  function slab(p, x, y, w, h, colors) {
    const {px,n} = p;
    const [shade,side,top,fleck] = colors;
    const cut = 1+n(Math.max(1,w/4));
    px(x, y+1, shade, w, h-1);
    px(x+1,y+1,side,w-2,h-3);
    px(x+cut,y,top,w-cut-1);
    px(x,y+2,top,1,h-4);
    px(x+1,y+1,top,cut);
    if (n(2)) px(x+cut+1,y+2,fleck,Math.max(1,w*.26));
    px(x+2+n(w*.44),y+3+n(Math.max(1,h-6)),shade,1+n(3));
  }
  function vines(p, x, y, length, palette) {
    const {px,n} = p;
    let a = x;
    for (let j=0;j<length;j++) {
      if (j % 4 === 3) a += n(3)-1;
      px(a, y+j, palette[0]);
      if (j%3 === 1 && n(5)) {
        const left = n(2);
        px(a+1-left*3,y+j,palette[1],2);
        px(a+(left ? -1 : 1),y+j+1,palette[2]);
      }
    }
  }
  function earth(p) {
    const {w,h,px,n,night,biome,pick} = p;
    const [turf,moss,leaf] = grasses[night ? 'night' : biome] || grasses.plains;
    px(0,0,cave,w,h);
    const stone = ['#10232b','#253943','#334650','#394651'];
    const soil = night ? ['#181f2a','#352d32','#493b3d','#614d45'] :
      ['#291f28','#533838','#734a38','#955d3f'];
    for (let x=-3;x<w;) {
      const width=7+n(14), depth=h*(.55+.09*Math.sin(x*.08)+.06*Math.sin(x*.24));
      slab(p,x,depth-8,width,10+n(4),stone);
      slab(p,x+2,depth-12,width-2,10+n(5),stone);
      x+=width-1;
    }
    for (let x=-5;x<w;) {
      const width=7+n(9), depth=floor(h*(.4+.066*Math.sin(x*.14)))+n(4);
      px(x,0,soil[0],width,depth+1);
      px(x,0,soil[1],width-1,depth);
      px(x,2,soil[2],width-2,depth-4);
      for (let j=0;j<6;j++) px(x+n(width-3),3+n(depth-5),pick(soil),1+n(3),1+n(2));
      if (!n(3)) {
        // Exposed roots fork round the stones.
        let u=x+2;
        const reach = 7+n(depth-3);
        for(let j=0;j<reach;j++) {
          const v=depth-6+j;
          px(u,v,j<reach*.72?soil[3]:soil[2],j<4 ? 2 : 1);
          if(j===4||j===10){
            const d=n(2)?-1:1;
            for(let k=0;k<3;k++) px(u+k*d,v+k,soil[2],2,2);
          }
          if(j%2)u+=n(3)-1;
        }
      }
      x+=width-1;
    }
    for(let x=0;x<w;x+=2) {
      const d=round(h*.12+1.6*Math.sin(x*.17))+n(3);
      px(x,0,moss,2,d+3);
      px(x,0,turf,2,d);
      if(!n(3))px(x,d-2,leaf,1+n(2),1+n(2));
      if(!n(8)) vines(p,x,d,3+n(h*.57),[moss,turf,leaf]);
    }
  }
  function crystal(p,x,y,height,lean,colors) {
    const {px} = p, [shadow,base,face,tip] = colors;
    const width=round(height*.33);
    for(let j=0;j<height;j++) {
      const offset=round(x+j*lean);
      const r = Math.max(1,Math.ceil(width*Math.min(.5,(height-j)/width)));
      px(offset-r,y-j,shadow,r*2);
      px(offset-r+1,y-j,base,r*2-2);
      px(offset-r+1,y-j,face,r-1);
      if(j>height-width) {
        px(offset-r,y-j,face,r*2);
        px(offset-r,y-j,tip,r);
      } else if(j>height*.24) px(offset-r,y-j,tip);
    }
  }
  function cluster(p, x, y, height, facing, warm) {
    const {px,glow,n} = p;
    const colors = warm ? ['#a03e39','#e57636','#ffb444','#ffe990'] :
      ['#165078','#299ca9','#46dbca','#bbffe6'];
    glow(x,y-height*.62,height*1.55,warm?'#ff944a4d':'#39ebcf5c');
    crystal(p,x,y,height,.12*facing,colors);
    crystal(p,x+height*.21*facing,y,round(height*.73),.5*facing,colors);
    crystal(p,x-height*.16*facing,y,round(height*.54),-.44*facing,colors);
    for(let i=0;i<height;i++)px(x+n(height*1.38)-height*.66,y+n(4)-2,colors[n(3)],1+n(2));
    const sx=x-height*.42*facing,sy=y-height+1;
    px(sx-1,sy,colors[3],3);
    px(sx,sy-2,'#dffffb',1,5);
  }
  function lantern(p,x,y,chain) {
    const {px,glow,sprite} = p;
    glow(x,y+4,29,'#eb893e80');
    glow(x,y+4,12,'#ffac5190');
    for(let i=0;i<chain;i++) {
      px(x,y-chain+i,'#211c22',1,2);
      if (i%3===0) px(x-1,y-chain+i,'#8c6941',2);
    }
    sprite(x-4,y,[
      '...lll...','..lbabl..','.lllllll.','llhbbbbll','.lemmmbl.',
      '.lfwwfel.','.lfwwfel.','.lfffmel.','.lemmael.','llbbbball','..lllll..'
    ],{l:'#14202a',b:'#664335',a:'#ad7350',h:'#ddaa62',e:'#f88527',m:'#ffb42e',f:'#ffe54f',w:'#fffbd9'});
  }

  function mine(p) {
    const {w,h,px,n,rand,fill,glow,pick} = p;
    fill(0,h,cave,'#11212c','#0d1d28',cave);
    const wall=['#0d1f2b','#1e323b','#293e48','#344653'];
    const near=['#0a1721','#172934','#263c48','#354858'];
    const margin=Math.min(floor(w*.076),42);
    for(let i=0;i<w*h/270;i++) {
      px(n(w),n(h*.85)+h*.08,pick(['#59728c14','#070d211f']),2+n(5),1+n(2));
    }
    for(const dir of [1,-1]){
      const sx=x=>dir>0 ? x : w-1-x;
      for(let y=1;y<h-4;){
        const height=6+n(10);
        const reach=margin*(.59+.18*Math.sin(y*.1)+.27*rand());
        slab(p,dir>0?-5:w-reach,y,reach+5,height,wall);
        if(!n(4))for(let i=0;i<6;i++)px(sx(n(reach*.7)),y+n(height-3),pick(['#aa6041','#976142','#de9757']),1+n(3),1+n(2));
        if(y>h*.32&&y<h*.8&&n(3)===0) {
          const tint=dir>0?['#155c70','#27828e','#6fbdb2']:['#9b5345','#a76447','#d79557'];
          for(let i=0;i<5;i++)px(sx(reach-1-n(5)),y+n(height-3),pick(tint),1+n(2),1+n(2));
        }
        y+=height-1;
      }
      if(margin>=10) {
        const beam = (x,y,dx,dy,c)=>px(dir>0?x:w-x-dx,y,c,dx,dy);
        const post=round(margin*.25), top=round(h*(dir>0?.13:.22));
        const size=Math.min(7,round(margin*.26)), span=margin+1;
        beam(post-1,top,size+2,h-top-9,'#101922');
        beam(post,top,size,h-top-9,'#513632');
        beam(post+size-2,top,2,h-top-9,'#965d3f');
        for(let y=top+2;y<h-21;y+=9+n(9)) {
          beam(post+n(size-2),y,1,6,pick(['#38272a','#70493b']));
          if(y%3===1) {
            beam(post-1,y,size+2,3,'#152329');
            beam(post-1,y,size+1,1,'#55606a');
          }
        }
        for(let i=0;i<margin*.37;i++) {
          beam(post+size+i,top+round(margin*.37)-i+4,2,5,'#734437');
          beam(post+size+i,top+round(margin*.37)-i+8,2,1,'#3a2927');
        }
        beam(0,top,span,6,'#241e24');
        beam(0,top,span,4,'#724433');
        beam(0,top,span,1,'#b68756');
        beam(post+2,top+1,2,2,'#29252b');
        const hang=Math.max(post+size+3,margin-4);
        lantern(p,sx(hang),top+16,10);
      }
      // Foreground fragments of the wall sit in front of the supports.
      for(let y=8;y<h-2;){
        const height=5+n(11), reach=margin*(.07+.16*rand())+1;
        slab(p,dir>0?-3:w-reach,y,reach+3,height,near);
        y+=height;
      }
      const span=Math.min(w*.30,145);
      for(let i=-4;i<span;) {
        const width=7+n(13),k=1-i/span;
        const y=floor(h-3-Math.min(h*.14,28)*k*k);
        slab(p,dir>0?i:w-i-width,y,width,9+n(6),wall);
        i+=width-1;
      }
      const scale=clamp(round(margin*.71),11,22);
      cluster(p,sx(margin*.67),h-Math.min(22,h*.11),scale,dir,dir<0);
      cluster(p,sx(margin*1.55),h-Math.min(14,h*.07),round(scale*.56),dir,dir<0);
      for(let j=0;j<25;j++) {
        const x=sx(rand()*margin*2.4), y=h-rand()*scale*2.3-8;
        px(x,y,dir>0?'#80ddd289':'#ffb46b85');
      }
      glow(sx(margin*.68),h-8,scale*.75,'#11293352');
    }
    fill(h-7,h,cave+'00',cave,cave);
    fill(0,6,cave,cave+'00');
    px(0,0,cave,w,1);
    px(0,h-1,cave,w,1);
  }
  function exit(p) {
    const {w,h,px,n,rand,pick,sprite,fill,glow,night} = p;
    const sky = night ? ['#07152c','#16486b','#5891a6'] : ['#58bde9','#b7ebf9','#fff5be'];
    const bank = night ? ['#376081','#244a68','#163a51'] : ['#a0cdd0','#78b8be','#559fae'];
    const spray = night ? '#76c8d3' : '#ffffed', foam = night ? '#38748c' : '#bdfff4';
    const shore = night ? '#112c3b' : '#f5f3da';
    const horizon = floor(h*.56);
    const sun = round(w*.588), sunY=round(h*.363), radius=round(h*.085);
    fill(0,horizon,...sky);
    if(night)for(let i=0;i<w*h*.003;i++) {
      const x=n(w),y=n(horizon);
      px(x,y,pick(['#f5f2c8','#fcffef83','#93ccd9']));
      if(!n(18)) {px(x-1,y,'#94bacc',3);px(x,y-1,'#e7ffff',1,3);}
    }
    // Cumulus banks with warm, scalloped rims.
    function clouds(x,y,s) {
      const colors=night ? ['#285072','#295a7e','#43809e'] : ['#cadfea','#fff4da','#fffef1'];
      const bumps=[[-.84,.22,.08],[-.51,.34,.29],[-.21,.37,.42],[.2,.31,.25],[.49,.26,.18],[.75,.22,.09]];
      for(let i=-s;i<=s;i++) {
        let depth=0;
        for(const [u,spread,peak] of bumps) {
          depth=Math.max(depth,peak*s*Math.sqrt(Math.max(0,1-((i/s-u)/spread)**2)));
        }
        const rise=round(depth+Math.sin(i*.35)*.8), edge=round(Math.sin(i*.18)+1);
        px(x+i,y-rise,colors[0],1,rise+edge);
        px(x+i,y-rise,colors[1],1,rise-edge-1);
        px(x+i,y-rise,colors[2],1,Math.max(1,rise*.53+Math.cos(i*.29)*2));
      }
      for(let j=0;j<7;j++)px(x+n(s*2)-s,y+1+n(4),colors[n(3)],n(s*.38));
    }
    clouds(w*.278,h*.35,round(w*.109));
    clouds(w*.744,h*.404,round(w*.133));
    for(let i=0;i<w/36;i++)clouds(n(w),horizon-4-n(h*.08),12+n(21));
    glow(sun,sunY,4.8*radius,night?'#b0ecff78':'#fff4a8fc');
    for(let y=-radius;y<=radius;y++){
      const dx=round(Math.sqrt(radius*radius-y*y));
      px(sun-dx,sunY+y,night?'#e9f6dc':'#fffef1',dx*2+1);
    }
    if(night){
      px(sun-4,sunY-2,'#cee1d9',4,3);
      px(sun-2,sunY-5,'#cee1d9',2,3);
      px(sun+3,sunY+2,'#cee1d9',2,2);
    }else{
      for(let i=0;i<6;i++)px(sun+n(19)-9,sunY+radius+n(10)-5,'#fffcebb8',n(22)+2);
    }
    // Distant jagged ridgelines leave a clear path for the reflection.
    for(let row=0;row<3;row++) {
      for(let x=0;x<w;x++){
        const k=x/w;
        const u=Math.abs(k-.56)*1.92, cut=Math.sin(29*k+row*1.5)+Math.sin(62*k+row*3.1)*.6+Math.cos(134*k+row)*.31;
        const y=round(horizon-h*(Math.pow(u,1.4)*.25+cut*.025+.04-row*.057));
        px(x,y,bank[row],1,horizon-y+1);
        if(row===1&&x%2===0&&horizon-y>3)px(x,y-n(3),bank[row],1,4);
      }
    }
    fill(horizon,h,...(night?['#264a68','#10718a','#174357']:['#399bb6','#49c8cc','#9ee5d8']));
    for(let y=horizon;y<h;y++) {
      const gap=y-horizon;
      for(let j=0;j<w/8;j++) {
        const x=n(w),length=1+n(3+gap*.13);
        const bright=Math.abs(x-sun)<radius*.68+gap*.27+n(7);
        const color=bright ? pick([night?'#86dae2':'#ffec9d',spray,'#f1fcf487']) : pick(['#d4fff53d','#d4fff54d','#3466844d']);
        px(x,y,color,length);
      }
    }
    const twig=night?'#153a50':'#367675',pine=night?'#072740':'#23555b';
    function tree(x,y,k) {
      px(x,y-k,pine,1,k);
      for(let i=1;i<k-1;i++) {
        const d=floor((.18*i+.4)*(.65+(i%3)*.33));
        px(x-d,y-k+i,pine,d+1);
        px(x+1,y-k+i,twig,d);
      }
    }
    function cliff(x,y,span,height) {
      const ledge=night?'#387568':'#9bca58';
      for(let i=-span;i<=span;i++) {
        const u=i/span,k=Math.sqrt(1-u*u);
        const rise=round(k*height+Math.cos(i*.28)*1.2+Math.sin(i*.54)*.95);
        px(x+i,y-rise,pine,1,rise);
        if((i+span)%7<4)px(x+i,y-rise,twig,1,rand()*rise);
        px(x+i,y-rise,ledge,1,1+n(3));
        px(x+i,y,foam,1,1+n(2));
        if(!n(6))px(x+i,y+2+n(4),spray,n(6));
      }
    }
    const a=round(w*.325),b=horizon+3,span=round(w*.104);
    cliff(a,b,span,8);
    tree(a-round(span*.6),b-6,17);
    tree(a-round(span*.85),b-3,12);
    tree(a+round(span*.54),b-5,9);
    // The same red and ivory lighthouse seen on the floating island.
    const foot=b-7, wall=night?'#7899a8':'#fff6d5', red=night?'#913f3d':'#cd4e32';
    for(let j=0;j<18;j++) {
      const size=4-floor(j/8);
      px(a-size,foot-j,j%10<5?red:wall,2*size+1);
      px(a-size,foot-j,'#2a355451',size);
    }
    px(a,foot-8,pine,1,3);
    px(a-4,foot-18,pine,9,2);
    px(a-2,foot-22,pine,5,4);
    px(a-1,foot-22,'#ffde76',3,4);
    for(let i=0;i<4;i++)px(a-4+i,foot-23-i,red,9-2*i);
    px(a,foot-28,pine,1,2);
    glow(a,foot-20,night?14:6,night?'#ffd277aa':'#fff1b86e');
    const right=round(w*.806);
    cliff(right,b+4,round(w*.145),16);
    for(let i=0;i<w*.17;i+=4)tree(right-round(w*.09)+i,b-6,7+n(14));
    // Narrow fall on the opposing headland.
    const fallX=round(w*.74);
    for(let x=0;x<6;x++)px(fallX+x,b-10,pick([spray,foam,foam,'#53c5c5']),1,15);
    for(let j=0;j<21;j++)px(fallX+n(13)-4,b+2+n(6),spray,n(6));
    const bird=night?'#b2cbda':'#35677a';
    for(const [dx,dy] of [[0,0],[8,-5],[11,4],[19,2]]) {
      const x=round(w*.436)+dx, y=round(h*.32)+dy;
      px(x-2,y-1,bird,2);px(x,y,bird);px(x+1,y-1,bird,2);
    }

    // Sailboat, reflection and a short foaming wake.
    const bx=round(w*.5),by=round(h*.701);
    for(let j=0;j<12;j++){
      px(bx-18+n(6)+j*.65,by+j,'#2652747f',30-j*1.55+n(5));
      px(bx+5-j*.8+n(4),by+j,'#ffedb9a4',n(5));
    }
    const canvas=night?'#b4d2d7':'#fff7da', shade=night?'#7295af':'#f8c37b';
    px(bx-2,by-35,'#543734',2,31);
    px(bx,by-35,'#d84e35',10,2);px(bx,by-33,'#ac3b3d',7);
    for(let j=0;j<22;j++) {
      const sail=round(1+j*.64+Math.sin(j*.17)*2);
      px(bx+1,by-30+j,canvas,sail);
      px(bx+1,by-30+j,shade,1+floor(j/9));
      if(j>=7)px(bx-4-floor((j-7)*.68),by-30+j,canvas,floor((j-7)*.68)+1);
    }
    px(bx+1,by-8,shade,15);
    px(bx-13,by-8,shade,10);
    px(bx-13,by-7,'#653430',9,3);px(bx-11,by-6,'#ffbd4e',3,2);
    for(let j=0;j<6;j++){
      px(bx-19+j*2,by-5+j,j===1?'#d7733e':'#5d3333',36-j*3);
      if(j===3)for(let k=0;k<4;k++)px(bx-6+k*5,by-5+j,'#ffcb72',2);
    }
    for(let i=0;i<26;i++)px(bx-23+n(44),by+n(3),spray,1+n(6));

    // Fine atmospheric light falling past the lip of the cave.
    if(!night) for(let y=0;y<h*.81;y++) {
      const dx=y/h;
      px(sun+(.62-dx)*w*.21,y,'#fff7c81b',w*.063);
      px(sun+(.62-dx)*w*.21+w*.079,y,'#fff7c826',w*.012);
      px(sun+(.6-dx)*w*.26-w*.14,y,'#ffffea22',w*.027);
    }
    // A broken stone arch frames the sky. Relative coordinates preserve the
    // opening for the ship and lighthouse even on a narrow portrait screen.
    const lit=night?'#386480':'#578d82', dim=night?'#1c4258':'#34646b';
    const wallTop=night?'#234259':'#305161';
    const rock=['#0c1c26','#1a3139',wallTop,'#40626a'];
    function rim(u) {
      const t=Math.abs((u-.506)*2.26);
      const dome=1-Math.sqrt(Math.max(0,1-t*t));
      const wave=Math.sin(u*23)*.024+Math.cos(u*53)*.013+Math.sin(u*95)*.009;
      return clamp(.09+.51*dome+wave,.054,.65);
    }
    for(let x=0;x<w;x+=3) {
      const u=x/w, v=Math.abs(.5-u)*2;
      const y=floor(rim(u)*h)+n(4);
      const f=clamp((v-.48)*3,0,1);
      px(x,0,lit,3,y+h*f*.3+3);
      px(x,0,dim,3,y+h*f*.24+1);
      px(x,0,wallTop,3,y+h*f*.20);
      px(x,0,cave,3,y+h*f*.14-3);
      if(n(7)===1) vines(p,x,y-2,4+n(13),[pine,twig,night?'#458282':'#8fc559']);
    }
    for(let side=0;side<2;side++){
      const sx=x=>side?w-1-x:x;
      for(let y=7;y<h*.82;y+=3) {
        const v=y/h, u=clamp(.23-.22*Math.sqrt(v)+.023*Math.sin(y*.12),.015,.24);
        const d=floor(w*u*.82)+n(4);
        // Use dark stone faces rather than a contour line inside the arch.
        px(side?w-d:0,y,cave,d,3);
        if(n(2))slab(p,sx(d*.67)-5,y,8+n(6),6+n(4),rock);
        if(!n(3))slab(p,sx(d*.25)-4,y,6+n(8),6+n(3),rock);
      }
      for(let j=0;j<8;j++){
        const x=round(w*(.09+.018*j));
        vines(p,sx(x),round(h*rim(x/w))-4,12+n(14),[pine,twig,night?'#619f92':'#89bc53']);
      }
      // Clusters of hanging, pale bells around the opening.
      for(let j=0;j<3;j++){
        const x=round(w*(.219+.043*j));
        const y=round(h*rim(x/w))-6, d=4+n(10);
        vines(p,sx(x),y,d,[pine,twig,night?'#619f92':'#8cbc55']);
        px(sx(x),y+d-1,night?'#78b6ab':'#e8da60',2,2);
        px(sx(x),y+d,night?'#c4fdf4':'#fffbc2');
      }
    }
    // Sunlit shallows sweep onto sand the colour of the next section.
    for(let x=0;x<w;x++) {
      const u=x/w;
      const y = round(h*(.91-.10*Math.pow(2*u-1,2)+.016*Math.sin(u*21)+.007*Math.cos(u*55)));
      px(x,y,shore,1,h-y);
      px(x,y-3,foam,1,5);
      px(x,y+1,night?'#295670':'#eeddac',1,n(4)+1);
      px(x,y-1,spray,1,n(3)+1);
      if(!n(5)) px(x,y-3-n(3),spray,1+n(4));
      if(!n(7)) px(x,y+4+n(4),night?'#265166':'#e4d1a6',1+n(3));
    }
    for(let side=0;side<2;side++) {
      let span=round(w*(side?.258:.222));
      for(let i=span;i>=0;i-=3) {
        const x=side?w-i-3:i, bankWidth=i<3?6:3;
        const start=side?x:x-(bankWidth-3);
        const r=i/span, y=h*(.806-.24*(1-r)**1.2+.023*Math.sin(i*.2));
        const height=round(h*(.91-.06*r)-y);
        px(start,y,wallTop,bankWidth,height);
        px(start,y+3,cave,bankWidth,height-4);
        px(start,y,twig,bankWidth,n(4)+3);
        px(start,y-n(3),night?'#337565':'#71b458',bankWidth,3);
        if(!n(3))px(x,y+4+n(4),twig,1,1+n(4));
        if(!n(2))px(x,y-3-n(2),night?'#337565':'#9ed468',1,4);
        if(!n(6)){
          const color=night?'#8ee6bf':pick(['#ffe074','#f78665','#fff2d6']);
          px(x,y-5,twig,1,6);
          px(x-1,y-6,color,3,2);
          px(x,y-7,night?'#ccffe6':'#fff5c1',1,3);
        }
      }
      for(let i=0;i<14;i++){
        const d=n(span+7),x=side?w-d:d, y=h*(.92-.056*d/span);
        const size=4+n(8);
        slab(p,x-4,y-5,size,6+n(3),rock);
        if(!n(3))px(x-3,y-5,night?'#348489':'#58a68d',size*.48);
      }
      for(let i=0;i<18;i++) {
        const d=n(span+13),x=side?w-d:d,y=h*(.92-.056*d/span)+5+n(5);
        px(x,y,night?'#244752':'#dcc79d',n(5)+1);
      }
    }
    px(0,h-2,shore,w,2);
  }

  function paint(canvas,kind,options={}) {
    if (!canvas?.clientWidth || !canvas.clientHeight) return;
    const size = kind==='exit'
      ? clamp(canvas.clientWidth/480,1.9,3.4)
      : clamp(canvas.clientWidth/405,2.25,4);
    const p=surface(canvas,size,options);
    if(kind==='earth') earth(p);
    if(kind==='mine') mine(p);
    if(kind==='exit') exit(p);
  }
  return {paint};
})();
